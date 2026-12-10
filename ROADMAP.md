# Roadmap

*Step back, 2026-10-18; split by application 2026-10-21.* This page has
three parts: **Part A** for OHL-Design (the line), **Part B** for
OHL-Structure (the structures) and **Part C** for what both share (the
engine, the formats, plugins, the server and version control,
validation and docs, 1.0 and further ahead). Each part has where it
stands, the open points waiting on a decision, what is unfinished or
approximate, the proposed stages and the detailed record of what is
built. Item ids (O1…, U1…) are unchanged; an item that concerns both
applications sits where its work is, with a one-line pointer in the other
part.

**What the marks mean:** `[x]` = built and in active development, **not
yet approved** (nothing is approved yet); `[ ]` = not built.
An item once approved will be marked **✓ approved** with the date.
Everything is pre-alpha: results must be verified by a qualified engineer.

**How to comment:** add a `> **Comment:**` line under any item (one per
item). Leave the rest as it is; it is rewritten from the comments into the
item's decisions (**Decision (date):**) and open questions.
Items that touch private data (the Swiss plugin, the existing lines) are in
`local-data/ROADMAP-private.md`, in the same form.

Guiding principles:
- **Quality first, then speed.** Speed work may only simplify what is
  drawn, never a computed number.
- **Headless engine first, GUI second.** Every calculation usable from the
  command line and covered by validation cases before it gets a user
  interface.
- **Plugins stay independent of the core**; limits like string ratings are
  data that plugins may check.
- **Multi-user from day one**: every edit is a command applied by a session.

**Contents**
- [Next, in order](#next-in-order-decided-2026-11-19): the order decided 2026-11-19 across both applications
- [Part A — OHL-Design (the line)](#part-a--ohl-design-the-line): open O3, O13–O15, O18, O22–O43; U7, U8, U11, U13, U14 (done: O1, O16, U10, U12); Phases 1–5 for the line
- [Part B — OHL-Structure (the structures)](#part-b--ohl-structure-the-structures): open O4, O7, O8, O10, O12, O19–O21, O44, O45, O49; U1, U2, U4–U6 (done: O5, O6); structure analysis, structures in their own axes, structure–line interaction
- [Part C — Shared](#part-c--shared): open O9, O11, O17 (the country server and OHL-Server), O46, O47 (done: O2); Phase 0, the engine, plugins, formats, server and version control, Phase 6, cross-cutting, further ahead

The phases below record what is built. Phases map to GitHub milestones;
each bullet becomes one or more issues labelled by module (`module:*`).

## Next, in order (decided 2026-11-19)

**Decision (2026-11-19):** "put all different plans we did in the
roadmap … and work from there". Every plan is on this page since: the
plans that were kept privately are carried into their items below, and
the work runs from here. The order decided 2026-11-19:

1. **Edits in OHL-Design as fast as on the server** ([O42](#o42-edits-in-ohl-design-as-fast-as-on-the-server))
   and **the tests' speed with the PostgreSQL port flake** ([O46](#o46-the-tests-speed-and-a-flaky-postgresql-test)).
2. **The automatic joint layout on real towers, J1–J2** ([O44](#o44-automatic-joint-layout)).
3. **The joint checks' follow-ups** decided 2026-11-19, then **bolts in
   tension with prying** ([O19](#o19-joint-details-of-towers-show-and-define-them), stage 4.5;
   built 2026-11-19, in active development, not approved yet — the
   layout's "continuous" proposal is [O44](#o44-automatic-joint-layout) J9).
4. **Joint eccentricities set automatically**, steps A1–A3 ([O45](#o45-joint-eccentricities-and-member-shifts-set-automatically);
   built 2026-11-19, in active development, not approved yet — off by
   default; the decisions of 2026-11-19 under O45, an offset of
   unknown sign in its member's own check built the same day).
5. **The automatic joint layout J3–J4, then J5–J8** (leg splices and a weld's sides among them) ([O44](#o44-automatic-joint-layout);
   J3–J4, J9 and J7a (leg splices) built 2026-11-19, in active development,
   not approved yet; J7b, a weld's sides, built 2026-11-25).
6. **The country server's phase 6, then 7, …** ([O17](#o17-a-database-as-the-models-backbone--the-country-server);
   phase 6 built 2026-11-19, phases 7 to 14 (rights and roles, country
   libraries, version control at scale, offline working sets, security,
   scale validation) and the rest of the exports' thread with OHL-Design's
   sign-in window 2026-11-20, the web viewer's sign-in, OHL-Design's
   Offline working set window and schema 8 2026-11-21, in active
   development, not approved yet — the open questions under O17).
7. **Lattice towers: end releases and bolt slip (queue C8), then the
   validation (C10)** ([O19](#o19-joint-details-of-towers-show-and-define-them), stages 4.4 and 5;
   end releases and bolt slip built 2026-11-23 as options, off by default,
   and the connection capacities' validation the same day, in active
   development, not approved yet — the open questions under O19).

The decisions of 2026-11-19 on the plans' open questions are in
their items ("decided 2026-11-19") and, briefly, in the
[decision log](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-19-decisions-on-the-open-questions).
Questions still open are under each item's **Open questions**.

---

# Part A — OHL-Design (the line)

*The order across both applications since 2026-11-19: [Next, in
order](#next-in-order-decided-2026-11-19).*

**Next up** (2026-11-14): "to work on next" (decided 2026-11-10),
O22 to O26 — what is left of each is listed under it. Built since
2026-11-07, all in active development (not approved yet): most of O22
(cable mechanics), O23 (fields' inputs), O24 item 1 and O25 item 1
(2026-11-11); every check window with a user guide page of its own, the
grey lines in its help and the swing arc on by default (2026-11-12); the
field windows in three pages (2026-11-12); one window per plan with its
own sheet template (2026-11-08) and the route plan's paper chosen
automatically (O14, 2026-11-13). Still open beyond O22–O26: O13's
dynamic method, the jumpers' swing band margin (awaiting a decision,
Phase 4) and the items not built in the record below (`[ ]`). Then, in
the order decided 2026-11-14: the post insulators' remaining phases (O40),
the tables' copy, columns and paste, and the equivalence list O27–O39.

## Where it stands

OHL-Design (`ohl-design`) is built as a base through Phases 1 to 5
below, all in active development (not approved yet). The overall state,
the validation count and what was just finished in both applications
are in [Part C](#part-c--shared).

## Open points — waiting on a decision

### O3. Usability review — items not yet decided
From the review of 2026-10-18. Done since and taken out of this list:
tools acting on left-click (since 2026-10-26 always, a right-click opening
the object's menu) and the searchable coordinate-system picker (Phase 2).
- **One name per object** across both apps and the docs (string /
  insulator / attachment point / structure point …), with a glossary.
  *Built (in active development, not approved yet): the terms agreed on
  2026-10-21 in the [Glossary](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/glossary.md) (Help ›
  Glossary in both apps, with drawings); the texts renamed step by step
  (decision log 2026-10-21). Attachment points linked to typed joints
  (attach, support), offsets as rigid links whose moments the analysis
  applies, exact matching with the
  nearest attach joint offered on a structure change, link / relink /
  unlink commands (`ohl structures points`, `ohl structures link`,
  session `link_point`, `unlink_point`, `relink_points`): built in the
  engine, in active development (not approved yet). In both
  applications: the Link tool, the rigid links drawn (their own layer,
  clickable), the Attachment points tables, joint kinds in
  OHL-Structure's Joints table, the offset moments in its results, a
  drag changing the offset or relinking on a joint, Replace structure's
  Attachment points list: built, in active development (not approved
  yet). **Circuits** as objects of the line (2026-10-21): id, name,
  optional system, description, their conductor paths as members, in a
  Circuits table (Sections menu) and from Properties (*Assign to
  circuit…* on a wire); they follow the physical connections — a
  conductor path in one circuit, one path per phase, no merge (two
  circuits become one only when connected, the jumper's window asking
  which name stays); files before read into one circuit per name, results
  unchanged; `--circuits` / `--circuit` by id or name: built, in active
  development (not approved yet).
  Decisions of 2026-10-21, built, in active development (not
  approved yet): the link follows edits (a linked point moved keeps its
  joint, its offset recomputed: drags, the Attachment points tables, the
  Edit tool's windows, `ohl project apply`; a joint moved takes its
  points along); only attach joints take a link (the Link tool rings and
  clicks only them in both applications and on the structure screen);
  `ohl structures derive` writes version 6 types, a joint of kind attach
  per point; a point cannot be put on a member — files that place one
  along a member are read with a joint inserted and the member split
  (continuous), OHL-Structure inserts a joint on a member, the FE share
  to the member ends is gone and a joint only bars meet, loaded across
  them, is refused with the fix.*
- **"String all sets…"**: one command to string every set along an
  alignment or from one structure to another (preview, undo).
  *Open (decided 2026-10-27: stays on the roadmap; needs a robust way to
  know which set goes where, see 3. below).*
> **Decision (2026-10-19):**
> 1. 3D and Plan: leave as is, the layout is fine.
> 2. One name per object: yes, same object same name everywhere; unify.
> 3. "String all sets…": only if it is robust (how does it know which set
>    goes where?); otherwise not. Decided: not done (matching sets by
>    number does not work between suspension and tension structures).
> 4. Tools on left-click option: go ahead.
> 5. Searchable coordinate-system picker: yes.
> **Decision (2026-10-27):** 3D and Plan stay as they are (point removed).
> One name per object: yes — to be finished across both apps and the
> docs. "String all sets…" stays open. Tools on left-click: done.

### O13. Conductor jump when ice drops suddenly (ice shedding)
When ice falls off a span at once, the conductor jumps upwards and can
swing towards the wire above (phase to phase, phase to earth wire). To be
evaluated: the jump height and the clearances during the jump, per section
and weather case, shown with the other clearances. Options when it is
treated: a simplified method (from the sag difference between the iced and
the bare conductor, with a rebound factor from published data), or a
dynamic time-domain solve of the section with the ice removed (in one span
or several). Reference data to come from published sources, not from
memory.
> **Decision (2026-10-19):** Add the evaluation of the conductor jump when the
> ice drops suddenly.
> **Decision (2026-11-02):** Let's go with the simplified for now.

*Built 2026-11-02, in active development (not approved yet): the
simplified method — `[[ice_shedding_rule]]` in the rule file (iced
cases, bare case, one span or every span shedding, a **required**
rebound factor, the distance by voltage, the wires), `ohl
ice-shedding`, Checks › Ice shedding… with the 3D layer of the jumped
spans and runs saved in Performed checks; see [Ice
shedding](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/ice-shedding.md).
One span shedding holds its iced tension (conservative); every span
shedding solves the bare case. No rebound factor was found in the
reference documents at hand: 2 by default (the undamped rebound, an
upper bound from mechanics; the value to be decided later, 2026-11-02), a
rule may give its own.
Still open: the dynamic time-domain solve (a second method beside the
simplified one).*
> **Decision (2026-12-06):** "Unless it's very critical go ahead with
> recommendations" — on the help review's questions 9 and 10.

*Built 2026-12-06, in active development (not approved yet): each
jumping span is also paired with the other wires of its two neighbouring
spans, listed where the jump brings them closer (the others counted in
the notes: their closest place stays at the shared structure, as iced);
every result says NOT ON THE SAFE SIDE that another line's wires, the
jumpers and the structures are not measured; a rule with the factor 2
says in the notes that it is the default (kept). On the example line:
16 rows → 30, four of them failing — the branch S3 leaves T3 1.2 m from
S2's wire (1.35 m after the jump, 2 m required). See [the
clearance](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/ice-shedding.md#the-clearance).*

### O14. Situation plans, phase plans and plan sets exported at once
Two kinds of drawing beside the plan-and-profile sheets, and a way to
export a whole set of plans in one go, each kind with templates (built
in, and as plugin presets — a utility's own templates in its plugin).
*2026-11-07 (decided: the plans' templates "similar as for the profiles";
built, in active development (not approved yet)): the plans draw the
template's revision and stringing tables, key map, notes, legend, scale
bar and north arrow placement and pens as the sheets do; the title
block's revision follows the revision table.*
*Built 2026-10-24, in active development (not approved yet): the route
plan, the situation plans and the phase plan (Plans & sheets › Plans, `ohl
drawing --plans`), see [Drawings](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/drawings.md#plans-route-plan-situation-plans-phase-plan);
and plan sets from plugins (Plans & sheets › Plans › Plan set…, `.ohlset`,
the plugin manifest's `[[plan-set]]`); *built 2026-10-25, in active
development (not approved yet):* one PDF of a set (Plan set… › also as
one PDF, `--set-pdf`) and `ohl drawing --set FILE|PLUGIN/NAME`, a set's
second drawing of a kind named apart (`-2`); still to come: links to
public map services, the corridor's protection zones and land use as
their own layers (today: the project's drawings).*
*Status (2026-11-07), built, in active development (not approved yet):*
the [Sheet templates](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/sheet-templates.md)
guide rewritten with a section per part of a template (each key, its
values, default and effect) and drawings made by
`tools/sheet_template_figures.py` from real sheets of the invented
example line, saying which drawing uses which part; two defects found
on the way and fixed: the corridor on the route and situation plans
lost the last piece of the centreline, and the revision table drew the
oldest revision at the top. `{heading}` on the route, situation and
phase plans now says what the plan is (no longer "plan and profile"),
and the scale bars' box in the bottom row grows with its bars.
*Status (2026-11-14), built, in active development (not approved yet):*
one window per plan, each with its own sheet template (2026-11-08); a
plan's own name, name and folder last (2026-11-11); the route plan's
paper chosen automatically — the smallest of A4 to A0 that holds the
route on one sheet, else A0 with the fewest sheets — and a route of its
own, with user guide pages for the route plan and the profile sheets
(2026-11-13). Still to come: links to public map services (also for the
background maps, O16 done), the corridor's protection zones and land use
as their own layers, portrait for the papers chosen by hand.
Proposed (to discuss):

1. **Route plan and situation plans** — the plan alone, the line drawn
   on a background, at two scales (decided 2026-10-23):
   - the **route plan** (overview of the whole route) at 1:5000 to
     1:25 000, as needed to see it, with the municipal boundaries and,
     where the template asks, protection zones, waters, protected areas
     and infrastructure (from layers the user loads);
   - **situation plans** (the same, local) at 1:500 to 1:2000, with the
     parcel boundaries within 50 m each side of the line and the parcel
     numbers (from the cadastral survey loaded as a drawing);
   - both with a complete legend, the scale written and drawn, a north
     arrow;
   - the line's axis, its structures (numbered), the corridor, the other
     lines and project lines in their roles, crossings marked; legend,
     north arrow, scale bar, title block from the sheet template;
   - background: a map the user loads into the project (an image layer,
     like the orthophotos) and the project's orthophotos and DXF drawings
     (as under the sheets' plan, 2026-10-23), chosen in the template;
     **later**: links to public map services (an interface to fetch
     their maps), a separate step;
   - laid out on sheets along the route (overlapping, a key of the
     sheets), or one sheet of the whole line fitted to a paper size (the
     paper optimisation of 2026-10-22).
2. **Phase plan** — where the phase arrangement changes along the line,
   and nothing else (decided 2026-10-23):
   - only the **stick figures** of the structures (the schematic
     elevations of 2026-10-22), each wire position labelled with its
     circuit and phase (phase colours; earth wires);
   - drawn only where the arrangement on the structure **changes**
     (a transposition, a circuit leaving or joining, a change of arm);
   - where everything runs straight along the line unchanged, no
     drawing: a text "from structure A to structure B: arrangement
     unchanged" (the template's words) between the changes;
   - taken from the line as it is (sections, circuits, phases, wire
     points): nothing typed twice.
3. **Plan sets, exported at once** — a set names the drawings to make
   (plan and profile, situation plan, phase plan, …), each with its
   template, scales, routes and options; one command in the app (File ›
   Export › Plan set…) and on the command line (`ohl drawing --set
   FILE`) writes them all, named by a pattern (e.g.
   `{project}-{kind}-{route}-{sheet}`), optionally as one PDF; a set can
   be kept in the project and given by a plugin with its templates.
4. **Plugin presets** — a plugin gives its situation-plan and phase-plan
   templates and a plan set (sheet templates already come from plugins,
   2026-10-20).

> **Decision (2026-10-23):** Set up a roadmap for situation plans and phase
> plans; export them automatically too; templates in the plugin.
> **Decision (2026-10-23):** The phase plan shows only the stick figures of
> the pylons and the phase changes in the layout on the pylon; if
> everything goes straight along the line unchanged, not drawn but a
> text "from mast to mast", the plan showing where the line changes.
> Background map of the situation plans: for now a map the user loads
> into the project; later links to public services (API).
> **Decision (2026-10-23):** Route plan (full route) between 1:5000 and
> 1:25 000 depending on what needs to be seen; situation plans the same
> but smaller, 1:500 to 1:2000, to show what is needed locally (as
> described in the authority's directive for plan submissions).
> **Open question:** The plans of a set and their naming.
> **Decision (2026-12-08):** as suggested — the plugin's list, as today.

*In Part B:* O6 (clearances from the strings and conductors to the
structure body) and O7 (the line and its structures solved together).
*In Part C:* O9 (design-code loads, the broken-wire case of a section).

### O15. Local winds given per span
A weather case has one wind pressure for the whole line. Some spans see
another wind (an exposed ridge, a sheltered valley, a wind study for a
stretch). Built 2026-10-25 (in active development, not approved yet;
[Line file](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/line-file.md#local-winds-per-span)):
per span a **factor on the case's wind**, in every weather case with
wind (`wind_factors` of a section, line file 9), used wherever the case's
wind acts on the wires — the wire solve (blowout, tensions), the
strings and jumpers (the larger factor next to them), the structure
loads, the clearances' blowout and swing arc, the distance under unequal
wind (each span steps up to its own wind), the wind span — and edited in
the Sections table (`2–4: 1.2`), a span's Properties (a run of spans)
and `ohl project apply` (`set_wind_factor`), each one undo step;
validation `localwind-001…004`. Simplified (said in the theory): the
same factor on every case with wind, the ice-with-wind cases too; the
structures' own wind not scaled; the ruling span takes the section's
largest factor. Still open: a factor per weather case, a direction of
its own, editing on the profile.
> **Decision (2026-10-24):** Be able to have local winds, given per span.
> **Decision (2026-10-25):** A factor on the case's wind, for every weather
> case with wind.

### O18. Electrical module: line parameters, load flow, fields and noise
Electrical calculations from the line as it is modelled, so the designer
gets the line's electrical data from the same geometry as its mechanical
design: the conductors where they hang (in a weather case or a chosen
sag), their bundles, the wire data, the earth wires, the other lines
nearby. **Draft (decided 2026-10-27; to discuss).** Steps 0 and 1 (the
cross-sections and the line parameters) **built, in active development,
not approved yet** (2026-10-27, the first part chosen); step 4
(the magnetic field) built in part, in active development, not approved
yet (2026-10-27).

**Where it lives.** A headless engine crate `ohl-electrical` (no GUI, no
plugin calls) for what is textbook and general — line parameters, the
load flow and the electric and magnetic fields (2026-10-27: the fields
moved into the core, "magnetic field first") —, a window in OHL-Design
(Checks › Electrical) and `ohl electrical …` commands; **the limits and
rules of an ordinance and the noise methods through plugins**, so that a
utility or a research group brings its own limits (an ordinance's limits
in its country's plugin, e.g. the LeV plugin) and its own methods, the
core staying independent of them.

**What the core gives every electrical calculation (one data model):**
- **Cross-sections of the line** at any station (or a span's lowest
  point, or where a clearance is smallest): every conductor and earth
  wire there in the plane across the line — position (horizontal, height
  above the ground under it), bundle (subconductors, spacing,
  arrangement), wire (diameter, resistance at a temperature, geometric
  mean radius), its circuit, system and phase (voltage, frequency, phase
  angle), the ground (height, slope across, soil resistivity) — and
  other lines' wires in the corridor. The same `CrossSection` record for
  the parameters, the fields and the noise, exported and given to
  plugins.
  *Built (2026-10-27; in active development, not approved yet):*
  `crates/ohl-electrical`, `CrossSection` at a station or as each span's
  mean (the solved wire's average, or attachment height minus 2/3 of the
  sag), the line's own wires; the soil resistivity as a line setting (one
  value, 100 Ω·m assumed when not given, said). Not yet: other lines'
  wires (an empty extension point), soil resistivity along the route, the
  terrain under the spans (straight between the feet), the plugin
  extension point (with step 6).
- **Operating data per system**: voltage (rated, highest), current per
  circuit (given, from the load flow, or the thermal rating's ampacity),
  phase sequence and transposition along the line.
  *Built in part (2026-11-04; in active development, not approved yet):*
  the operating current per system (`current_a`, line file 13, Line ›
  Electrical systems column A), the default of the Thermal rating's
  current pages and of the Magnetic field. Not yet: the highest voltage,
  the current from the load flow, phase sequence and transposition.

1. [x] **Line parameters** (core) — *built 2026-10-27, in active
   development, not approved yet*: `ohl electrical parameters`, Checks ›
   Electrical › Line parameters…, [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/line-parameters.md),
   13 validation cases (Kersting's Ex. 4.1 and Overbye's lecture, Carson's
   integral by quadrature). Built: Carson's series / complex depth / first
   terms, Kron, potential coefficients, per circuit and stretch, sequence
   values ideally transposed and the coupling as built, zero sequence
   coupling between circuits on the same spans, transpositions along the
   line in the totals. Not yet: parallel lines elsewhere, a transposition
   plan, soil along the route. The draft: per circuit and section, from the
   cross-sections (mean height in the span, or several stations
   averaged): series impedance with earth return (Carson, or its complex
   depth approximation) and the earth wires reduced out, as phase
   matrices and as positive, negative and zero sequence values; shunt
   capacitance and susceptance (potential coefficients with images);
   mutual coupling between circuits on the same structures and with
   parallel lines; transposition (a plan along the line, or ideal).
   Data to add: each wire's resistance and geometric mean radius (the
   wire library has `[cable.electrical]` already), soil resistivity along
   the route.
2. [ ] **Basic load flow** (core) — buses, the project's lines with their
   parameters, a slack bus, generators, loads and transformers as simple
   models; voltages, currents, power flows and losses in steady state,
   balanced first (Newton–Raphson), unbalanced from the phase matrices
   later. The current each line carries set beside its thermal rating
   (ampacity, existing) and usable as the current of the field
   calculation.
3. [ ] **Exchange** — the parameters exported for network calculation
   programs in an open format (to choose: CIM/CGMES line parameters, or a
   simple table).
4. [ ] **Magnetic field (core; first of the fields — decided 2026-10-27:
   "magnetic field first").** Draft,
   to discuss. The magnetic flux density is textbook (Biot–Savart), so
   the calculation is in the core like the line parameters; the limits
   and the rules of an ordinance (which current, which places, which
   limit) come from a plugin's parameter file (for Switzerland the NIS
   ordinance, NISV: in the LeV plugin or one of its own), never typed
   into the core. Reference for what an ordinance asks: the BAFU's NISV
   enforcement guide for high-voltage lines (2007 draft for trial, still
   current; sections 2.4 and 8.1.4), kept in the project's private documents.
   - **Method (3D).** Each conductor and earth wire as solved in a
     weather case (the polylines the solver gives: sag, line angles and
     finite lengths as they are), a bundle subconductor by
     subconductor, carrying a complex current (rms magnitude and phase
     angle); the field of each straight segment in closed form
     (Biot–Savart for a finite segment), summed as phasors per
     component; reported as the rms of the vector,
     \( B = \sqrt{|B_x|^2 + |B_y|^2 + |B_z|^2} \) (as the NISV asks;
     the largest value over the cycle — the ellipse's major axis — given
     beside it). The ground's return currents left out at first (their
     image lies at the complex depth, hundreds of metres down at 50 Hz:
     said as an assumption and its size estimated in the theory page);
     the line's own wires only, then other lines in the corridor (the
     cross-sections' extension point). A **2D variant** on the
     cross-sections (infinite straight parallel conductors at the span's
     mean height) for quick profiles, refused or warned where the NISV
     guide says 2D is not valid: within reach of a line angle over 5°,
     near crossings, on spans between differently arranged structures.
   - **Currents.** Per circuit: given (A), the wire's thermal rating
     (the ampacity OpenOHL already computes; the NISV's governing current
     is the thermal limit current at 40 °C and 0.5 m/s wind), or later
     the load flow (step 2). The direction of the load flow per circuit
     as a sign (the NISV's governing combination of directions; BAFU's
     LFS spreadsheet finds it from operating data); balanced phases, no
     harmonics; phase angles from the systems (L1 0°, L2 −120°, L3 +120°
     by default, a transformer's fixed shift added, e.g. Yd11 +30°).
     Systems of two frequencies (16.7 Hz rail, 50 Hz) computed apart and
     added as \( \sqrt{B_{16.7}^2 + B_{50}^2} \).
   - **Where.** Profiles across the line at stations (every span's
     lowest point by default, ±50 m, 1 m above the ground — heights as
     the parameter file says), grids on a horizontal or vertical plane
     (isolines: the 1 µT line of the NISV), and given points: **places
     of sensitive use** (OMEN) as point objects of the project, typed or
     taken from the survey's buildings class or a building file, each
     with its use and height(s). The modelled length: the whole line, or
     at least five times the 1 µT reach before and after (the NISV
     guide's rule), checked and said.
   - **Earth wire currents** (the NISV guide: optional, included when
     the program computes them): first from the impedance matrix the
     line parameters already give (an infinitely long earth wire,
     earthed everywhere: \( I_e = -Z_{ee}^{-1} Z_{ep} I_p \)), then
     per span with the towers' earthing (a finite earth wire, the
     footing resistances: Nguyen, Liebermann, Schegner, TU Dresden 2024
     — needs a measured earthing resistance per structure, not the soil
     resistivity column).
   - **Results.** A window (Checks › Electrical › Magnetic field…) and
     `ohl electrical magnetic`: the profiles plotted (B against the
     distance from the axis, per station), the isolines drawn on the
     cross-section panel and in plan on the 3D view, the values at the
     OMEN in a table with the limit and the margin, CSV; out of date like
     the other checks. The NISV form's numbers (the 1 µT line's width per
     span) for the site data sheet.
   - **Phase arrangement.** Later: the arrangement of phases on a
     double-circuit structure that gives the smallest field (the NISV's
     optimisation duty for old lines), tried over the permutations.
   - *Built in part (2026-10-27; built, in active development, not
     approved yet):* `ohl electrical magnetic` and Checks › Electrical ›
     Magnetic field…, [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/magnetic-field.md),
     8 validation cases (electrical-030…037). Built: 3D on the solved
     wires (finite segments, subconductors, phasors; B and the cycle's
     largest value), 2D at the station or the span's mean with warnings
     (line angle over 5°, differently arranged structures), currents
     given or the thermal rating (command line) with a direction per
     circuit, frequencies combined, induced earth wire currents (infinite
     earth wire), profiles (every span's lowest point by default), grids,
     points from a CSV, an optional limit with margins and the limit
     line's extent, the modelled length rule said. *Built 2026-10-29
     (decided: cuts across "to show what happens near buildings", from
     the top, 3D with the performance checked; every modelling setting
     with its effect and time):* levels as a table (display only), the
     isolines from above, the field in every cross-section panel open,
     volumes (isosurfaces in the 3D view, OBJ), shorter wire pieces, the
     wires modelled within a distance (default: the whole line), each
     drawing's distance off its level and each setting's effect measured
     at every run, time estimates from this computer's speed. Not yet:
     places of sensitive use as project objects, the thermal rating in
     the window, crossings and other lines, the earth wires per span with
     the towers' earthing, the phase arrangement search, the site data
     sheet's numbers, a limit from a plugin's parameter file, a published
     profile in the validation.
   - [x] **Option: the jumpers** as current paths (decided 2026-10-29) —
     *built 2026-10-29, in active development, not approved yet*: a
     jumper between two section ends of one phase carries its phase's
     current as solved (on by default); taps and mixed phases left out,
     said.
   - [x] **Option: the structures' steel** (decided 2026-10-29) — *built
     2026-10-29, in active development, not approved yet*: the earth
     wires as a network through every structure's earthing resistance
     (a new structure and line value, 10 Ω assumed when not given), the
     structures' currents as paths down their axes; the steel's
     permeability not modelled (its effect estimated in the theory: under
     0.25 % at 1 m from a 5 cm member). Not yet: the currents shared over
     the legs, a substation's earthing grid at the line's ends.
   - [x] **Continuity between the views' tiles** (decided 2026-10-29) —
     *built*: grids from above and volumes laid on one path along each
     run of spans, mitred at the line angles.
   - **Validation.** Closed forms (one infinite straight conductor; a
     balanced three-phase flat line, whose field falls as 1/d²), a finite
     segment against numerical integration, published profiles (to find:
     IEC 62110 annex examples, CIGRE TB 375 and the papers validated
     against measurements, e.g. Bürgi et al. 2017 for Swiss lines); the
     validation rests on public sources and closed forms.
5. [ ] **Electric field (core, after the magnetic field).** The charges
   from the potential coefficients the line parameters already have
   (\( q = P^{-1} V \), images in a ground plane, the earth wires at
   zero potential), the field of the line charges and their images at
   1 m above the ground; the NISV's governing state for it (the highest
   operating voltage, the largest sag, a circuit that compensates
   another taken as switched off and earthed), a slope across as a
   tilted plane; 2D enough (the guide), 3D with the solved wires later.
   Validation as above (closed forms, published profiles).
   *Built 2026-10-29 (engine and command line; in active development,
   not approved yet):* `ohl_electrical::electric`, `ohl electrical
   electric`, [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/electric-field.md):
   charges per span \( q = P^{-1} V \) (earth wires and voltage-free
   circuits at zero), 3D from the solved wires and jumpers as pieces of
   uniform charge in closed form, the ground a plane fitted under each
   point (the question "what's easier and actually better", answered,
   to confirm), 2D line charges; profiles, points, cuts, volumes. The
   window in OHL-Design *built 2026-10-29 (in active development, not
   approved yet)*: Checks › Electrical › Electric field… (voltages per
   circuit, nominal by default, 0 kV voltage-free; 3D/2D, jumpers, ground
   plane radius, profiles, limit, points; the cross-section panels and
   volumes on the layer *Electric field (isolines, surfaces)*; inputs kept
   in the project). Not yet: isolines from above, a published profile in
   the validation, the structures and objects (not modelled, said).
6. [ ] **Audible noise and a cross-check of the fields — a plugin for
   hvlbuzz.** [hvlbuzz](https://fkh-ch.gitlab.io/emc/hvlbuzz/index.html)
   (FKH, Switzerland; a Python library on a Rust core, `ebl`) computes the
   electric field (V/m), the magnetic flux density (µT, RMS and complex)
   and corona audible noise (dB(A), BPA method) of AC and DC lines from
   the phase systems' geometry, bundles, voltages and currents, guard
   wires, terrain slope and soil resistivity, at any points, with contour
   lines. A plugin would:
   - take the core's cross-sections (above) at the stations asked
     (every span's lowest point, a list, or a profile along the line), the
     voltages (rated or highest) and the currents (given, load flow, or
     ampacity) — every input from the project, nothing typed twice;
   - call hvlbuzz for profiles across the line (e.g. ±50 m at 1 m above
     ground) and at given points (sensitive places: houses from the
     cadastral or 3D-building data, the survey's buildings class), in
     the weather cases asked (rain/fair weather for the noise);
   - give back tables and profiles (plotted in a window, exported), the
     field and noise contours drawn on the cross-section, and values
     against limits **given in the plugin's parameter file** (an
     ordinance's installation or exposure limits, never typed from
     memory; for Switzerland the NIS ordinance, in the LeV plugin or a
     plugin of its own).
   - Built as a **Python plugin** first (hvlbuzz is a Python library; the
     Python console and plugins need the build with Python, not the
     current release builds), or as a WebAssembly plugin on the Rust core
     `ebl` if its licence and API allow. *To check before building: the
     licence of hvlbuzz and ebl (not stated on the documentation page),
     the method's validity range, and their published validation.*
   - A small core addition for it: a plugin extension point
     `cross-sections` (the cross-section record sent, tables and drawings
     given back), so any field or noise method can be added the same way
     (also, for instance, radio interference or surface gradient).
     *Field presets built 2026-10-31 (in active development, not
     approved yet; decided: "implement in the core what's required for the
     building plugin"):* a plugin's optional `field-presets` export
     decides from the points the host gathers (the manifest's
     `[field-input]`: LiDAR class roles, the ground thinned, survey
     codes, a reach) and the solved model where cuts (with a label) and
     points are needed (cuts at alignment stations, 2026-10-31); the core
     runs the magnetic or electric field — or both in one run, `ohl
     electrical fields` — there and gives the results back as one
     `ohl-field-results-set` JSON for the plugin's report files (`ohl
     electrical magnetic|electric|fields --preset-plugin`, [plugins](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/plugins.md#field-presets)).
     *The building plugin built 2026-10-31 (in active development, not
     approved yet; decided: "go ahead"):* `plugins/examples/building-cuts`
     clusters the building points (LiDAR role, survey codes), gives per
     building the governing and nearest-point cuts and the places of
     sensitive use per floor, and reports the buildings' summary (both
     fields' columns), the cuts' CSV grids and 1:1 SVG drawings per
     field, the places and a GeoJSON ([user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/analyses.md#building-cuts)).
     *Field plan templates and the report one cut at a time built
     2026-11-02* (in active development, not approved yet; tried on a
     real line, local): `.ohlfp` (title, logos, point classes, TIN or
     drawing in the cut, limits and isolines, wire colours, the weather
     per system), `ohl electrical … --plan`, `--system-case`.
     The field presets in OHL-Design: Checks › Electrical › Buildings
     (fields)… (2026-11-02); the `cross-sections`
     export for noise methods: not yet.
7. [ ] **Corona and surface gradient** in the core or the plugin: the
   conductor surface gradient per subconductor (Markt–Mengele or a charge
   simulation), the onset gradient (Peek) and the margin, per section —
   to decide whether it belongs to the plugin above.
   *The surface gradient built 2026-11-04, 2D only, in active
   development, not approved yet* (decided: "yes go ahead with 1-4 but only
   for the 2D cuts for the noise do not apply it in 3D as these are
   different usage"): in the core (`ohl_electrical::surface_gradient`), a
   charge simulation of every subconductor and earth wire over level,
   perfectly conducting ground (8 line charges at 0.3 r by a convergence
   study, 360 points round each); per span at its lowest point and both
   ends; per bundle the average maximum, the maximum and Markt–Mengele's
   value, kV/cm rms. Checks › Electrical › Electric field… (2D, *Surface
   gradient*) and `ohl electrical gradient`. Validated on closed forms
   (0.03 %) and against hvlbuzz (within 1e-4; 4e-6 converged),
   `electrical-066…073` ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/surface-gradient.md)).
   Not yet: the onset gradient (Peek) and margin, the noise itself
   (item 6), a published worked example, Markt and Mengele's original
   publication.

*Status (2026-11-07), built, in active development (not approved yet):*
the Electric field and Magnetic field windows share what they had word
for word in one module (`field_common`: the setup's inputs and how they
are kept in the project, the span and profile setup, the profile plot,
the notes of a run); each window keeps its own physics. Meant to change
nothing the user sees; the project keys are unchanged.

Methods from textbooks and papers (cited in a new theory page), each
validated against worked examples with their published values; the
plugins' methods validated by their authors, the comparison values in
the plugin's own tests.
> **Decision (2026-10-26):** Before the first release, put on the roadmap an
> electrical module for the necessary electrical calculations, like the
> impedance, or simply a basic load flow.
> **Decision (2026-10-27):** Draft the electrical module ideas, including a
> plugin for hvlbuzz.
> **Decision (2026-10-27):** Draft the fields, magnetic field first, from
> the public theory; go ahead.

### O22. Cable mechanics: further models
From a review of the cable mechanics on 2026-11-10 (the models offered,
against what line design practice uses). In the order proposed:

1. **Say the bimetallic model on the results.** A bimetallic conductor's
   aluminium takes compression without limit by default: above the knee
   the wire keeps the composite's expansion, which gives the **largest**
   hot sag (safe for clearances; the tension above the knee is then about
   1 % low). The other models — the aluminium going slack (bird cage) or
   a compression limit — give smaller hot sags: not on the safe side for
   clearances. No result says which model a conductor has: say it (the
   wire types and sections concerned; "not on the safe side" on the two
   other models, and on the tension of a case past the knee under the
   default), and put both in the safe-side list. *(Corrected 2026-11-10:
   this item first said the default gave the smaller sags; the
   bimetallic benchmark and the theory's source show the opposite.)*
   **Built 2026-11-11, in active development (not approved yet):** the
   notes per line (`ohl line`, `ohl tensions`, the zone check, `ohl
   internal`, thermal, `ohl sagtension`), the flags per weather case on
   the spans past the knee point, the theory section, both rows of the
   safe-side list, the benchmark `tbbim-003`. Still to do: the Sections
   table's cell and the hovers in the app.
2. **Strain strings as hanging cables.** A strain string is a straight
   bar with half its weight at each end. On a tight span that is a
   millimetre; on a slack span (a few kN, a substation span with heavy
   strings) the string itself sags by decimetres and the chord shortens by
   centimetres. A string as a heavy cable element (its own catenary).
3. **Sagging at a final condition and by catenary constant.** A section
   is strung at an initial tension. Wanted: the tension (or the catenary
   constant, or a sag) given at the state after creep or after load, the
   initial stringing worked back from it; and sagging found automatically
   against tension limits.
   **Built 2026-11-11, in active development (not approved yet):** the
   stringing given after creep or after load (`"condition"`) and by
   catenary constant (`"kind": "catenary_constant"`), line file 15, the
   initial tension worked back and said beside the value (`ohl line`),
   the section form and the Sections table, the benchmarks
   `finstr-001…004`; sagging to tension limits as a command (`ohl
   tensions --sag-to-limits`, `--write`), tension rules by catenary
   constant or tension (rule file 2), the benchmarks `saglim-001…002`.
   Still to do: the window's "Sag to these limits…", the initial tension
   in the Sections table.
4. **Wind on wires with a direction and with height.** The wind is one
   pressure, square to every span. Wanted: a wind direction (the part
   square to each span acting, with the part along it — a load case with
   the wind along the line loads the wires at angle and dead-end
   structures, which cannot be said today), the pressure growing with
   height above ground, gust and span factors as a design code gives
   them (the factors themselves from the code plugins), ice growing with
   height.
   **The direction built 2026-11-15 and 11-16, in active development
   (not approved yet)** (plan of 2026-11-15, its 15 questions answered as
   recommended; decided: "the current cases need to be identical", "add an
   option for the friction on the wire"): a weather case's wind direction
   (where it comes from, 0° from ahead, 90° from the right, relative to
   the alignment at each place; spans next to an angle point their own
   segment's direction, strings and bodies the bisector), a load case's
   own direction or a set of directions (the worst kept), the projected
   area by default with the cross-flow law and a friction along the wire
   as options, the vertical part on inclined spans, the structure bodies
   in their axes, the member wind's inclination factors (Part B, U5), the
   views by angles; every case without a direction bit for bit as before
   ([Wind on the line](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/wind.md)).
   Still open: the pressure growing with height, gust and span factors,
   ice growing with height; each element's own direction in the span
   load (planned, not built); a wind band's area along the line (one area
   today, said not on the safe side); compass bearings; a direction per
   span or structure (decided 2026-11-15: not now).
5. **A section left in the blocks, the other model.** A section not
   clipped in rolls over frictionless sheaves in every weather case. The
   other common model fixes the wire lengths at equal tension at the
   sagging condition and lets the strings swing: offer it as a choice
   (tension to 0.6 %, sag to a few centimetres, either way per span).
6. **Creep at elevated temperature**, for conductors run hot.
   **Built 2026-11-11, in active development (not approved yet) — the
   mechanism only:** a law as data of the wire type (`[cable.hot_creep]`,
   wire library 3), a time at high temperature with the line
   (`creep_stretch.hot`, line file 15), strain hardening between stages,
   the lengthening after creep by ruling span and finite elements, the
   notes (the user's coefficients and their source; "not on the safe
   side" without a law), benchmarks `hotcreep-001…003` with invented
   coefficients. **Blocked on sources:** no law and no coefficient is
   shipped until a copy is supplied of Harvey & Larson (IEEE Trans. PAS-89,
   1970) and CIGRE Electra 75 (1981); the family of forms is to be
   confirmed against them. Still to do: `ohl sagtension`'s final states,
   the Creep-Stretch window's table, the wire form.
7. **Smaller:** a partial break of a bundle (some subconductors); point
   loads in a span with a part across or along the line; gap-type
   conductors; a share of a span's pull per set where one attachment
   point carries several sets (today per point).
   **Built 2026-11-11, in active development (not approved yet):** the
   share per set at a shared point (the line sends each set's part of
   the pulls, line values 7; `sets` with `back` / `ahead` scales those
   sets only); the partial break of a bundle (`subconductors = k` of a
   load case's broken wire, load case file 5: the broken ones gone from
   the span, the tensions per wire left; since 2026-11-25 also hanging in
   the spacers, each its own case — O48; the form's field still to do).
   Point loads across or along (`force_across`, `force_along` on a
   span point's object, line file 15, finite elements; the ruling span
   says the point loads it leaves out; benchmarks `ptforce-001…002`; the
   object form's fields still to do). Gap-type conductors
   (`bimetallic_behavior = "gap"`, wire library 3: the outer strands
   unloaded in each section's stringing state, the knee point its
   stringing temperature; said "not on the safe side" on every result;
   benchmarks `tbgap-001…003`) — **the mechanism only: no primary source
   on gap-type conductors is in hand**, the theory cites none and the
   model is to be checked against one.

Three hand-sized comparison cases to keep with the benchmarks: three
inclined spans in the blocks, clipped, and in the blocks then clipped; a
slack span with heavy strain strings; ice given as a load with wind.
(Structures giving under the wires' pull: O7.)
> **Decision (2026-11-10):** To work on next.

### O23. Fields and line parameters: inputs and outputs
From a review on 2026-11-10.

1. **Line parameter totals by the wire's length.** The totals of a span
   are the values per kilometre times the span's horizontal length: low
   by the sag (0.1–0.3 %, said in the theory) and by the slope, which the
   theory does not say (1.5 % at 10°, 6.4 % at 20°). Take the wire's
   length, or say it.
   *Status (2026-11-11), built, in active development (not approved
   yet):* the totals over the wires' length as solved (sag and slope
   in), said in the results, both lengths in the table and the CSV;
   the values per kilometre are per kilometre of wire. Open: the
   jumpers' own length at strain structures; the wires' spacing square
   to a sloping span.
2. **A current per wire.** One balanced current per circuit is given.
   Wanted: magnitude and angle per phase (unbalance — far from the line a
   net current governs the magnetic field, so balanced-only input is not
   conservative there) and an earth-wire current typed instead of
   computed.
   *Status (2026-11-11), built, in active development (not approved
   yet):* a circuit given per phase (magnitude and angle, its net
   current said) and earth wire currents typed, in the window and on
   the command line; a result with a balanced circuit says "NOT ON THE
   SAFE SIDE far from the line". Open: per phase together with the
   currents at the end points; a typed earth wire current per span.
3. **The electric field's major axis and vertical component**, beside the
   rms of the vector (the magnetic field has both already).
4. **The voltage of the electric field**: the nominal voltage is taken;
   offer the highest operating voltage, and say which was used.
   *Status (2026-11-11), built, in active development (not approved
   yet):* a system's optional highest operating voltage (the user's
   value) and insulation level (high unless given; read by no check
   yet) in the line file and the systems table; the electric field and
   the surface gradient take the highest operating voltage where
   given, else the nominal with "NOT ON THE SAFE SIDE", and always say
   which voltage was used. Open: the two values in the plugin
   interface.
5. **Other lines in the same field run** (a parallel or crossing line of
   the project).
6. **Smaller:** milligauss beside microtesla; line parameters per unit on
   a base power.

Five comparison cases to keep with the validation (a single circuit on a
level span, magnetic and electric; with and without an earth wire and a
bundle; an inclined span; a double circuit with two phasings; line
parameters on a level and a steep span).
> **Decision (2026-11-10):** To work on next.

### O24. Clearances: the zone down to the ground, and reports
From a review on 2026-11-10.

1. **A vertical rule "down to the ground".** A vertical clearance rule
   looks above (or below) each point within its band in plan. A wire
   passing *beside* a tall object, below its top, is then not found by a
   vertical rule alone — on the unsafe side unless the class also has a
   radial rule or a screen. Wanted: an option of the rule making the
   point stand for the whole height from the ground up to it (a building,
   a mast: the zone is the band in plan, from the ground to the point
   plus the vertical distance), the default for the classes it suits to
   be decided.
   *Status (2026-11-11), built, in active development (not approved
   yet):* the rule option `to_ground` (the Vertical clearances window's
   choice, `ohl zones`, `ohl line`); a vertical point rule without it, a
   radial rule or a screen for its classes says "NOT ON THE SAFE SIDE"
   in its results. Its default (decided 2026-11-11: "use the same as for
   the TIN; if none then mention it"): a rule that does not give it
   takes it when all its classes are classes the terrain surface is
   built from (the class scheme's ground role), said in the results;
   mixed classes or no terrain class known: not taken, said.
2. **A horizontal-only measure between wires** (the distance in plan,
   whatever the height difference), beside the radial and the vertical.
3. **A printable clearance report**: per finding a cross-section at its
   place (the wire positions checked, the target, the required zone),
   beside the tables, the CSV and the drawings.
> **Decision (2026-11-10):** To work on next.

### O25. Vegetation and danger trees: questionable trees, work sites
From a review on 2026-11-10.

1. **Trees without ground nearby.** A vegetation point with no ground
   within the search distance is left out of the fall-in check and only
   counted. List them as *questionable* (where they are, why), so that
   none is silently unchecked.
   *Status (2026-11-11), built, in active development (not approved
   yet):* listed in the result, the panel, the CSV and a saved run
   (those within the tallest tree's reach of a span; at most 10 000,
   the nearest first; the counts stay). Open: drawing them in the
   views.
2. **Grow-in with a horizontal and a vertical distance.** Grow-in is one
   radial distance. Wanted: separate distances across and up (a rectangle
   round the wire), as clearance rules have, beside the radial one.
3. **Work sites.** Findings grouped into sites (neighbouring points as
   one area with its size and its worst finding), for the people who cut.
4. **Export for maps**: the findings and sites as KML and shapefiles.
5. **Decide the default of the ground stopping a falling tree**: the
   trunk rests on the ground today (the physical choice, said in the
   report); the full circle of the tree top flags more below steep
   slopes and is the conservative choice.
> **Decision (2026-11-10):** To work on next.

### O26. Sheets: free annotation, tables and pages
From a review on 2026-11-10 of what a sheet can hold.

1. **Free annotation on a sheet**: lines, arrows, clouds, dimensions and
   texts placed by hand on a given sheet (a remark tied to an object
   needs a CAD program afterwards today), kept with the project.
2. **Report tables on a sheet**: any table of results (clearances, loads,
   a bill of materials of the sheet's structures) placed as an inset,
   beside the revision and stringing tables there are.
3. **Title, notes and appendix pages** in a set of sheets, and several
   station ranges per route.
4. **A material list per structure** in its text block.
5. **The true plan** (not straightened along the alignment) above or
   below the profile as a choice, and a plan detail inset.
6. **DXF beyond R12**: line weights, true colours, embedded logos.
> **Decision (2026-11-10):** To work on next.

### Equivalence with the established line-design program (2026-11-14)
From a chapter-by-chapter review on 2026-11-14 of the user manual of the
line-design program most utilities use today, against OpenOHL (the
review itself is kept privately; the earlier reviews of 2026-11-10 gave
O22–O26). **Decision (2026-11-14):** "close all the gaps … to ensure
equivalence" — after the post insulators and the tables' copy, columns
and paste. Ranked by what would keep a utility engineer from switching;
sizes: S about a session, M two or three, L four or more. Known items
already on this roadmap are named, not repeated: wind with height and
direction (O22.4), strain strings as hanging cables (O22.2), the
clearance report (O24.3), sheets (O26), structure flexibility (O7),
equipment loads (O21), member code checks (O4), the validation report
(O11), translations (Phase 6).

### O27. Spotting by station
1. **A structure placed by station and offset** on an alignment, moved by
   station; **copies** of a structure, and copies every so many metres
   from one station to another. (M)
2. **A structure put into a strung span joins its wires**: a suspension
   set clamps the wire in, a dead-end set splits the section in two —
   today the strings are picked again by hand. (M)
> **Open question (2026-11-14):** spotting where? The plan and the
> profile take no tools (2026-11-01): a station window with the 3D view
> snapping to the alignment, or one spotting tool in the profile with the
> clearance line, or both.
> **Decision (2026-12-08):** as suggested — first the station window
> with the 3D view snapping to the alignment; a spotting tool in the
> profile later, if wanted.

### O28. Survey points with feature codes
A survey point's code says what it is — ground, an obstacle (a road, a
building, a crossing line) with its height and the clearances it needs,
an aerial obstacle — its symbol and label in the profile and plan. Today
the codes are kept but **every survey point is ground**: a coded crossing
is a bump in the terrain, not a target with its own clearance. Codes as
targets of the clearance rules, a survey-point clearance report,
obstacles in the clearance line and in spotting. (M)
> **Open question (2026-11-14):** the codes as classes with roles, as
> the LiDAR points have, so one rule set serves both?
> **Decision (2026-12-08):** as suggested — the same classes and roles
> as the LiDAR points, one rule set for both.

### O29. Existing lines from LiDAR
1. **The as-built fit written into the model**: per span the wire length
   that gives the surveyed sag at the survey's temperature, kept with the
   survey's date and temperature (a section "calibrated to the survey");
   today the fit is reported only. (M)
2. **A line built from the scan**: wires, structure tops and attachment
   points found in the cloud, catenaries fitted, structures and sections
   proposed. (L)
> **Open question (2026-11-14):** 1 as proposed? 2 wanted, or are
> existing lines brought in by import?
> **Decision (2026-12-08):** as suggested — 1 built as proposed (the
> as-built fit written into the model); 2 later, import first.

### O30. Construction outputs
1. **Stringing charts** for chosen sections, structures or circuits over a
   range of temperatures — initial or final, sags, tensions, catenary
   constants, wave times — as a report (today: one temperature per
   section in its window, a range through `ohl sagtension` only). (M)
2. **Clipping offsets for one pull** through several sections or a range
   of structures. (M with 1)
3. **Staking, further**: reference stakes (left and right, ahead and
   back), hubs, guy anchors with lead lengths, offsets at angle
   structures, a sheet per structure. (M)
4. **Leg extensions and guy lengths** from the terrain: each leg's length
   to the ground along its slope, the leg extension to choose. (M with 3)
> **Open question (2026-11-14):** which setting-out conventions (the
> stakes' layout) to follow.
> **Decision (2026-12-08):** "In some of the examples from [the
> established line-design program] the data can give you insights I
> don't know what more can be needed" — the conventions derived from the
> example data kept privately (nothing of it in public text).

### O31. Material management
Parts and assemblies on structure types and placed structures; a bill of
materials per structure; each item's status (new, existing, moved,
removed) with a bill per status and the difference between two designs;
on the sheets with O26.4. (L)
> **Open question (2026-11-14):** a parts library of OpenOHL's own, or
> left to the utility's ERP through the exports? Status per object, or
> two project lines (as built, as planned) and the difference?
> **Decision (2026-12-08):** "Probably a library can be necessary or at
> least implementable with also the possibility to simply connect an erp
> let's keep it flexible" — a parts library of OpenOHL's own possible,
> and a connection to an ERP; kept flexible. (Status per object or two
> project lines: still open.)

### O32. Units other than SI in the application
Every view, table, report and export in US customary units on request
(today SI everywhere; US output in `ohl sagtension` only). (L)
> **Open question (2026-11-14):** is a North-American audience a goal?
> **Decision (2026-12-08):** "Not now only eu" — not now.

### O33. Automatic spotting, second version
Several weather cases (clearance, uplift); clearance to obstacles (O28,
LiDAR classes), not only under the centreline; insulator swing limits;
required structures and positions (every angle point); extra-cost zones;
constraints from drawings and terrain slope; tension sections and ruling
spans iterated until stable; a report of what governed. Then a **pole
selector** (the lightest pole class for each place) and the **choice of
body and leg extensions**. (L + M + M)

**Built 2026-12-07** (in active development, not approved yet; the
[decision log](docs/development/decisions.md)): the **design condition
as a weather case** — Spot structures' *Design condition* and `ohl spot
--weather --case`: its temperature, ice and wind (an iced largest-sag
case can be given; with wind the whole sag taken as vertical); the
design temperature from −50 to 250 °C; the new line strung to the
tension giving the design tension in that case; every proposal's notes
say that the clearance is kept in that one condition only. Still one
condition per run: several weather cases at once stay for this item.

### O34. Reports as documents
A line summary (criteria, statistics, structures, attachment points with
mid-span and low points and the ground under them, sections with sagging
data, wire lengths, circuits), a criteria report, structure heights with
a flag above a limit (aviation marking), printed or PDF, and any report
to KML or shapefile. With O24.3. (M)

### O35. Stations: start station, equations, reversed alignments
An alignment starting at a given station, station equations (breaks in
the stationing) shown in the profile, sheets, staking and reports, and an
alignment reversed. Existing lines are known by their stations. (S)

Built 2026-12-06 (in active development, not approved yet;
[user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/tools-alignments.md#stations-start-station-station-equations-reversing-an-alignment)):
an alignment's **start station** and **station equations** (`back =
ahead`, in order; line file version 25 when given), typed in the
Alignments table (one change, one undo) and shown in the profile's
title, the profile sheets (grid at round stations shown, structures,
station band, range and title fields), the staking table and `ohl
staking`, `ohl line --stations`, the CSV and XLSX stations table and the
profile CSV and XML exports; a sheet range is typed in stations shown.
Every calculation and every station kept in the file stay distances from
the alignment's first point. **Reverse this alignment** (the Alignments
table's row menu): its points in the other order, the places kept by
station on it mirrored, structures, sections and jumpers unchanged — one
change, one undo; reversed twice, the same file byte for byte; the
solved sags, tensions and wire shapes the same with the wind cases
mirrored (tests). An alignment with equations is not reversed.
> ~~**Open questions (2026-12-06):** (1) the places still showing and
> taking distances from the first point; (2) reversing an alignment with
> station equations; (3) a section's wind side from the nearest
> alignment, at a junction another than the one it runs along; (4) the
> settings kept outside the line by station not moved by reversing.~~
> **Decision (2026-12-06):** "Unless it's very critical go ahead with
> recommendations" — all four as recommended.

**Built 2026-12-06** (in active development, not approved yet; the
[decision log](docs/development/decisions.md)):
(1) the stations shown and typed in the Cross-section window and the
profile's *Cross-section here*, the Distance and Stations measuring
tools, the span point places of the Span objects table, the properties
and the span tool, the station bounds of the Load cases per group
window, a structure's station in a load case's own list, the field
windows' cut rows, the spotting result, `ohl electrical magnetic|electric|fields
--cut` and `ohl spot --forbid`; a station in a gap refused, saying why.
Left as distances (said in the guide): a working set's station range in
File › Join a network, and a group rule's station bounds on *any
alignment*. (2) Reversing an alignment with equations stays refused.
(3) A section's wind side from **the alignment its spans are measured
on** (`solve::measured_on`): no section of the example lines or of the
synthetic countries of 400 and 600 pylons changes; on the country of
12 000 pylons 17 of 50 936 sections turn — phases whose other phases on
the same towers already took the wind from the other side. All 17 are one-span sections: tensions and sags the same, the swing
and transverse loads on the other side (the span's middle 4.6 to 15.9 m
from where it was, an attachment force 4.0 to 6.4 kN different, in high
wind and rime ice + wind) — the towers' transverse loads now add up
instead of cancelling, and phases of one span no longer blow towards each
other on the wire to wire swing arc.
(4) Settings kept by station outside the line, moved with a reversed
alignment: a later item (below).
> ~~**Open question (2026-12-06):** a jumper's wind side is still taken
> from the nearest segment of every alignment: at a junction, reversing
> one alignment turns the side of a jumper joining a section of the
> other (the example line's jumper at the junction: 0.1 % in the
> branch's tension). **Recommended:** take a jumper's side from the
> alignment of the sections it joins (the first section's measured
> alignment), as for sections — a core change of the wire solve.~~
> ~~**Open question (2026-12-06):** working the alignments out after
> every structure or section edit of an open line costs 0.22 s on the
> synthetic country of 12 000 pylons (10 ms on 600). **Recommended:**
> skip it when no section's structures nor any structure's place
> changed (a tension or a wire type edited), measured on the country.~~
> **Decision (2026-12-06):** "Unless it's very critical go ahead with
> recommendations" — both as recommended.

**Built 2026-12-07** (in active development, not approved yet; the
[decision log](docs/development/decisions.md)): a jumper's wind side
from the alignment its first section is measured on
(`Line::jumper_direction`; jumper solve, riser strings, the strings
holding it in the structure loads). No force changes on the example
lines and the countries of 400 and 600 pylons; on 12 000 pylons 7 of
43 041 jumpers turn and 6 more take a direction 89° away — over both
wind sides the largest force rises for 13 jumpers (+4 to +76 N) and 32
clamps (+0.5 to +42 N), falls for none. The alignments are no longer
worked out again after an edit that changes no section's structures
and no structure's place or routes (`solve::views_may_change`): a
tension edit on 12 000 pylons brings the wind sides up to date in
2–4 µs instead of 0.24 s; a structure moved still works them out again.
- [ ] Later: the settings kept outside the line by station (the field
  windows' cuts, a working set's range, a sheet range) moved with a
  reversed alignment, when wanted.

### O36. Distribution and joint use
Messenger wires with cables lashed to them (the ice on each cable),
stringing a bare messenger first; span guys and down guys per pole;
standard pole-top assemblies combined on a pole; an arm turned square to
a wire. (M–L)
> **Open question (2026-11-14):** distribution in scope, or
> transmission only? (Asked again 2026-12-08: the answer was not clear.)

### O37. Survey and terrain housekeeping
Survey points edited, turned off and on, filtered on import, codes
changed inside an area; survey points from DXF, shapefiles and KML;
shapefile backgrounds and map services (WMS); contour lines of the
terrain; a terrain from a profile only (old paper profiles); an arbitrary
profile between two points. (S each; the stringing direction is drawn
already.)
> **Open question (2026-11-14):** map services and web maps send
> requests to outside servers — allowed (the user's own server, off by
> default) or kept out?
> **Decision (2026-12-08):** as suggested — only to a server the user
> names, off by default.

### O38. Load cases by structure groups
Built 2026-11-15 (in active development, not approved yet): Line ›
Structures › Load cases per group — groups picked or by rules (types,
line angle, station on an alignment, dead end), a structure taking the
union of its groups' cases (in none: every case); the per-structure and
per-type sets read into groups; see the user guide's *Load cases per
group*; a ground elevation rule and a load case's own list (picked per
position where the case is defined) built 2026-11-15. From the plan of
2026-11-14 for load cases between the two applications (approved with
its recommendations; the model decided: the line transfers what the
wires do, the structure side decides what acts — construction stages are
OHL-Structure load cases): phases 0 to 3 built 2026-11-14 and 11-15 (one
user guide page, never silently absent, one name one meaning, the local
conditions reaching OHL-Structure, one way in — Loads for structures
gone —, the groups). Still open:
- a rule on the height; the design-code plugins tagging their cases so a
  group takes cases by tag (S);
- phase 4: an extra (own) OHL-Structure load case applying to every
  structure of a type or to one placed structure only, labelled so, the
  latter kept with that structure in the project (decided: both) (M);
- phase 5: the line's usage table showing OHL-Structure's last result
  per structure, dated, marked out of date when the line changed (S–M).

### O39. Also found, smaller
A background "design OK" flag per structure and section while editing;
a temperature typed for a section's display without a weather case;
reports to KML; draped orthophotos in 3D. (S each)
Further, from the same review, not ranked: photos per structure; the
loss of strength by annealing (needs a primary source); a departure-angle
report; a clearance-to-ground contour map; the thermal rating's wind
turned per span from one direction, and its results written back as
display temperatures; statistics of a table's selection and filling cells
as a spreadsheet does (with the tables' copy and paste); a cost factor
per site, and an automatic spotting taken into the project as a project
line; whole-structure interaction diagrams and capacities per component
(arms, braces) in the line's structure check; report layouts the user can
change; a display by catenary constant or swing angle; two attachments of
a strung section swapped. (S each)

### O40. Post insulators and rigid connections
From the plan of 2026-11-14 (asked: "put post insulators on structures
or on the ground so that we can make connections to a rigid piece").
Built, in active development, not approved yet
([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/post-insulators.md)):
- [x] 1 — a rigid jumper's wind in its end forces (2026-11-14; its shape
  stays straight).
- [x] 2 — posts in the insulator library (ratings as optional limits),
  fixed and braced (hinged) posts on structures, their load to the base
  with its moment, a jumper leaving a post's top at a fixed exit angle,
  the ratings in the string check (2026-11-14); a pivoting post held by
  what is attached to it and free when nothing is (decided 2026-11-15),
  an optional hinge friction.
- [x] 2c — posts on structure types and in OHL-Structure: a fixed post's
  moment sent with its force, a hinged post's forces only (2026-11-14).
- [x] 3 — the Add post insulator tool, its shapes, tables and guide
  pages (2026-11-14).
- [x] 4 — a post on the ground as a post support, a preset (2026-11-14).
  [ ] The pedestal as a structure type of its own (its weight and wind on
  the foundation: today said NOT ON THE SAFE SIDE).
- [ ] The post's deflection (a spring at its top from the data sheet's
  deflection) and its own ice.
- [ ] 5 — a rigid conductor (tube or bar) on posts: its own section, wind
  and ice on it, held at its ends and along it by posts (a continuous
  beam, its reactions to the posts), its deflection against an optional
  limit, thermal expansion (one support fixed or all, the safe side said),
  jumpers tapping onto it, drawn as a tube; posts along risers. (L)
- [ ] 6 — later: short-circuit forces on rigid conductors and posts (the
  standard's document needed first; no number from memory).
> **Open questions (2026-11-14):** 1. The case in mind: a line entry
> or terminal structure (conductor, post on the structure, tube to a
> sealing end), or a busbar on posts on the ground? It decides the order
> of 4 and 5. 3. On the ground: is the pedestal part of the post support,
> or a structure type of its own? 4. The rigid piece: a tube library, or
> tube dimensions given on the jumper? 5. Short-circuit forces needed?
> Then the standard's document first. 6. In OHL-Design now, or ground
> posts and busbars left for OHL-Substations? (Question 2, a rigid post
> by default: built so; the deflection not yet.)
> **Decision (2026-12-08):** as recommended — 1. a line entry first;
> 3. on the ground, the pedestal is part of the post support; 4. the
> tube's sizes given on the jumper; 5. short-circuit forces only with
> the standard's text; 6. busbars on the ground later.

### O41. LiDAR editing tools
From the plan of 2026-11-14 (asked: "make a plan of tools to edit the
lidar … mass selection based on a surface … delete what's in or out of the
selection … also a duplicate detection then I'll validate it before
moving forward with it"). **Nothing built: it waits on the answers
below.** Every tool is a selection, then an action. The selection is a
description (areas, a height band, classes, a corridor, combined) that
reaches every point of the cloud inside it, not only those drawn; the
action is previewed (counts per class, the time) and applied as one undo
step in the background with progress and Stop.
- Selecting: A1 an area clicked in the 3D view from above (decided 2026-11-14: "we could do in 3d from above" — the camera turned straight
  down when the tool is taken; the plan and profile keep no tool), the
  points inside or outside; A2 an area from a DXF polyline, a GeoJSON or
  shapefile polygon; A3 a corridor from the alignments or the conductors;
  A4 a height band above or below a surface; A5 classes, intensity,
  return number; A6 box and lasso reaching every point, not only those
  drawn; A7 add, subtract, intersect, invert; A8 saved selections.
- Acting: B1 change the class (the 10⁶-point limit lifted by batches);
  B2 delete; B3 crop; B4 export to LAS/LAZ; B5 shift heights (optional);
  B6 count and report.
- Cleaning: C1 duplicates — exact (same stored coordinates and class),
  same place with another class, near within a small tolerance (reported
  only: overlapping flight strips are real data); removal keeps one point
  by a rule (the first imported by default); C2 isolated points to a
  noise class (the criterion from its primary source); C3 points below
  the ground; C4 coverage gaps along the corridor; C5 overlapping tiles
  found at import (add all, skip duplicates, replace the area).
- Underneath: a deletion command in the session, a large action split
  into commands grouped as one undo step and sent through the server;
  `ohl pointcloud select | delete | crop | dedup | report` with the
  selection as a small file; one LiDAR editing window (Select, Action,
  Preview, Apply); the tools in the Terrain theme; a theory page.
- Phases: 1 deletion and undo, the limit lifted (M); 2 A1, A4, A5, A7, the
  window, B1–B3, the preview, the theory (L); 3 C1 and C5 (M); 4 A2, A3,
  A6, A8, B4–B6 (M); 5 C2–C4 and the command line (M).
> **Open questions (2026-11-14):** 2. Delete: *withheld* (the LAS
> flag: the points stay stored, drawn and checked as gone, undo is a
> flag; a later "Purge withheld points" removes them for good —
> recommended), or removed at once (each point kept in the log for undo:
> a large log)? 3. Duplicates: the tolerance for "near" (5 mm?), the
> point kept (the first imported?), same-place points of another class
> deleted or only reported? 4. Isolated points (C2) now or later?
> 5. Saved selections for everyone in the project, or per user?
> 6. Order: deletion and the area first, or duplicates first?
> **Decision (2026-12-08):** as recommended — the plan validated:
> 2. delete as *withheld* (the LAS flag), a purge later; 3. duplicates
> within 5 mm, the first imported kept, same-place points of another
> class reported only; 4. isolated points later; 5. saved selections for
> the whole project; 6. deletion and the area first. Building it is a
> later round.

### O42. Edits in OHL-Design as fast as on the server
**Decision (2026-11-19):** "And the check for the server per member can it also
be applied on the app itself? So that the process is as speedy" — "per
element modified instead of validating the whole thing". **Decided
2026-11-19, first in the [order](#next-in-order-decided-2026-11-19); items
1, 2 and 4 built 2026-11-19, in active development, not approved yet**
([performance](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#ohl-design-an-edit-taken-in-place-o42-2026-11-19),
[decision log](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-19-o42-and-o46-edits-in-ohl-design-in-place-the-tests-postgresql)):
the app's line is taken in place after a command the session applied in
place (on the whole synthetic country 0.85 ms instead of 587 ms an edit),
made whole only for a settings or library change, the session's whole
way or a line replaced meanwhile (said in the edit's report), proved on
random command sequences. **The solve after an edit built 2026-11-19, in
active development, not approved yet** (decided 2026-11-19: the solver's
internals may change, the results bit for bit the same;
[performance](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#the-solve-after-an-edit-o42-2026-11-19),
[decision log](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-19-o42-the-solve-after-an-edit-the-writers-lock-released)):
a solve's lookups worked out once instead of searched through the whole
line for every section and jumper (`ohl_line::lookups`), the route views
and the nearest route segment found by place, the sections of an update
solved over the cores — on the 2 000-pylon synthetic country the case's
solve after an edit in OHL-Design 0.35 s instead of 3.0 s, opening it
33 s instead of 21.5 minutes; the whole country (12 000 pylons) opened
in 3.6 minutes (before: not finished), an edit's solve 1.4 s; proved
against the searches on the examples and a synthetic country. Left:
still once per update over the whole line — the route views, the
jumpers' estimated loads, the lookups, each jumper's inputs compared,
the solved shapes copied — about 0.1 s on 2 000 pylons, more than half the
1.4 s on 12 000: to follow the edit as well (the route views kept and
changed only where a structure or an alignment changed).
Item 3 (views) stays as it is (decided 2026-11-19): the first frame after
an edit 57 ms on a 500-pylon country. The session already applies a command in place and validates
only what it touches and what refers to it (the country server's phase 3:
a move on the 12 000-pylon synthetic country in about 2 ms). After every
command the app then rebuilds its own line whole — a clone of the line,
every structure type resolved, the reference state checked over the whole
line — before it re-solves the touched sections.
1. Measure the app's edit, split (session, clone, resolve, reference
   check, solve, views), on the examples and the synthetic country.
2. Update the app's line in place from the command's applied changes:
   the changed objects replaced, structure types resolved only for the
   structures changed (and those whose type or library changed), the
   reference check only for what changed; the whole rebuild kept where it
   is needed (a library change, the creep-stretch, bimetallic or
   reference-state switches, a library's undo) and said. Proof: random
   command sequences — the line kept in place equals the line rebuilt,
   and the solved cases are equal.
3. Views: only the changed objects' chunks rebuilt, if measured costly.
4. Kept: only the cases shown are solved at once, the others after the
   settle (decided 2026-11-18).
Quality before speed: no computed result coarser, no file changed.

### O43. The swing band, jumpers and spans the wind lifts — what is left
From the reviews on a real line of 2026-11-16 and 11-17 (kept
privately). Built, in active development, not approved yet: the swing
band with levels, at least one every 200 Pa (within 0.063 m of the 10 Pa
steps on that line, inside the 0.15 m margin; the old band was up to
0.69 m outside); spans the wind lifts to or through their chord found
and checked at their 10 Pa steps; each distinct solve made once in a run
(cases differing only by their pressure share their solves: 69 to 84 %
fewer solves there); stiff jumpers solved along the rising and the
falling wind, a second still-air shape said, swaps between the band's
pressures solved every 10 Pa
([clearances](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/clearances.md),
[jumpers](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/jumpers.md)).
Still open:
- Jumpers: the margin 0 stays NOT ON THE SAFE SIDE (a jumper about a
  decimetre outside its band at a low pressure from one side); a
  jumper's other still-air shape (a loop stable to either side) is said,
  not checked — adding it as a position awaits a decision; a jumper
  with two shapes 0.2 m apart: a 10 Pa path, or a margin; the jumper
  paths' cost (6 to 10 times a windy solve's jumper part).
- A run's bands depend on which case is solved first (a span's axis
  through a dead-end clamp as first solved); the wire positions are exact.
- The clearance windows and `ohl zones` only say NOT ON THE SAFE SIDE for
  lifted spans (their states are fixed before the solve): their steps
  would need a second solve pass.
- The 0.3 mm per pascal of spacing behind the 200 Pa rule is measured on
  one real line and two example lines: a measured bound, not a proven one;
  winds at an angle above 1000 Pa and the ice series not measured again.
- A 500 Pa band takes minutes on a long real line (its slowest sections);
  a few sections fail some steps at high pressure along the line (one
  node held by slack strings converges slowly): each worth a look.

### Done and taken out of this list
Built, in active development (not approved yet); the details are in the
user guide, the theory and the [decision log](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md).
- **O1. Tutorial "Start from scratch"** (2026-10-25): eleven chapters in
  `docs/tutorial/`, Help › Start from scratch in both applications, each
  chapter's steps run by a test (`crates/ohl-app/src/tests/tutorial.rs`).
- **O16. Background maps imported into the project** (2026-10-25): an
  image layer is an orthophoto or a map (Terrain › Backgrounds › Import
  orthophotos or maps…), shown on the plan, the sheets and the plans,
  the maps first on the route and situation plans and the key map; links
  to public map services stay with O14.

## Unfinished or approximate (known limitations)

- **U7. Structure screen in OHL-Design**: drag handles for points in the
  line's 3D view built (in active development, not approved yet): points
  and wire points of the structure being edited, held to an axis or plane
  of its axes, snapped, one command each; a point of the type becomes the
  structure's own. A dragged point takes along the wire points whose
  strings all hang from it (given by length and direction or by their own
  position: the strings keep their length and direction); a wire point
  also held from another point (two strings to one wire point) stays and its strings change length,
  the status bar says so. Joints are shown but not dragged: they are
  edited in OHL-Structure only (a placed structure has no joints of its
  own). *2026-11-18 (decided), built, in active development, not approved
  yet:* in a placed structure's Edit window a wire point dragged turns its
  string about its attachment point (the length kept; held by several
  strings it moves only where every length holds, else it is refused and
  said), an attachment point dragged moves everything hanging from it;
  the strings come from the string library, their lengths read-only
  there, set by two angles; a click in the view selects the row; an edit
  solves the cases shown at once and the others later; Apply reaches the
  main views; *Put the project's strings in a library*, a one-off command
  for existing projects.
- **U8. Level 2 and 3 members**: now drawn (built, in active development,
  not approved yet) in the line's 3D view — as lines, and as solids of
  their library profile within the **solids distance**, its own setting
  in the Level of detail table (default 400 m, measured); a member
  clicked selects its structure and, in the open structure screen, the
  member — and on the plan and profile sheets on their own layer
  `OHL_MEMBERS` instead of the symbol. **Poles at levels 2 and 3** are
  drawn with their outline: in 3D a solid of their real outline by
  height (round or polygonal, tapered, solid or hollow) within the solids
  distance, a click inside it selecting the structure; on the sheets the
  silhouette in the profile and the outline at the ground line and the
  top in the plan, on `OHL_MEMBERS`. On request the plan sheets carry
  each structure's **elevation** beside the line (off, above or below;
  offset on paper; rotation, 90° by default) on the layer
  `OHL_ELEVATIONS`, overlaps warned about, stored with the drawing
  settings and shown by the sheet preview. Left: members with a
  `[[section]]` table of their own (no profile) stay lines (decided); no
  GPU instancing (the geometry is shared per type and moved on the CPU).
- **U11. Jumpers' pull: a case brought up to date edit by edit against a
  full solve** (found 2026-10-24 with the edit benchmark): on a real line
  two sections with taut jumpers and their pull have clamps up to 0.17 m
  apart at −20 °C between the two (the same before the speed work of
  2026-10-24). To find out whether the pull's iteration stops before it
  settles or settles where it starts, and to make both give the same
  answer (the full solve's, or the better converged one).
  > **Decision (2026-10-24):** Unless it can be fixed fast, keep it as it is,
  > but say it in the docs (done: the jumpers' theory, After an edit).
- **U13. Galloping check, left from its review** (2026-11-15; the faults
  fixed, the open points made safe the same day, see the
  decision log). Still open: the window runs in a weather case the
  parameter file does not name (said before Run) while the command line
  refuses it — align them?; pairs across adjacent spans or to another
  line's span are not compared (a simplification, said) — wanted?; the
  command line numbers spans from 0, the window from 1.
- **U14. Smaller items left from the work plan of 2026-11-10**: the
  profile sheet's side lines under the lowest arm, awaiting confirmation
  — the 0.5 m level tolerance, the wire's end height (not the arm's
  attachment) deciding the lowest level, the span's first structure
  deciding, the outermost by the mean offset of both ends; the field
  volumes not reused between runs (needs volumes per span); `ohl drawing
  --name` (the windows have a name since 2026-11-11); the thermal limit,
  ice shedding and lightning in the app read a vertical rule without
  `to_ground` as off, not by the terrain classes' default the clearance
  checks take (to look at); a plugin's own column for the insulation
  level stays until the plugin interface passes the core's value (O23.4).
  The version-management points of that plan: Part C, O47.
  *Done 2026-12-06 (the help review's small points, built as
  recommended, see the decision log):* one form of the user guide
  button in every window; ranges for the template window's string
  weights and for each number of Spot structures; the time at high
  temperature in the Creep-Stretch window; the load case form's *9
  Applies to*; the electric field's header naming the ground used; the
  menu path *Line › Sections › Electrical systems*; the jumpers' and
  the component load factors' NOT ON THE SAFE SIDE marks in full.
  *Done 2026-12-07 (the tables' questions 18–23 of the help review and
  the drawings' labels, decided 2026-12-07 as recommended; built, in
  active development, not approved yet):* the string limits' hover texts
  say they are checked by Checks › String checks; the Sections table's
  **Value** carries its unit in each cell (kN, or m for a sag or
  catenary constant; the other unit refused); the headers keep a unit's
  case (kV) and show *name [unit]* everywhere (Ω, Ω·m, kN/m², Pa, N·m²
  and the String library's and String shapes' sizes); after Apply a
  target the line's solve misses beyond the rounding is said with the
  value reached; *String builder…* instead of a glyph the fonts lack,
  with a test that no text uses a glyph the fonts lack (▾); the drawings'
  labels inside their drawings and off each other (41 fixed in 31
  drawings), checked without a browser by `tools/check_svg_labels.py`
  in `tools/check.sh`. *Done 2026-12-08:* the load cases' flow drawing's
  generator writes the committed drawing again.
- **U16. Terrain safe-side points of the help review** (questions 12,
  13, 16, 17 of batch D5a; decided 2026-12-06 as recommended). *Done
  2026-12-07 (built, in active development, not approved yet):* the
  clearance results name their ground and say NOT ON THE SAFE SIDE for
  a ground of the lowest LiDAR point per cell; LAS/LAZ imports read the
  files' coordinate systems and refuse another (converted only within
  one datum, when asked), warning when a file names none (kept in the
  cloud's notes); surface imports warn the same, report overlapping
  triangles and refuse those more than 1 cm apart; the LAS export's
  rectangle said in its window. *Done 2026-12-07 (follow-ups, decided
  2026-12-07 as recommended):* the measuring tools' values **here**
  (Height above ground, Clearance at a point) take the ground the checks
  use and the wire's radius as solved (iced) less the polyline's bound,
  as the checks do, naming the ground with its note; the thermal
  clearance window names its ground the same way and reads the checks'
  surface before its run. **Left:** a cell option *highest* or
  *median* for a ground the checks use (the lowest point per cell stays
  the default, said NOT ON THE SAFE SIDE); a geoid model for ellipsoidal
  heights (asked: it is a download).
  **Decision (2026-12-08)** on question 13: "It should be converted to
  the current system if coordinates are detected from another system" —
  built 2026-12-08: LAS/LAZ, survey-point and TIN imports convert another
  plan system into the project's (a surface's from the option `crs`, a
  LandXML `CoordinateSystem` or a `.prj`), saying from which to which and
  the largest shift; exact within one datum, else through the Helmert
  parameters (NOT ON THE SAFE SIDE where a datum needs a grid, said);
  refused only where no conversion is defined; another height system
  still refused with the reason (no offline transformation, no geoid
  model); on question 16: "This applies to only one ground. Multiple
  could be imported as this might be needed for foundation calculations
  later" — built 2026-12-08: the overlap check is within one surface; a
  second surface over the same ground is kept apart and named, the
  import saying which it overlaps; the checks keep the one surface
  chosen for them; on question 14 (the terrain theory's sources):
  "keep as is, I'll give the documents later".
- **U17. Drawing windows' points of the help review** (questions 24–29
  of batch D5b; decided 2026-12-06 as recommended). *Done 2026-12-07
  (built, in active development, not approved yet):* the cross-section's
  readout says *to the axis of …* and its hover text that it is no
  clearance (the checks' are), and that a LiDAR ground is its lowest
  points; the Phase plan window's intro describes the tracks and columns;
  the Plan set window's intro says a set always draws the drawings,
  orthophotos and corridor; the optimised paper's note names the
  ranking's steps in order; the hover text of the lines below the lowest
  conductor without its gap; the preset **Plan submission** of the
  Profile sheets' weather cases (the top wires at their least sag, the
  others at their largest, ESTI No. 235, 2.2.2 a)), said on the sheet.
  *Done 2026-12-08 (follow-up, decided 2026-12-07 as recommended):* the
  Profile sheets' weather cases per circuit key a section without a
  system of its own on a path that has one (a branch) by its circuit's
  name; only sections with no system on their whole path show as earth
  wires.
  **Left:** the preset on the command line (a template's `[cases]`
  value); question 30 (the paper sizes' sources, ISO 216 and ISO 5457,
  to add to the reference library; **Decision (2026-12-08):** "keep as
  is, I'll give the documents later"). *Done 2026-12-09 (fix round 6,
  question 1, decided as recommended):* the sheet's sag and stringing
  bands key a branch by its circuit's name, as the weather cases per
  circuit do (one rule, `ohl_drawing::circuit_keys`); only real earth
  wires as earth wires.
- **U18. Project, file and version windows' points of the help review**
  (questions D7-1 to D7-3 of batch D7; decided 2026-12-07 as
  recommended). *Done 2026-12-08 (built, in active development, not
  approved yet):* File › Export › The line… solves every weather case
  not solved yet and writes once all are (before, such a case went out
  without wires), the window saying so; every check whose results a
  span's local wind factor below 1 lowers says NOT ON THE SAFE SIDE,
  naming the spans, with the same mark in the theory; the Operation log
  shows each entry's project line, Reverse greyed out on another line's
  entries with why. *Also (2026-12-08):* the window's ✕ goes the way of
  File › Quit, asking about unsaved changes (before, only while
  hosting). *Done 2026-12-09 (fix round 6, question 4, decided as
  recommended):* the export's message names every section a solved
  weather case holds no wires for.
- **U19. The complete manual** (the help review; Decision (2026-12-06):
  "a complete manual of the software in the end so that people can use
  it"). The batches D1–D7, S1–S2 and V1 brought every window's page to
  the [help pattern](docs/development/help-pages.md). *Done 2026-12-08
  (batch M1, built, in active development, not approved yet):* the
  coverage audited again from the code — 174 windows of the three
  applications, all with a help entry opening a section that exists,
  171 to the pattern (3 rows of small dialogs lack only their picture); the book in the
  order Getting started, Tutorial, Workflows, the reference of each
  application, Theory manual, Validation, Glossary, checked by
  `tools/check_summary.py` in the full check; three workflow pages; the
  glossary with every term the reference pages define; Getting started
  and the introduction brought up to the applications
  ([review](docs/development/help-review-2026-12-06.md#the-audit-again-2026-12-08-batch-m1)).
  **Left:** the gaps M1-a (pictures of nine small windows), M1-b (a
  windows-by-title index), M1-c (general pages still mixing reference
  and workflow), M1-d (tutorial chapters for the ground, drawings and
  OHL-Structure). *Done 2026-12-09 (questions 38–42, decided as
  recommended; built, in active development, not approved yet):* the
  buckling factor's hover says the buckling lengths come from what braces
  the member when unticked (38); one name, *Insulator assemblies*, for the
  library and its table (39); "a network's server" in the user guide
  (40); the window *Wire clearances* (41); 42 kept
  ([decision](docs/development/decisions.md#2026-12-09-decided-and-built-the-ninth-round-of-follow-ups-u19-u21-u17-u18-o17)).
  *Done 2026-12-09 (gap M1-b):* the page [Windows by
  title](docs/user-guide/windows-by-title.md), made from the review's
  tables by `tools/windows_index.py` and checked to be current in the full
  check. *Also (2026-12-09):* the pictures of the Import LAS/LAZ window
  (no Convert tick) and of the As-built wires window (with *4 Time of
  scan*) taken again.
- **U20. OHL-Structure's safe-side points of the help review**
  (questions 31, 36 and 37 of batches S1 and S2). *Done 2026-12-07
  (question 31, decided 2026-12-06 as recommended):* a round pole
  without a drag takes SIA 261 Tableau 72's 1.2. *Done 2026-12-08
  (questions 36 and 37, decided 2026-12-08 as recommended; built, in
  active development, not approved yet):* the Load case editor's **Add
  ice** starts at glaze ice, 913 kg/m³ (before, 1 kg/m³), and a stored
  density below 100 kg/m³ is kept and said NOT ON THE SAFE SIDE in the
  editor, the load table and the FE results naming the case; a
  polygonal pole without a drag takes the member wind's 2.1 on its width
  across the corners (2.1 / cos(180°/n) on the diameter across flats;
  before, 1, said NOT ON THE SAFE SIDE), so a pole and a member of the
  same shape get the same wind
  ([decision](docs/development/decisions.md#2026-12-08-built-ohl-structures-safe-side-questions-36-and-37-of-the-help-review-as-recommended-u20)).
- **U21. The applications' size** (asked 2026-12-08: "the app is around
  350mb does it contain the book?"; decided 2026-12-09 as recommended).
  *Done 2026-12-09 (built, in active development, not approved yet):*
  the macOS bundles without the manual's Markdown sources beside the
  built book (the programs read them only where the book is missing),
  the shipped book without the parts Design and Development (linked in
  the public repository instead; `tools/shipped_book.py`, its links
  checked in the full check), its PNGs recompressed losslessly at
  packaging time, the programs stripped; the release workflow the same
  for Windows and Linux. The disk image 292.7 → 183.9 MB (OHL-Design.app installed 339 → 241 MB)
  ([decision](docs/development/decisions.md#2026-12-09-decided-and-built-the-ninth-round-of-follow-ups-u19-u21-u17-u18-o17)).
- *Done and taken out:* U10, named terrain surfaces in the thermal limit
  (2026-10-23); U12, the old `ols` names no longer read (2026-10-26; the
  on-disk and protocol names `ols_meta`, ALPN `ols/2` and the storage ids
  stay on purpose).

## Proposed stages (to discuss)

1. **Finish and settle** — the pieces in progress (Next up, above); docs
   checked against the apps (the tutorial, O1, and the folder rename, O2,
   are done).
2. **Usability, second round** — the items of O3 you choose; screenshots
   for the docs generated by a test so they stay current.

## Detailed record

### Phase 1 — Calculation core (headless)
*Goal: trustworthy single-section sag-tension engine.*

- [x] `ohl-cables`: conductor/wire library — area, diameter, weight, RTS, modulus, thermal coefficients, bimetallic (core/outer) properties
- [x] Stress-strain models: linear elastic, polynomial (initial / final / creep curves, per CIGRE/Aluminum Association practice), bimetallic split, aluminium compression limit
- [x] Creep models: creep-curve method (10-year curve); the linear wire models take creep as a given equivalent temperature shift (`linear_creep_temperature`, and `linear_creep_tension` scaled by the creep case's tension; see [Sag-tension](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/sagtension.md)) — *still open (corrected 2026-11-07): a time-based creep law, and working out the equivalent temperature instead of typing it (GitHub issue #12, "Creep: a time-based law")*
- [x] `ohl-sagtension`: exact catenary, parabola approximation, inclined spans, sag/tension/length/slack
- [x] Change-of-state equation; initial / final-after-creep / final-after-load conditions
- [x] Ruling-span (equivalent span) method for tension sections, plus exact equal-H section solution
- [x] Weather cases (temperature, wind, ice, combined) and tension limit criteria (% RTS, catenary constant, H/w); ice as radial thickness + density or as a load per length (density → wind diameter; without a density glaze ice, 913 kg/m³ — never the bare diameter, 2026-10-19); case files (`.ohlwc`) with tags, cases chosen per run
- [x] `ohl-wireloads`: additional loads on wires — point loads (N, 3D vector) and distributed loads (N/m, full span or sub-interval), permanent or per load case
- [x] Segmented-catenary solution for spans with point loads / partial distributed loads *(vertical plane; transverse components → FE wire model, Phase 4)*
- [x] Stringing charts output (CSV; PDF later with drafting)
- [x] CLI: `ohl sagtension job.toml` (report in metric or US units, CSV chart)
- [x] Non-linear model after the evaluation of a public-domain sag-tension library (2026-10-22, built, in active development (not approved yet)): the permanent set signed (a core steeper than its final modulus: after load, final equals initial at the load-stretch case); both final states reported, the governing one per weather case (the longer wire); tension criteria on the non-linear model, each in a condition (initial, after creep, after load), the governing one by iteration; warnings for states beyond a curve's `max_strain` (only where the cable gives one, decided 2026-10-22); validated on synthetic and invented cables against independent re-implementations (`nlstate-001…005`, `nlcrit-001…005`) — the Drake-like cross-check on curves of unstated source removed (decided 2026-10-22)
- [x] Sagging outputs (2026-10-22, built, in active development (not approved yet)): stopwatch, dynamometer, transit angle of sight, level sag and inclined-span correction, sag per kelvin, clipping offsets (clipped in at another temperature than sagged) — `ohl sagtension` `[sagging]`, the section window's Sagging panel; see [Sagging outputs](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/sagging.md)
- [x] Sections in the blocks over frictionless sheaves (decided 2026-10-25 — reversing "not wanted" of 2026-10-22; built, in active development (not approved yet)): the default — the wire's tension equal on both sides of each suspension clamp's sheave in every weather case, each span its own horizontal tension, the strings swinging along the line to balance; the section's length as before (every span at the given tension, strings plumb); the equal-H model the option *simplified (equal H)* (Criteria › Calculation options, `solver.blocks`, line file version 10); the sagging outputs, clipping in and `ohl sagtension` `[sagging]` follow; the ruling-span method keeps one H; every in-the-blocks result changes slightly (the example: H within 0.6 %, sags within 4 cm); validation `sag-004` *(the sheave's size left out)*
- [ ] Sheave friction in the blocks (later): needs a tension ratio per sheave and the pulling end
- [x] Performance: single section re-solve < 10 ms *(~60 µs for 20 spans; loaded span change of state ~1 ms)*
- [x] Validation: CIGRE TB 324 examples, textbook cases, hand calcs (2026-10-20, built, in active development (not approved yet)): 47 cases — catenary and the parabola's error, inclined spans and uplift, Irvine's elastic catenary, change of state (temperature, ice, wind, 150 °C, creep as a temperature), ruling span against the exact section and the FE strings, ice and wind loads, a point load's slope jump, a bimetallic knee point, blowout, the swing of one string and the forces of two strings to one wire point — each with a hand derivation and `benchmarks/reference/textbook_reference.py`; TB 324 sec. 2 (Table 2, dead-end strings), 5.2 and 6.1 *(TB 324's non-linear examples wait for published curves; see [Textbook and published cases](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/validation/textbook.md))*; 2026-10-21: the wire's own weight conserved in every calculation (a heated, crept or stretched span weighs what it weighs when strung; ice and wind per metre of the real conductor), 3 cases (`tbheat-001…003`: closed form, FE and ruling span at 150 °C), tb324-016 within the printed rounding; the weight from the data sheet's reference temperature (a wire type's optional `reference_temperature`, else 20 °C) taken at the stringing temperature, and a stringing temperature of 20 °C for new sections and jumpers (`tbwref-001…002`); the FE's ice and wind per metre of the stretched conductor, iterated with the solution (`tbice-001`; built, in active development (not approved yet)); strain strings with a resolved weight of 0 N keep the estimated weight, and the string catalogue no longer makes 0 N entries

**Deliverable:** `ohl` CLI + Rust library + Python bindings, reproducible sag-tension tables validated against published references.

### Phase 2 — Line model & terrain
*Goal: a real line described in data, with a ground profile.*

- [x] Line data model (`ohl-line`, `.ohl.json`): alignment, structures, attachment sets (insulator + wire points), wire sections, stringing, point loads (stations and offsets per route: see Routes below)
- [x] Point clouds in the project file (`ohl-pointcloud`, ADR-0007): import from LAS/LAZ, chunk × class blocks, point-source interface (database link as a plugin later)
- [x] Spatial chunk index (ADR-0008): fixed quadtree tile grid (`ohl_core::grid`), loose home tiles, index in the project file kept up to date by every command, area/tile queries (`ohl project tiles`, `ohl project query`), point blocks selected by area and counted per tile (basis for streaming and LOD)
- [x] Routes (DESIGN_GOALS §9): several alignments per line, structures shared between routes (Y structures, parallel routes rejoining), stationing, offsets and line angles per route
- [x] Coordinate systems (`ohl-crs`, pure Rust proj4rs + EPSG registry): points and whole lines (`ohl crs`), LV95 ↔ WGS84 matching swisstopo REFRAME to < 1 mm *(grid-based datum shifts via a PROJ plugin later)*
- [x] Searchable coordinate-system picker in the app (`ohl_crs::search`): by EPSG code, name, area of use or unit; code, name, unit and area per row; only the registry's systems the projection library computes (geocentric left out)
- [x] `ohl-terrain`: survey point import (CSV/XYZ, named columns incl. PNEZD), feature codes, breaklines, constrained-Delaunay TIN, ground heights, exact profiles along segments (route centreline and side profiles in the drawings)
- [x] Structure library v1 (`.ohls`, DESIGN_GOALS §10): one file per type, local attachment points, default insulator per set, extensions, placement (position, rotation, extension), derive types from an existing line
- [x] Insulator library basics (`.ohli`, DESIGN_GOALS §11): suspension, two-string and strain assemblies used by the solver (two strings to one wire point solved in lines as tension-only, slack strings reported)
- [x] Insulator assembly model (graph of nodes and elements): structure points (fixed), wire points (free), strings as bars between them — one string, two strings to one wire point, a string below two, strain (single and multiple), strings hanging from strings, compression allowed per string (flagged beyond its limit); sections sharing an assembly solved together, Dirichlet–Neumann by the stiffest section (see [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/wirefe.md#strings-hanging-from-strings)) *(post insulators and yokes as presets still to add)*
- [x] Multi-span sections solved in 3D (FE with suspension strings, wind per span, point loads); `ohl line` with 3D HTML viewer and CSV exports — compared with an existing line exported from another program (930 spans, median 1.1 cm) *(2026-11-06, built, in active development (not approved yet): the dynamic relaxation fallback no longer stops after 5 s of wall-clock time, only by its step count and the budget's time limit and cancel token, so its result no longer depends on how busy the computer is)*
- [x] Insulator behaviour in the 3D solve: a string's swing, the forces of two strings to one wire point & slack detection, strain assembly geometry *(from the FE solve; closed-form checks as validation cases since 2026-10-20: `tbins-001…005`, `tbrs-002…003`, `tb324-011`)*
- [x] `ohl-clearance` v1: vertical ground clearance of every solved span per weather case, violations in `ohl line --terrain --clearance` and in the viewer
- [x] `ohl-clearance` v2 (DESIGN_GOALS §13): vertical **and** radial clearances; rule files (`.ohlr`) per target — ground, LiDAR classes/roles, other lines, other wires of the same line (same span and between spans) *(2026-11-04, built, in active development (not approved yet): every step of a run counted with its own time left, Stop answered at once, the corridor test of the points faster with the same findings; 2026-11-06: the radial clearance to the ground kept within the reach — the requirement plus `search_margin`, a wire below the ground always counting — as the points already were, and `ohl zones` writes its progress every 30 s; 2026-12-06, Decision (2026-12-06): "Unless it's very critical go ahead with recommendations": **Ignore LiDAR points farther than** below what a point rule needs — its largest distance, vertically also the zone's width — said NOT ON THE SAFE SIDE in orange under the setting and as a note in the results, the distance kept as given ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/clearances.md#targets-and-how-far-points-are-read)))*
- [x] Clearances to the conductor's **surface** (2026-10-19): every check (ground, points, wires, zones, vegetation, galloping, right of way, distance between conductors, the thermal clearance limit) takes the conductor's radius — iced in a case with ice — and the polyline's bound (the solver's `polyline_error`, sagitta on the catenary's smallest radius of curvature H/w) off the distance to the axis; the radial ground distance from 0.5 m samples lowered by its sampling bound; galloping ellipses as circumscribed polygons — each on the safe side, labelled **Conservative** (validation `clearance-surface-001`)
- [x] Clearance envelopes over several weather cases (lowest clearance and governing case per wire and rule), different cases per wire in wire-to-wire checks (`case_pairs`), rules limited to cases; sheets draw every case
- [x] Exclusion zones in clearance rules: near the wire ends (`exclude_near_ends`) and spans at given structures (`exclude_spans_at`, e.g. cable terminations)
- [x] Electrical systems (`systems`: AC/DC, voltage, frequency, phase angles or pole polarities) assigned once per conductor path (sections joined by jumpers); clearances by voltage — tables or formulas per rule (so per LiDAR class group), pair voltage higher / sum / actual difference between conductors; unknown voltages refused before checking
- [x] Bundled conductors: `bundle` subconductors on a circle with `bundle_spacing` (e.g. 4 × 400 mm) and optional rotation; insulator weight shared by the subconductors in the solve; clearances to the nearest subconductor
- [x] Electrical wire type data in the wire library (`[cable.electrical]`: AC resistance by temperature, DC resistance, geometric mean radius, emissivity, solar absorptivity; resistance units) — filled by a local importer from another program's files until an importer is decided
- [ ] Rule editor tool (per LiDAR class)
- [x] Plan & profile views per route (`ohl-drawing`, `ohl line --drawings DIR`): straightened plan + profile with ground, side profiles, clearance line, structures, wires by phase, violation markers — SVG and profile CSV — sheets on A0–A4/custom formats split at structures (only at a structure on the line or a free alignment point, the break clearance, `--break-clearance`, default 2 mm on paper, from every other structure drawn; with no free break the sheet runs on, warned; a sheet preview over the app's profile and plan; the line width `--plan-width` decides what is drawn along the line, one setting with the app's profile; the export settings kept in the project per project line), title block with logos, separate plan scale across the line *(DXF, PDF, PNG and XML since Phase 5, `ohl drawing`)*; since 2026-10-20 (built, in active development, not approved yet) sheet templates (`.ohlsheet`; built in, project, library folder, plugin presets) with band rows, legend, key map, scale bars, north arrows, corridor, revisions, fields, the line's versions in roles, wires by kind, lines below the lowest conductor, datum steps; LiDAR dots in the profile and plan, the ground along the corridor's near and far edges, the template's own legend words, `[if_empty]`
- [x] Display: phase colours per circuit/phase, configurable per project (by phase label) and per section, legend in the viewer (DESIGN_GOALS §12)
- [x] Jumpers connecting sections at dead-ends or taps (slack catenary between solved clamps, length or sag input, optional support string, weather loads, ground clearance; DESIGN_GOALS §12) *(clearance to the structure body still to come)*

**Deliverable:** load a survey + structure positions, compute wire positions and ground clearance violations from CLI.

### Phase 3 — Desktop application MVP
*Goal: engineers can build and inspect a line interactively.*

- [x] Application shell (`ohl-design`, egui + wgpu, ADR-0009): background loading and solving, dockable views sharing selection and weather case; edits go through `ohl-session` commands
- [x] `ohl-render` basics: wgpu lines (pixel widths), points, shaded surfaces with depth and anti-aliasing; origin-relative precision; orbit camera; headless images
- [x] `ohl-render`: chunks on the project grid streamed in and out by distance, render distance per layer, three levels of detail (terrain grids, LiDAR shares, structure simplification, thinned wires and bundles), frustum culling, a level-of-detail table per layer in the app
- [ ] `ohl-render`: GPU instancing of structures and hardware, occlusion culling, wires tessellated on the GPU from catenary parameters, structure mesh LODs from the library, labels
- [x] Plan view, profile view, 3D view with synchronised selection; properties of structures and spans in every weather case; layers; LiDAR points by class role and ground from LiDAR
- [x] Live update while editing (Move window: the shown case re-solves the touched sections as values change; one command on Apply)
- [x] Tools as a Minecraft-style hotbar (1–9, wheel when captured) with an inventory (E, drag and drop), remembered
- [x] No tool in two menus (2026-10-20, built, in active development): tools live in the Tools menu and the inventory, by theme; the Structures menu keeps libraries, tables, display options, Spot structures and Angles around structures. Structures › Add structure… and Place on alignment points… removed: the Add structure tool on an alignment point does both (its window's **Also on other points of this alignment**: the other points ticked, a row's own type, base on the ground or at the point's height, one command); New structure from a template… moved to the Tools menu's Structures group (a command, also on the quick bar)
- [x] 3D navigation: fly with W A S D, Space/Shift up/down, Ctrl faster; control schemes as data (Orbit; Minecraft creative with captured mouse, crosshair selection, Escape to free) — more schemes and editing later
- [x] Tools act on left-click (an option from 2026-10-19, always so since 2026-10-26): a left-click uses the tool held (Select held: it selects), a right-click opens the object's menu, in the 3D (every scheme), plan and profile views; drags unchanged
- [ ] Command palette, keyboard workflows, explainable results (click value → inputs & references)
- [x] Editing through the session in the app: move (drag or typed position) and delete structures (confirmation listing what goes with them), undo/redo, incremental re-solve of every case
- [x] Structures and strings in the app: Add structure (on the ground, type from the library), Add string, Edit (structure, string in the structure's axes, override of a type's string) and Delete (structures, strings, sections, jumpers) tools, one session command each *(spotting by hand on the profile still open; automatic spotting: Phase 5)*
- [x] Wire stringing: String wire tool (strings in order → section window: wire type, circuit, system, bundle), sections edited and strung again through new points; sagged to a tension or a sag (ruling span or chosen span); status in the blocks (rolling: equal tension in all spans in every case, default) or clipped in (unstressed lengths per span) *(tension criteria by weather case still open)*
- [x] Clearance violation display: Clearances tab (rule file, violations of the shown case re-checked after edits in the background, click to go there), red marks in 3D and plan *(reports: `ohl line --clearance-csv`)*
- [x] Clearance rules by voltage in the app (2026-10-20, built, in active development): every rule distance — the Clearances tab's rule editor (rules of the chosen file edited in place, comments kept, each change one undoable command), the Vertical / Radial clearances windows and their Add a rule — as one distance, a table "up to kV: distance" or a base plus an amount per kV, with a preview at the project's voltages; 2026-10-21 (built, in active development (not approved yet)): one shared editor everywhere (rule editor, clearance windows, vegetation panel, safety volumes) with a form selector "One distance | Table by voltage | Base + per kV", every value a framed field with its unit in place, table rows with × (remove) / + Add row / Sort by voltage, a live line of the distances at the line's voltages, read-only previews greyed "(preview — Apply to edit)"; Load preset… with the rule presets of the enabled design-code plugins (optional `rule-presets` export, interface 0.3 unchanged for older plugins), merged or replacing, one command; `ohl code rule-presets` *(the example codes give none; presets that need geometry the rules cannot express — e.g. a distance growing with the distance to the nearest structure — wait on the engine)*
- [x] Weather cases › Merge duplicates (proposed 2026-10-21; built 2026-10-24, in active development (not approved yet)): Criteria › Merge duplicate weather cases… — the cases of the same physics (`WeatherCase::same_physics`) in groups, each merged into the case kept, every name of the others renamed in one undoable command: the project's rule files (`cases`, `case_pairs`, tension rules), load cases (`weather`), galloping files, sheet templates' `[cases]`, the line's creep-stretch cases and the weather cases sent to the structures; the cases shown and the sections' display cases follow *(saved performed checks are not rewritten: records of a run)*. Design-code cases matched to the project's the same way (no case created twice)
- [x] Library editors (wires, insulators, structure types, weather cases): fields with units, known fields to add, checked as typed, comments kept; files browsed or created anywhere (system file dialog) and used for the model; the model reads its libraries again on save
- [x] Menu bar (File, Edit with Snap, View pages and layers, Lines, Tools, Checks on demand, Terrain, Structures and Sections with their libraries and tables, Criteria, Parameters, Plugins, Help) and a customizable quick bar; pages closable and reopened from View
- [x] Circuits table (2026-10-21, built, in active development (not approved yet)): circuits as objects of the line (`circuits`, line file version 7, the same unreleased raise; OHL XML `<circuit>`; a project's settings row `circuits`) — id, name, optional system, description, members (conductor paths, by their first section), phases, sections, notes; added, renamed (the sections follow), given a system, deleted (paths in none after, confirmed), paths taken out and put in, one command per Apply; *Assign to circuit…* in Properties for a wire's whole conductor path. Following the connections: a conductor path in two circuits, two paths of one phase not connected, a path of another system, a repeated name — refused (files written so are read, noted); no merge. Files before: one circuit per name on the sections (id the name), the same results
- [x] Table editing: structures, sections, strings, jumpers, electrical systems, alignment points, weather cases (written to the case file) — every value typed in, rows added and deleted (dependents confirmed), renames followed by what refers to them, section targets (tension or sag in its display case), per-section display weather case; one command per Apply, sorting, filter *(paste from spreadsheets still open)*
- [x] Alignment points drawn in 3D and plan, selected, edited, deleted and added (tool and table); the profile follows
- [x] LiDAR points (2026-10-20, built, in active development): every point drawn can be clicked and snapped to, and no other — the 3D view's nodes or chunks drawn in the last frame, the profile's dots, none in the plan (a click looked at the sample loaded at opening before); the Edit tool's **LiDAR point** window changes a point's coordinates and class (classes of the project's scheme by name), read-only for viewers; the `change_points` session command changes the stored cloud point by point (blocks, levels, bounds, counts), logged, undone bit for bit, through the server; clearances checked again, the ground from LiDAR built again; **box and lasso selection** (Alt + drag, Alt + Shift + drag in the 3D view and the profile) of the points drawn, their class changed together as one command (class filter, at most 10⁶ points a command, packed in the log; 10⁶ points selected, changed and undone in seconds)
- [x] Danger-tree panel (2026-10-20, built, in active development): wind steps beside or instead of the swing arc (CLI `--wind-step`, `--wind-sides`); required clearance and allowance A by voltage (CLI in the rule file's forms); the vegetation classes chosen (tick menu; CLI `--classes`); every grow-in and fall-in point drawn in two colours of the user's, no line to the worst point; a dockable panel whose layers show only while it is open; every setting explained with live drawings, grouped with links to the user guide; runs saved in Performed checks and reopened (out of date when the line, points or ground changed); design-code presets of the check (`[vegetation]` in a rule preset) with their weather cases (since 2026-10-21 matched to the project's by physics first, then by name: an equivalent case of the project used, only the others created); preset dropdowns grouped by plugin in the rule editor, the clearance windows and the panel *(since 2026-10-21 the cross-section view shows a cut across a span, see below; the check's points in it still to come)*
- [x] Results out of date (2026-10-20, built, in active development): every result computed on demand (vegetation, as-built wires, vertical and radial clearances, galloping, distance between conductors, structure loads, thermal clearance limits, costs, spotting, the Clearances tab) keeps the revision of the line, the LiDAR points and the ground it was computed from (content hashes: an undo back clears it); a banner with Run again when it changed, layers drawn from it dimmed; nothing dropped, nothing run again by itself *(a change of the wind side shown is a view setting: not tracked)*
- [x] Cross-section view (2026-10-21, requested; since 2026-10-22 a 3D panel, requested; built, in active development (not approved yet)): C (View › Cross-section…, a structure's menu, the profile's right-click) opens a window — a station on an alignment or a structure (searchable list or clicked in a view), depth ±10 m by default, width the line width —, then the cut as a 3D panel of its own (several at once): perpendicular to the alignment (the bisector at an angle point) or in a structure's cross-arm plane; the 3D view of the line clipped to the slab (renderer clip box, only the chunks and point nodes meeting it built, indexes shared with the 3D view): terrain, LiDAR points, wires and jumpers of the cases shown, structures, ground lines and every other layer; opens in the front view (orthographic, looking ahead, 1:1, axes, scale bar, station label), then orbit, pan, zoom and fly as the 3D view, ⌂ / Home back to the front view, orthographic / perspective; picking, tools, handles, layers and cases as in 3D; hover readouts in the plane; ◀ ▶ , . steps and ⏮ ⏭ structures carry the camera; the main 3D view outlines each slab, a click on it brings the panel forward *(not yet: the swing band, the clearance circle, a gizmo to drag the plane, export of the front view to SVG/PNG/DXF)*
- [x] Check windows (2026-10-21, requested; built, in active development (not approved yet)): **Run at the bottom left** of every check window and page (Vertical and Radial clearances, vegetation, safety volumes, galloping, as-built wires, distance between conductors, thermal, structure loads, bill of materials, spotting, the Clearances tab), in a footer that stays visible (the body scrolls above it), with Stop and the progress while it runs (`check_help::body` / `footer` / `run_button`); a check's marks in the views taken off when its window or page is closed, back when it is opened again (the vertical / radial windows and the Clearances tab, as the vegetation panel and the safety volumes); **a rule's voltage filter is optional** — with a table or base + per kV hidden behind "Only for some voltages…" (off), old files' filters kept and shown; a window row keeps all of a rule's voltages (`ZoneRule::voltages`, no longer one row per voltage); the rule editor shows the filter, offers **Merge rules by voltage…** (previewed, undoable) and **Remove all rules** (confirmed, undoable)
- [x] Lines on the ground beside the line (2026-10-20, built, in active development (not approved yet)): View › Lines on the ground beside the line — a line each side of each alignment, a distance (m, default 10) from the outermost conductor or from the axis; since 2026-10-21 (built, in active development (not approved yet)) the plan envelope over a set of weather cases ticked in the menu (All, None, the case shown — the default —, each case), both wind sides of a windy case, the jumpers counting as conductors so the lines go on round the structures, kept per set of cases; the outer envelope of the band within the distance, round outer corners, no self-intersection; draped on the active terrain surface, else the LiDAR ground, else the alignment's heights (since 2026-10-21, built, in active development (not approved yet): without a TIN the LiDAR ground classes of the whole corridor, not the points shown, built again when the active surface is deleted; the gaps without ground counted; the menu says the ground used and, with no ground under the lines and a point cloud, offers Build a terrain surface from the LiDAR…; since 2026-10-21, built, in active development (not approved yet): a LiDAR corridor of the lines' own, the model's 60 m by default, up to 200 m — a wider LiDAR ground built in the background for the lines only and kept per width, the checks' ground unchanged; the menu says when the lines go beyond the corridor and to what width to widen it); 3D, plan and optionally the profile (right near, left far); routes, colour, width, dashes chosen; this user's view setting, remembered per project on this computer; since 2026-10-22 (built, in active development (not approved yet)) round every span of the line — every section of every route and branch and the spans to structures away from the alignments (gantries, portals), each in its own direction — joined at the structures with no gap at a tap and closed round the ends (a round end beyond the wires' ends), the route ticks listing every route and branch, one envelope over the routes ticked or each route its own lines *(other project lines still open)*
- [x] Orthophotos: TIFF variants (2026-10-22, built, in active development (not approved yet)): Terrain › Backgrounds › Import orthophotos… reads JPEG-compressed YCbCr GeoTIFFs (GDAL's `COMPRESS=JPEG PHOTOMETRIC=YCBCR`, tiled or in strips) with the `tiff` crate, no new dependency; any TIFF variant neither reader takes is refused with a message naming it and the workaround
- [x] Project lines: frozen states of the line (as built, as planned) saved in the project, shown next to the working line in 3D and plan, made the working line (one undoable command); since 2026-10-20 drawn on the plan and profile sheets in their roles (built, in active development, not approved yet) *(on the app's Profile page still open)*
- [x] Add jumper tool (missing jumpers at a structure, or between two strings); ⌘S / Ctrl+S saves
- [x] Jumpers held by their clamps: bending stiffness (estimated from the wire type or set) and the angle each end leaves its clamp at; solved as an inextensible elastic rod; project lines drawn like the working line (bundles, yokes, strings, jumpers)
- [x] Lyre pylons' risers (decided 2026-10-25; built, in active development (not approved yet)): a jumper given **by its tension** (at its higher end, in still air at its temperature), dead-ended between two wire points, any direction (vertical too): cut from the tension and kept, solved as a taut wire of bars in every weather case (bowing in the wind, its tension following the weather; slack refused); the jumpers at its top and bottom tap onto its points; its pull in the structure loads; clearances and drawings as a jumper; the jumper window's *tension* choice; line file version 10, OHL XML; validation `riser-001` *(post insulators along the riser — its helping strings — later)*
- [x] Jumpers held by support clamps between their ends: each clamp on one or two of a structure's strings, free to swing and turn, the jumper straight through it (a rigid piece of the rod, also with EI = 0); tension-only strings (a leg goes slack in the wind); edited in the jumper's window, shown in the tables, properties and 3D view, written to OHL XML; their strings' pull in the structure loads; a clamp may also hang on a string below another string (e.g. a V with a string below, `chained_top`)
- [x] Strain assemblies always free members (move with the weather, in the calculation); weights of geometry-only strings estimated from their data position in the stringing state
- [x] Libraries (wires, structure types, insulators, weather cases) kept in the project file; export to files to share or compare; Terrain / Structures / Sections menus; LiDAR classes shown; table defaults shown
- [x] Section calculations: Initial / Creep / Load / Max Sag × RS / FE (Sections table, section editor); Criteria › Creep-Stretch (weather cases for final after creep and after load); wire models nonlinear, linear with creep ∝ creep-case tension, linear with a temperature increase; bimetallic curves per material in the wire library editor
- [x] Projects from other programs: `project-plugin` WIT world (line + library files + notes), File › New project from another program, `ohl project import-from` with clip-in; example plugin `project-bundle`
- [x] Terrain surfaces (TIN) in the project: several, the active one is the ground, others shown in colour; import LandXML / OBJ / survey points and terrain plugins (`terrain-plugin` world, e.g. ESRI ASCII grids), build from LiDAR ground classes, export LandXML / OBJ; `ohl surface`
- [x] Plugin manager UI: plugins installed and found in folders, what they provide, why one cannot be used, on/off, install, remove; their formats in File › Import into the line / Export (run on a worker)
- [x] Python scripting console inside the application: embedded interpreter on its own thread, the `ohl` module reads the line and results and edits through session commands (undoable), Stop and a time limit, plugin scripts
- [x] Points on the wires and the objects on them (one object per point from an object library: spacers, spreads, …), jumpers from a point or a tap; spacers in the solve
- [x] View performance: a frame benchmark; what made a long line lag found and fixed

**Deliverable:** alpha release of the desktop app, including shared multi-user sessions.

### Phase 4 — Loading & structural checks
*Goal: design-code compliant loading.*

*Status: built as a base, in active development (not approved yet). Each item says what is simplified or left for later.*

- [x] `ohl-loads`: load case framework (weather × load factors × wire condition), `.ohllc` files kept in the project, edited in the app *(2026-11-03, the local-conditions and load-case design; built, in active development (not approved yet); added to this page 2026-11-07: `.ohllc` version 4 — removed conductors apart from broken ones, several broken wires solved together, the structure wind's direction, ice and snow on the structures; the Load cases library as a form; a load case set per structure (its own, else its type's, else every case); one **Use local conditions** switch per check window in place of the weather groups' override ticks; OHL-Structure takes a placed structure's set from the library; see the [decision log](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md), 2026-11-03)*
- [x] Structure capacity Method 1: allowable spans (wind/weight span, line angle) — `[capacity.spans]` in the structure types, interpolated by line angle (linearly in sin(θ/2), on the safe side for a structure responding linearly — 2026-10-19), minimum weight span (uplift)
- [x] Method 2: allowable load trees per attachment (vertical, uplift, transverse, longitudinal; linear interaction optional) against factored loads × strength factor *(interaction diagrams of the whole structure later)*
- [x] Finite-element wire system (SAPS-style, `ohl-wirefe`): exact elastic catenary elements, single strings and two strings to one wire point (tension-only), 3D wind blowout, insulator swing, broken span, point loads, unequal spans *(delivered early, in Phase 1)*
- [x] FE wire system extensions: strain insulators (free strain members), jumpers (solved between the section ends), bundles, non-linear stress-strain and creep in elements (secant iteration on the curves, permanent set from the material state; FE and RS agree within 0.02 % in tension on a fixed-end span) *(linked assemblies: the insulator assembly model above)*
- [x] A weather case per span (2026-10-20, built, in active development (not approved yet)): a section solved with its spans in cases of their own (`ohl_line::solve::SpanCases`, `solve_section_span_cases`; `ohl_wirefe::State::span_states`) — load, temperature, bodies and radius per span; one case for all bit for bit as before; finite elements only (the ruling span refuses it); validation `spancases-001…003`. Used by the danger trees' unbalanced ice; to be used for unequal-ice checks and galloping's unequal ice
- [x] Structure loads output (attachment point loads per load case): line and structure axes, unfactored and factored; Structure loads page, CSV (`ohl line --load-cases --loads-csv`) — wind on the structures by height band (`[[wind.band]]`), the strings holding jumpers' support clamps *(the pull of jumpers on their end clamps still open)*
- [x] Usage / utilisation reports: Structure loads › Usage (worst first, governing case, colours), `ohl line --usage-csv`, structures coloured by usage in the plan and 3D views with a legend; a structure whose wires did not solve is **incomplete** (never a pass), one whose FE check kept tension-only members active (the last resort) is **approximate**
- [x] String limits: optional maximum load and swing angles on strings
- [x] String checks (2026-10-24, built, in active development (not approved yet)): Checks › String checks… and `ohl strings` — every string as solved, per rule (`[[string_rule]]` in a rule file; a design-code plugin's preset with `checks = ["strings"]` gives its template): its load against its own maximum load, its swing against its own swing limits and the rule's, the suspension strings' uplift (going slack, or pushed beyond their compression limit); by weather case, kind (suspension, strain) and voltage *(a jumper's helping strings not checked yet; 2026-12-06, Decision (2026-12-06): "Unless it's very critical go ahead with recommendations": a rule's optional **strength factor** (`strength_factor`, at least 1) divides every rating — maximum load, a post's cantilever, compression and tension ratings, the compression for uplift; without one every result says NOT ON THE SAFE SIDE above the table (EN 50341-1:2001, 10.7 asks at least 2.0 on the failing load); no value changes on the example line, which gives no ratings ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/string-checks.md#load)))*. *Decision (2026-12-08) on question 8: "Well the strength given has to say if it needs to include the already divided strength or not. Only keep a good description instead of 'not on the safe side'" — built 2026-12-08 (built, in active development (not approved yet)): a string's or post's ratings say what they are (`ratings`: failing load or design value — insulator library `.ohli` 7, structure type `.ohls` 37, line file 27; *ratings are* in the library table, OHL-Structure's Strings table and the structure editor); a design value is compared as given, a failing load divided by the strength factor; where a failing load meets no factor the results give a description (what is compared, what EN 50341-1:2001 10.7 asks, what to do) instead of the bare mark; not stated: read as a failing load, said once. *Done 2026-12-09 (Decision (2026-12-09): "Unless it's very critical go ahead with recommendations"; built, in active development (not approved yet)):* OHL-Design's Strings table has a **Ratings** column (failing load or design value; dimmed where taken from the assembly's ratings), edited there for the string on the line ([decisions](docs/development/decisions.md#2026-12-09-decided-and-built-the-ninth-round-of-follow-ups-u19-u21-u17-u18-o17)).*
- [x] Measuring tools on the safe side (2026-12-06, built, in active development (not approved yet); Decision (2026-12-06): "Unless it's very critical go ahead with recommendations"): Clearance at a point's values along the span measured as the vertical and radial clearance checks measure them (every subconductor, between the solved points, the polyline's bound taken off); Wire to object's row to a structure named *to the centre lines* with its NOT ON THE SAFE SIDE note (Follow and snap on a structure too); Wire to wire's note pointing to the radial clearance checks ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/measurements.md#clearance-at-a-point))
- [x] Wire tensions (2026-10-22, built, in active development (not approved yet)): a rule-based check of every span's tension against a factor of its wire type's RTS per weather case (maximum at the most tensioned support, or horizontal), rules as `[[tension_rule]]` tables of a rule file (presets with `checks = ["tension"]`), Checks › Wire tensions… and `ohl tensions` (CSV) — no code's factor in the public code; and a warning whenever a span's tension exceeds the RTS, in every solver
- [x] Clearance presets from design-code plugins for the Vertical and Radial clearances windows
- [x] Swing arc in the Vertical and Radial clearances (2026-10-20, built, in active development (not approved yet)): none, the wind steps, the swing arc or both, with the sides (rule file `[wind] arc = true`, `ohl zones --swing-arc`), the danger-tree check's arc shared (closed-form radial and vertical distance to points, the ground against the wire swung every 2 cm, conservative; since 2026-10-21, built, in active development (not approved yet), a band from the smallest to the largest radius of the three positions, widened by 0.15 m — the measured worst excess of the 10 Pa steps, 0.089 m, plus an allowance — so it holds every intermediate position on the example lines, for the danger trees, these checks and the safety volumes together; validation `swingarc-004`, `arcclear-006`; since 2026-10-21, built, in active development (not approved yet): the band margin editable wherever the band is used — the windows, the vegetation panel, the safety volumes, `[wind] band_margin`, `--band-margin`, saved runs — validation `swingarc-005`; the jumpers a rule checks on a swing band of their own about their end clamps, validation `jumperband-001…002` — on the example line's jumper its 10 Pa steps lie up to 0.293 m outside it, more than the default margin, awaiting a decision; a rule's voltages and wires now applied to the arcs); the windows explained as the vegetation panel (grouped settings, a line each with hover text, drawings, user-guide links, the solves a choice needs, the arc suggested for fine steps), a progress bar with the time left, Stop keeping the previous results; the point and ground checks made faster with the same numbers bit for bit (one measure, bounds before exact distances, the highest ground per cell, every core)

**Deliverable:** code-checked line design with structure loading reports.

### Phase 5 — Advanced engineering modules
*Goal: feature parity with professional workflows.*

*Status: built as a base, in active development (not approved yet). Each item says what is simplified or left for later.*

- [x] LiDAR basics (`ohl-lidar`, delivered early in Phase 2): LAS/LAZ tiles, class schemes with roles (`.ohlc`, any classification), ground in a corridor, TIN from LiDAR — matched a commercial TIN's span clearances to a median of 2 mm on a real line
- [x] LiDAR: COPC, octree streaming and point budget (billions of points at 60 fps) — *base*: COPC read directly as a point source (area/corridor/depth queries by octree node; also on `--pointcloud` for `ohl line` and the app), imported like LAZ, written on export (in memory), `ohl pointcloud info` shows its octree; stored clouds keep levels of detail per block (¼, 1/16, 1/64 of the points; schema 2, `ohl pointcloud octree` for older files, ADR-0007 amendment); the 3D view streams nodes on background threads by screen-space error under a per-user point budget (default 5 M) with an LRU GPU cache. Measured (M1 Max, synthetic 25 M points): 5 M points drawn at 16.5 ms a frame, 10 M at 32 ms; a view read in 0.1–0.2 s. Not measured with 10⁹ points (synthetic data only, extrapolated in the user guide); stored-cloud nodes are 256 m squares × 4 levels, not a spatial octree, so very large *areas* hit the budget at the coarsest level; COPC export holds the points in memory; COPC colours/GPS time not kept
- [x] LiDAR: classification, vegetation & encroachment analysis, as-built wire extraction/fitting — base: ground by progressive morphological filter + height classes (`ohl lidar classify`), vegetation encroachment with growth and fall-in per span, catenary fits per span with the survey temperature from the model (synthetic tests: sag within 2 cm, temperature within 2 °C); app windows. Still to come: buildings/wires/poles told apart from vegetation, leaning trees
- [x] Safety volumes for work near the line (2026-10-20, built, in active development (not approved yet)): the union over weather cases and wind positions (blowouts, steps, swing arc, both) of the space within a distance by voltage (no distance built in; a preset rule may fill it) plus a margin of the conductors, one closed mesh per wire or circuit that holds the exact volume whole (sparse marching tetrahedra, then collapses kept only outward, checked as a whole); Checks › Safety volumes (3D translucent, plan outline, Performed checks, out of date), `ohl safety-volume`; DXF R12 + `.prj`, IFC4 with `IfcMapConversion`, KML/KMZ (WGS84, heights kept); validation `safetyvolume-001…005`. Since 2026-10-21 (built, in active development (not approved yet)): the swing arc a band from the smallest to the largest radius (widened by its measured margin), each volume an `IfcSpatialZone` in IFC, and the jumpers included at their solved positions (continuous at the structures). Not included yet: structures Also since 2026-10-21: wires chosen by system, circuit or span (searchable tick lists with All / None / Invert on the rows found, a shared widget; CLI `--span`), one volume per wire, circuit or system (CLI `--system`, `--per system`), the window's settings grouped and explained with drawings and user-guide links; the wires without a system (earthed wires) one group "(no system)" to tick and one volume per system (CLI `--system none`); the band margin editable (`--band-margin`); with the swing arc each jumper on a band of its own about its end clamps (built, in active development (not approved yet))
- [x] Danger trees (2026-10-20, built, in active development (not approved yet)): fall-in about the root ball (hinge at k·h', resting on the ground along the fall direction, sheltered by ridges; tree base only with a ground point within a given distance), grow-in with buffer against every case solved left and right, the optional swing arc per span and unbalanced ice per span near vegetation; per span the worst with case and position; isoclearance lines (GeoJSON/DXF/CSV, drawings layer `OHL_ISOCLEARANCE`, app layers in 3D and plan); parallel and bounded (`ohl lidar vegetation --root-ball --fall-allowance --buffer --swing-arc --band-margin --unbalanced-ice --isoclearance --max-base-ground-distance`; Checks › Vegetation; validation `dangertree-001…005`, `swingarc-001…004`). Since 2026-10-20 the unbalanced ice is a weather case of its own on the span (`--unbalanced-ice case|thickness=m|extra=N/m|load=N`; the wind on its iced diameter) and the defaults are the utility practice (root ball 0.05, allowance 2 m, base ground point within 5 m, search distance 50 m; the command line's results with the defaults change). Since 2026-10-21 a cross-section view of the line (built, in active development (not approved yet)); the check's grow-in and fall-in points in it still to come. *2026-11-05 (decided), built, in active development (not approved yet): a falling trunk stops at the ground (said in the theory as not conservative against a rule that ignores the ground); a switch lets it turn on through the ground — the vegetation window's "the trunk turns on through the ground", `[vegetation] fall_through_ground`, `--fall-through-ground` — off by default*
- [x] Thermal rating: IEEE 738, CIGRE TB 601 / TB 207, max operating temperature from clearance — `ohl-thermal`: ampacity, temperature, transient, solar position; `.ohlta` ambient cases; per-section clearance-limited temperature (ground and point rules); `ohl thermal`, Checks › Thermal rating *(base: uniform conductor temperature, no radial gradient; no published TB 601 example in the validation yet)*
- [x] Lightning shielding (2026-10-31, built, in active development (not approved yet); added to this page 2026-11-07): `[[lightning_rule]]` in the rule file (shielding angle, or rolling sphere with a typed striking distance or a formula of the current), cross-sections square to each span, the margin; `ohl lightning`, Checks › Electrical › Lightning shielding with the 3D layer of the exposed parts; validation against the classical construction ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/lightning-shielding.md))
- [x] Thermal rating at a current (decided 2026-11-04 — *built 2026-11-04, in active development, not approved yet*): a system's operating current in the line file (version 13); Checks › Thermal rating in four pages with Setup and Results — Ampacity, Temperature at a current (steady, per ambient case, heat terms on hover), Step change (the transient as a table and a plot), Clearance (the clearance-limited temperature, or the clearance at the current's temperature: pass or fail per section, drawn in the views); `ohl thermal clearance-check` *(the bundle shares the current equally; the steady temperature, not the transient's, in the clearance check)*
- [x] Optimum (automatic) structure spotting — cost-based optimisation: dynamic programming over candidate stations × types/extensions (ground clearance of a design catenary, allowable wind/weight spans, alignment points, forbidden zones); `ohl spot`, Tools › Spot structures (proposal as a new line file) *(clearance under the centreline only, one tension for the route)*
- [x] Galloping ellipses, blowout, phase-to-phase / circuit-to-circuit clearances — base: ellipses by user coefficients (`.ohlg`; Davison / RUS / CIGRE TB 322 forms, no coefficients shipped), swept along the span, per span pair (`ohl clearance galloping`, app window); blown-out wires against the right of way (`ohl clearance row`); `circuits = same|different` on wire rules with case pairs
- [x] Drafting: plan & profile sheets, title blocks, DXF/DWG-compatible output, PDF (`ohl drawing`, Plans & sheets › Plan and profile sheets): one format-free drawing model written as SVG, R12 DXF (sheets in mm, plan in project coordinates, profile by station × exaggerated height), vector PDF (a page per sheet) and PNG *(base: no DWG written — the R12 DXF imports into DWG-based programs; DXF has ACI colours, no line weights, SVG logos as outlines, no raster logos; PDF uses the standard Helvetica fonts)*; since 2026-10-20 the title block, page and styles from sheet templates (`.ohlsheet`, plugin presets), built, in active development (not approved yet)
- [x] Profile exports: ground/wire/clearance profiles with configurable scales and station ranges — DXF, PDF, SVG, CSV/XML, images (DESIGN_GOALS §8) — `--from`/`--to`, `--hscale 1:2000 --vscale 1:200`, `--profile-only`; profile XML documented in the user guide *(base: one weather case solid and the others dashed, as in the drawings)*
- [x] Bill of materials & cost estimation: structures by type/extension, insulator assemblies, cut lengths per wire type (bundles, jumpers), spacers/dampers by rule, priced with a `.ohlcost` file (missing prices listed); `ohl bom` (text, CSV, JSON), Checks › Bill of materials; since 2026-12-02 the **wire lengths per section** for grouping them into drums (the text, `ohl bom --wires-csv`, the window's *Options › Lengths per section* and *Full report (CSV)…*; [decision](docs/development/decisions.md#2026-12-02-bill-of-materials-the-wire-lengths-per-section)); since 2026-12-02 also the **order lengths** and the **drum proposal** ([decision](docs/development/decisions.md#2026-12-02-bill-of-materials-order-lengths-and-the-drum-proposal)); since 2026-12-02 also **jumpers in two overlapping halves** and **wires run on through strain structures** on the drums ([decision](docs/development/decisions.md#2026-12-02-bill-of-materials-jumper-halves-and-wires-through-strain-structures)), built, in active development (not approved yet)
  > **Stringing allowance and drums.** The bill gave cut (unstressed) lengths only; ordering drums needs a stringing allowance (tails at each end, the wire in the blocks while sagging, the drum's spare). **Decision (2026-12-02):** "Yes go ahead with the recommendation" — an optional allowance in the cost file (metres per section end and a percentage), shown as its own order length beside the cut length, never added into it; a drum length per wire type that proposes how the sections fill drums. **Decision (2026-12-02):** "Make the drum proposal and in the wire file accept a maximum length parameter that can be given so that we already can define the limit at the wire level". Built: the cost file's `[order]` (version 2: `tail`, `allowance_percent`, per wire type `[[order.cable]]`; the supply priced by the cut length unless `price_by_order_length = true`), the order lengths in the window, the text, `--wires-csv` and the JSON; the wire library's `max_length` (version 4, the editor lists it), replaceable per estimate by `[[order.cable]] max_length`; *Options › Drums*, the text, `ohl bom --drums-csv` and the JSON: first-fit decreasing per wire type by the order lengths (else the cut lengths), a wire longer than a drum cut into pieces with each joint listed.
  > **1. May two sections share a drum?** Built: yes (cut on site, normal practice); a drum never carries two pieces of one section (a bundle's wires are pulled together, each from its own drum). **Decision (2026-12-02):** "1 yes for a bundle of 2, 2 drums would be needed for one phase" — kept as built: each subconductor of a bundle from its own drum.
  > **2. How a long wire is cut; jumpers on drums.** A wire longer than a drum is cut into full drums and the rest; a jumper was packed like a section's wire. **Decision (2026-12-02):** "2 ok but usually the jumpers must overlay each other (for clamps that will bind both cable) so the length should take both jumpers into account" — how they overlay: "Two halves overlap". Built: long wires as before; the cost file's `jumper_overlap` (version 3, in `[order]` and per `[[order.cable]]`; no default: without it one piece, said in the output) makes each jumper wire two pieces of (cut × (1 + p / 100) + overlap) / 2, the cut length unchanged; the halves may share a drum. Equal pieces of a long wire (joints at chosen places) remain a later option when a joint's position is decided in the design.
  > **Decision (2026-12-02):** "Also if the max length can do multiple sections it's not necessary to have a cut in all jumpers. Some lines might have multiple tension pylons in a row but with just one conductor from one drum". Built: the drum proposal runs a wire on through the strain structures (sections continuing it at the same wire point or by a jumper of the same wire type and bundle), greedily in route order while the chain fits a drum (tails at its two ends only; the wire forms the jumper there, no halves), the cuts at strain structures listed with why, never in a span unless a section alone is longer than a drum; each subconductor its own chain; `cut_at_every_strain_structure = true` (cost file version 3, default false) keeps one piece per section.
  > **Decision (2026-12-02):** "all three ok" — kept as built: continuous runs are the default; all pieces of a jumper in halves may share a drum; with an overlap but no allowance only the jumpers get an order length.

**Deliverable:** beta release usable on real projects (with independent verification).

### Structures in the line
*From [Structures in their own axes, three detail levels](#structures-in-their-own-axes-three-detail-levels) (Part B): what OHL-Design does with the structures.*

- [x] Structure type workspace in the app: its own 3D view in local axes, tables (joints, members, points, strings, wire points), select / edit / drag with snaps, add members, string presets; used-by count; the line follows on save *(base: presets for one string and two strings to one wire point — two tension strings from a string and a string below two by hand; ids renamed in Fields; drag handles in the line's 3D view built since 2026-10-19 (U7): points and wire points; joints shown only. Since 2026-10-17 OHL-Design's structure screen edits only the basics — points, strings, wire points — and the body and design are edited in OHL-Structure)*
- [x] **Replace structure** tool: a new structure put in place of another, with its strings; wire points (sets) that match are rewired automatically, for the others the user says which goes where; with no match the replacement still runs after the model shows what will be removed and the user confirms
- [x] Structure picker window: table of structures (name, description, level, extensions, uses) with a filter and a preview, instead of the drop-downs
- [x] **Members of levels 2 and 3 drawn with the line** (U8): in the line's 3D view as placed by the line (position, orientation, extension, height adjustment), as lines and within the solids distance (its own level-of-detail setting, default 400 m) as solids of their library profile turned as the FE model turns them (`ohl_structures_fe::drawn`, the geometry made once per type and extension); poles at levels 2 and 3 as solids of their outline by height; a click on a member selects its structure and the member in the structure screen, a click on a pole its structure; on the plan and profile sheets (SVG, DXF, PDF, PNG) on the layer `OHL_MEMBERS` instead of the symbol (poles: the silhouette and the outlines at the ground and the top), level 1 unchanged; structures' elevations beside the line on the plan on request (`OHL_ELEVATIONS`) *(members of `[[section]]` tables stay lines; not yet: GPU instancing)*
- [x] Weather and load cases at the suspension points from level 1, exported for a structure designed in another program — the load cases and weather cases the line sends to placed structures, as the load table (CSV)

---

# Part B — OHL-Structure (the structures)

**Earlier stage — not for use yet.** OHL-Structure is at an earlier
stage than OHL-Design: built as a base, in active development (not
approved yet), with the open points and limitations below.

**Next up** (2026-11-19; the order across both applications: [Next, in
order](#next-in-order-decided-2026-11-19)): O4's design codes are out of
the core (SIA 263:2013 and ASCE 10-97 bundled plugins, 2026-11-18); the
pole codes follow when a pole export exists. O19's buckling lengths, the
joints' own checks and the weight and quantities are built (2026-11-19);
next, in the decided order: the joint checks' follow-ups and bolts in
tension with prying (O19), joint eccentricities set automatically (O45),
leg splices and a weld's sides (O44), then end releases and bolt slip and
the validation (O19). Open besides: O20's B3 to B5; O21 (equipment); the
hotbar's drawing and the check footer into the shared UI crate (Part C).

## Where it stands

### Level 4 and the joints in the calculation (2026-11-11)
Built, in active development (not approved yet):
- **Level 4, "full design with joint details"**: a level 3 tower whose
  every checked member end has its joint detail. The structural
  calculation stays in its **simple form** by default (connections not
  taken); the option *Joint details in the calculation*
  (`joint_details = true`, structure file version 11) takes them, at
  level 4 only — set below it, not applied and said. Results of existing
  files with connections change to the simple form (intended); the
  results say which form was used. The joints' own checks (plates,
  covers, welds), drawings and exports do not depend on it.
- **Usability pass on OHL-Structure**: the header counts only what
  blocks a calculation (*ready to calculate*, *optional: level 4, N
  advice*); fewer default tabs so every title shows; notices above the
  tool hotbar; the Inspector's fields beside their labels; the joint
  workflow walked step by step in a window test (undo and redo exact).

### Just finished (2026-11-07)
All built, in active development (not approved yet):
- **Joint details** (O19): plates several per joint, welded plates, a
  member's roll, weld size and length and the plate checks, a plate's
  outline corrected by hand, the values of a joint drawn and explained
  (2026-11-03 and 2026-11-04); the members' profiles in the 3D view as
  the Detail view places them, lap joints, splices with covers (two
  shear planes) and continuous members, ends seated without bolts, bolts
  on both legs, bolts in the 3D view (2026-11-05).
- **Member capacities**: SIA 263:2013 beside ASCE 10-97, torsional and
  torsional-flexural buckling in the ASCE 10-97 check, bolt tools that
  keep the design code's minimum distances; steel pole shafts by
  ASCE/SEI 48-19 or SIA 263, wood poles by SIA 265 (2026-11-03).
- **Load cases**: a structure's set from the Load cases library
  (2026-11-03, Part A Phase 4); OHL-Structure's menus aligned with
  OHL-Design's (2026-11-03); a row double-clicked zooms the 3D view on
  it (2026-11-04); `double_channel` sections (2026-11-04).
- **One UI crate** shared with OHL-Design, `crates/ohl-ui` (2026-11-07,
  Part C).

## Open points — waiting on a decision

### O4. Code checks of members and joints (e.g. SIA 263)
*Status 2026-11-11: the plugin interface for the members' check
(`member-check`, every member and load case in one call, run by
OHL-Structure, `ohl structures fe` and the line's structure check), the
joints' (`joint-check`: plates, covers, welds, bolt groups) and the
bolts' minimum distances (`bolt-distances`), with an example plugin, are
built, in active development (not approved yet). 2026-11-18
(**Decision (2026-11-17):** "yes go ahead with your recommendations"): **SIA 263:2013
moved out of the core** into the bundled plugin `sia263`
(`plugins/codes/sia263`; members, plates and welds, bolt distances),
behind a further export `member-check-full` (everything the core's check
read, the plugin's parameter file `Plugins/sia263.toml`); its numbers
bit for bit the core's (303 557 member results compared before the core's
copy went); `capacity = "sia263-2013"` an alias, no file changed; the
plugin checks take the worse of with and without foot movements; Member
details shows a plugin's capacities; the bundled plugin ships with the
applications, an error at start when it does not load. Second round, the
same day (decided 2026-11-18): **ASCE 10-97, the default, moved out of the
core** into the bundled plugin `asce10` (`plugins/codes/asce10`; members,
plates, bolt distances), its numbers bit for bit the core's (4 487 212
member results and 9 452 plate results compared before the core's copy
went); no `capacity`, or `capacity = "asce10-97"`, its method, no file
changed; a plugin's parameter file reaches its joint checks
(`joint-check-full`) and Member details too; the bundled plugins have 120 s
and 4 GiB a call (user plugins 5 s, 256 MiB). Third round, the same day
(decided): the bolt tools' force basis each code plugin's own
(`bolt-distances-full`; SIA 263's bolt capacity smaller than ASCE 10-97's,
said); default bolt minimums where no code gives any (1.5 d end and
edge, 3 d spacing, editable, said "assumed, not a code's"); Member details
following the plugin's parameter file; provisional bolts keeping a tower
at level 3 everywhere. Next: the pole codes when a pole export exists.*

A plugin interface for code checks: what the core hands over (member
forces, buckling lengths, sections, joint details), what comes back
(usage per member and joint, formulas). To be agreed before it is built.
> **Decision (2026-10-19):** Can be done in parallel with other work. First
> code: SIA 263 for steel. Members first, then joints. The theory of the
> checks goes in a theory page of the book.

> **Decision (2026-11-26):** *"Also edit the website to say the norm check
> are plugin based. Like Sia 263,262,265 and 261 should be in a SIA plugin
> for OHL design and structure in the end. Same for other codes later on.
> What's needed to make them work should be reachable to the plugins."*
> The direction: every code check a plugin, one plugin per code family
> for both applications — SIA 260, 261, 262, 263 and 265 together in one
> SIA plugin for OHL-Design and OHL-Structure, the other codes the same
> way later; what a code needs from OpenOHL handed to its plugin through
> the interface. Still in the core today: SIA 265 (wood poles), ASCE/SEI
> 48-19 (steel pole shafts) and the SIA 261 snow and wind factors on
> structures. The website says so (2026-11-26). The inventory of every
> code rule still in the core, what each needs from the core, and the
> plan of the move follow as the next step (to be agreed before the
> interface changes are built).

**The inventory and the plan of the move (2026-11-26; planned, to be
agreed before any interface change is built).** Nothing
below is changed yet; what exists is built, in active development, not
approved yet.

*1. Code rules still in the core* (searched in every crate and app for
SIA 260 to 265, ASCE, 48-19, EN, partial factors, snow, wind
coefficients, wood, steel and concrete poles, load cases, clearance
rules). For each: where, what it computes, which application, and what
the core data a plugin would need.

1. **SIA 265:2012, wood poles** — `ohl-structures-fe/src/sia265.rs`
   (`round_usage`, `kc`, `lambda_rel`, `eta_w`, the strength classes
   C16 … of Tables 6 and 43 built in), called from
   `pole.rs::check_pole_first` for a solid wood pole with a
   `strength_class` and no capacity given. Both applications (the line's
   structure check, `ohl-loads/src/analysis.rs`, in OHL-Design;
   `ohl-structure-link/src/run.rs` in OHL-Structure). Needs: the pole's
   diameter by height, height above ground (its buckling length 2H is
   the core's assumption today), strength and moisture class, and per
   case and height the axial force, the moment (P-Delta amplified),
   shear, torsion and the case's strength factor.
2. **ASCE/SEI 48-19, steel pole shafts** — `asce48.rs` (`usage`,
   `polygon_allowable`, `round_allowables`, the `Shaft` section),
   called from the same pole check for a hollow steel pole with a yield
   strength and no capacity (the default `code`). Both applications.
   Needs: per height the shaft (round or polygon sides, diameter across
   flats, wall, inside bend radius), the yield strength, the forces as
   in 1.
3. **SIA 263:2013, steel pole shafts** — `sia263.rs::shaft_usage`
   (`[[pole]] code = "sia263-2013"`; its γ_M1 fixed at 1.05 in the core,
   so the `sia263` plugin's parameter file does not reach the pole shafts
   — a difference the move removes). Both applications. Needs: as 2.
4. **SIA 261:2014, the member wind's force coefficients and inclination
   factors** — `wind_law.rs` (`code_drag`: Tableaux 71 and 72 per
   profile shape on a reference width; `inclination`: Tableau 74, the
   taper beyond 60° a project assumption), used by `wind.rs` for every
   member whose drag nobody gave (no face drag, no drag for its shape,
   no `[analysis] drag`), whatever the structure's code — an ASCE 10-97
   tower too. Both applications (OHL-Structure's FE run; the bodies' wind
   in the line's structure check, `ohl-loads/src/analysis.rs`). Needs:
   each section's shape and extents (`ohl_sections::Section`), the
   member's angle to the wind; gives a coefficient, its reference width
   and its source.
5. **SIA 261:2014, snow on structures** — `ohl-line/src/local.rs`
   (`snow_on_ground`: s_k from the reference altitude, (10)) and
   `ohl-loads/src/options.rs` (`snow_load` q_k = μ C_e C_T s_k, (9); the
   defaults μ 0.8, C_e 1.0, C_T 1.0, 5.3.4, 5.2.4, 5.2.5), with their
   help texts in `ohl-app/src/load_case_form.rs`. OHL-Design (each
   structure's local conditions and a load case's `[case.structure]`);
   OHL-Structure through the line's loads. Needs: the structure's
   reference altitude (or its given s_k); gives s_k and the three
   defaults with their source.
6. **SIA 263:2013 bolt grades** — `ohl-structures/src/bolts.rs`
   (`SIA263_GRADES`, seven strength classes of 3.4.2 Table 2), offered by
   OHL-Structure's Design › Bolt grade… (`bolt_grade_window.rs`).
   OHL-Structure. Needs nothing from the core: a list of grade name,
   f_ub, f_yb and source.
7. **ASCE 10-97 end conditions** — `member_ends.rs` (an end worked out
   as restrained from two bolts onto a stiffer member, C3.7.4 (b); not
   from bolts onto a gusset plate only, 3.7.4.5), sent to every code
   plugin as "worked out" with its source and why (`member-check-full`),
   so a plugin may already decide otherwise. Both applications. Stays
   (see question 6).
8. **ASCE 10-97 4.3.2 bolt shear, the bolt tools' force basis for an old
   plugin** — `member_ends.rs::bolt_shear_per_bolt` (0.62 f_ub on the
   root area), used only for a plugin built without
   `bolt-distances-full` (`bolt_rules.rs::shear_without_plugin`).
   OHL-Structure. A compatibility path: goes only with a breaking
   interface version (ADR-0012).
9. **Optional checks citing a code, the value the user's** — the
   climbing load (`check.rs`, ASCE 10-97 commentary C2.2 cited; against
   first yield, `[analysis] climbing_load` given by the user) and the
   redundant members' force (`[analysis] redundant_force`, the share
   given by the user, checked by the code plugin). Both applications.
   No code value in the core; stay.
10. **Quantities, not checks** — the steel's unit weight (SIA 261 Table
    28) and the weld filler in `ohl-bom/src/structure.rs` and
    `ohl-structure-link/src/quantities.rs`, the packing allowance of SIA
    263 6.3.6.3 in the heavy count, a partly penetrated seam taken as
    fillet welds (SIA 263 6.3.3.5) in the joint layout
    (`joint_layout.rs`). OHL-Structure. Material constants and modelling
    conventions with their source said; stay (question 7).
11. **The simple check** — `check.rs` (`capacity = "simple"`: Euler
    buckling and gross yield, "not a design code"), and the member
    without a yield strength under a code. Both applications. Not a code;
    stays (question 1).

*Already not in the core* (searched, nothing code-specific found): the
load cases and their partial factors (`.ohllc` data, written by a code
plugin or by hand; the default load cases are said to be arbitrary, not
from a code); the weather physics (`ohl-weather`: "code-agnostic"); the
wires' oblique wind (the projected area by default, a physics choice
citing SIA 261 Table 74 and the LeV in support); the clearance checks
(the distance between conductors, unequal wind, the altitude increase,
the wind study: OpenOHL measures, the values and rules are a check
plugin's or a rule preset's); the field limits (a template, the user's
ordinance's values); the lattice members, plates, welds, bolt groups and
bolt distances (the bundled `asce10` and `sia263`, rounds 1 to 3);
concrete poles (only a capacity given by the user; no SIA 262 rule
anywhere).

*2. What the plugins already reach* (`crates/ohl-plugins/wit/code.wit`,
interface 0.3):

- **Design-code plugins** (extension point `design-code`, worlds
  `code-plugin` < `code-wind-plugin` < `code-rules-plugin`):
  `describe` (with the parameter template) and `generate` (weather and
  load cases from the project's parameter file, clearance presets);
  optional `structure-wind` (a section library `[wind]` table: drag per
  shape, face drag and shielding by solidity, inclination curves per
  shape — every bundled load plugin a stub giving none, so the core's
  SIA 261 values of item 4 apply) and `rule-presets`. Plugins:
  `en50341`, `iec60826`, `nesc`, `csa-c22-3`, `asce-mop74`, `go95`
  (separate from the structure codes), the private Swiss ordinance
  plugin (design code, check and presets in one).
- **Structure-code plugins** (extension point `member-check`, world
  `structure-code-plugin`, `structure-code-practice-plugin` with the
  detailing practice): `member-check`, `member-check-full`,
  `member-check-bracing`, `member-check-default-bolts`, `joint-check`,
  `joint-check-full`, `joint-check-moments`, `joint-check-groups`
  (`-tension`, `-prying`), `joint-check-bends`, `joint-check-welds`,
  `bolt-distances`, `bolt-distances-full`; the structure's parameter file
  `Plugins/<plugin>.toml`. Bundled: `asce10` and `sia263` — **`sia263`
  is a structure-code plugin only**: it generates no load cases and
  gives no structure wind; no plugin checks a pole.
- **Check plugins** (`check`): the clearance checks' rules (the private
  plugin).

*3. The gap and the plan.* The interface additions, each additive and
versioned per ADR-0012 (new interfaces and worlds, found by their export
name; plugins built before load and answer as they did; `sdk` stays
0.3):

- **A combined world** `code-family-plugin` (planned): the exports of
  `code-rules-plugin` with those of `structure-code-practice-plugin`
  and the new ones below, so one component serves OHL-Design and
  OHL-Structure; the manifest lists both extension points (the host
  already loads a plugin in each world its manifest lists). One snag
  found: `code-plugin`'s `describe` returns `code-info` and
  `member-check-plugin`'s returns `plugin-info` — one component cannot
  export both, so the new world takes `code-info` (it holds the name,
  version and description too) and does not include
  `member-check-plugin`; the host reads the description of a plugin
  listing `design-code` through the code world (to be checked for
  `ohl plugin check` and the bundled check at start).
- **A pole export** `pole-check` (planned; world `pole-check-export`):
  the plugin's pole methods (`asce48-19`, `sia263-2013`, `sia265-2012`),
  and one call per pole with: the pole (material, height above ground,
  embedment, per station its section — round or polygon sides, diameter
  across flats, wall or solid, inside bend radius —, yield strength,
  strength and moisture class, the structure's parameter file), the
  cases (name, strength factor) and per case and station the axial
  force, the amplified moment, shear and torsion (the P-Delta, the lean
  and the loads stay the core's); back per case: usage, station,
  capacity, what governs and what is not on the safe side. A pole with a
  capacity given stays the core's (the user's capacity × strength
  factor, not a code). The records leave room for a concrete section
  in a later interface.
- **Structure wind filled by SIA 261** (planned): the member force
  coefficient on a reference width (Tableaux 71, 72) is not in the
  `[wind]` table today — added to the section library format as a new
  key (version 3, additive), so the existing `structure-wind` export
  carries it with the inclination curves (Tableau 74); and the host asks
  the structure's default wind source at run time (a bundled plugin)
  where no section library gives values, so that no file changes and the
  results stay the same.
- **Snow on structures** `structure-snow` (planned): s_k from a reference
  altitude and the defaults μ, C_e, C_T with their source, from the
  parameter file; the product μ C_e C_T s_k stays the core's (it is the
  load case's data).
- **Bolt grades** `bolt-grades` (planned): the grades a code gives (name,
  f_ub, f_yb, source) for Design › Bolt grade….
- **Partial factors per SIA 260**: no new interface — the load factors
  are written by the plugin's `generate` into the load cases (as every
  load plugin does), the material factors are the plugin's parameter
  file's (as `sia263` does today).
- **SIA 262, concrete** (planned, later): needs a data model first — a
  concrete pole's section (concrete class, reinforcement bars and cover,
  prestress, a spun hollow section) in the `.ohlp` and the structure's
  `[pole]` (a format version each), then an interface
  `pole-check-concrete` beside `pole-check`. Concrete foundations would
  need their own model (OHL-Foundations, further ahead).
- **One parameter file per plugin** (planned): `Plugins/sia.toml` with a
  table per part (loads, steel, timber), the old `Plugins/sia263.toml`
  read where it is missing; the same text reaches `generate`, the member,
  joint and pole checks.

**Stages, in order** (each move compared bit for bit with the core
before the core's copy goes, as rounds 1 to 3 were; sizes S < M < L):

1. **`sia263` becomes `sia`, built for `code-family-plugin`** — the new
   world, the host reading its description, the bundled name and its
   alias (`capacity = "sia263-2013"` and `plugin:sia263/…` still read, no
   file changed), `Plugins/sia.toml` with the old name read, the
   `bolt-grades` export with SIA 263's grades out of the core. Compared:
   every member and plate result of the benchmarks and the private
   towers identical (the code itself unchanged). (M)
2. **SIA 261 structure wind and snow** — the force coefficients and
   inclination factors and the snow into `sia` (`structure-wind`, the
   section library key, `structure-snow`), the host's default wind
   source; compared: every member wind force and every snow load of the
   benchmarks (`member_wind.toml`), the example line and the private
   towers identical; then `wind_law.rs` and the snow formulas leave the
   core. (M)
3. **The poles** — the `pole-check` export; SIA 265 wood poles and SIA
   263 pole shafts into `sia`, ASCE/SEI 48-19 into `asce10` (moved
   together, so the pole check holds no code after it; `code` and the
   wood default as aliases, no file changed); compared: every pole usage
   of the tests, the validation and the private lines identical; the
   pole shafts then take γ_M1 from the parameter file (its default the
   core's 1.05: identical without one, said where one differs). (M–L)
4. **SIA 260/261 load cases for OHL-Design** — `generate` and the
   parameter template in `sia`, the `design-code` extension point added;
   no core copy to compare against: checked by hand examples from the
   standards (local documents), as the other load plugins. Its scope is
   question 4. (M)
5. **SIA 262** — when concrete members exist (the data model first). (L)
6. **The ASCE family** — `asce10` becomes `asce` (aliases as in stage 1),
   `asce-mop74`'s load cases merged into it (question 3), ASCE/SEI 48-19
   already in it from stage 3; compared: the asce-mop74 generated files
   and every check identical. (M)
7. **The other codes** — EN 50341 and the others the same way when a
   structure part of their family is written; until then each load
   plugin is already one plugin for its family. (planned)

*4. Open questions* (each with a recommendation):

1. *The simple check (Euler buckling, gross yield):* keep it in the
   core? **Recommendation:** yes — it is no code, says so, and is the
   only check that works without any plugin.
2. *No code plugin loaded:* what does the core do? **Recommendation:**
   nothing code-specific: a structure naming a code that is not loaded
   is an error at start for the bundled ones (as today) and its results
   say "not checked by a code, NOT ON THE SAFE SIDE"; a pole without a
   capacity likewise; the member wind without any code's coefficients
   takes the generic drag factor 1, said NOT ON THE SAFE SIDE as today
   for a general section (reached only when the bundled plugin is
   missing, itself an error at start).
3. *The separate load plugins:* merge them per family too?
   **Recommendation:** yes where a family has both parts (`asce-mop74`
   into `asce` in stage 6, `en50341` into an `en` plugin when an EN
   structure check exists); the single-code ones (`iec60826`, `nesc`,
   `csa-c22-3`, `go95`) stay as they are. The private Swiss ordinance
   plugin stays apart from `sia` (another family, kept private).
4. *What `sia`'s load cases cover:* for a Swiss line the ordinance's
   cases come from the private plugin. **Recommendation:** SIA 260
   combinations and partial factors with the SIA 261 actions on the
   structures (wind, snow, ice on the bodies), every value from the
   parameter file; the user picks which plugin's cases a project takes.
5. *The default wind source:* today SIA 261's coefficients apply to every
   tower without a drag, an ASCE 10-97 one too. **Recommendation:** keep
   that as the default (the bundled `sia`, no result changes) and let a
   structure name its code's wind instead when that code's plugin gives
   one; decide the default again when the ASCE family gives its own.
6. *The ASCE 10-97 end conditions in the core (item 7):* move them?
   **Recommendation:** not now — they are sent with their source and
   why, and a plugin may already decide otherwise; move them only when a
   code needs other rules.
7. *Quantities (item 10):* the steel's unit weight, the packing and weld
   conventions — move them? **Recommendation:** no; they are material
   constants and modelling conventions, not checks, each with its source
   said; a library value replaces them where given.
8. *The plugin's name and licence:* **Recommendation:** `sia` (the
   method names unchanged: `sia263-2013`, `sia265-2012`, …; `asce` for
   the ASCE family), AGPL-3.0-or-later like the bundled plugins (the
   interface stays MPL-2.0, ADR-0011).
9. *Bit for bit:* each stage compared with the core before its copy
   goes, as rounds 1 to 3? **Recommendation:** yes, including the
   private towers and lines; only a parameter file giving another γ_M1
   changes a pole shaft's result after stage 3, said.
> **Comment:**


ASCE 10-97 (the default, 2026-10-27,
[theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/asce10.md))
and SIA 263:2013 (`[analysis] capacity = "sia263-2013"`, 2026-11-03,
[theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/sia263.md))
are the bundled plugins `asce10` and `sia263` since 2026-11-18; the
joints' plates and fillet welds are checked by the structure's capacity
method's plugin (O19).

### O19. Joint details of towers: show and define them
A tool in OHL-Structure to see and define, at each joint of a tower:
- the members that arrive and from where;
- each member end's condition (onto the leg or a gusset plate, the leg
  bolted, eccentric, restrained);
- the bolts (how many, where).

Also: the structure's kind (pole or tower) editable as a toggle.

The checks would then take their conditions from the joints instead of
flags typed per member: ASCE 10-97's slenderness curves and connection
capacity per end, buckling lengths from what braces a member, optional
eccentricities, releases and bolt slip in the FE model, the joints'
own checks (with O4), the bolts' and plates' weight.

Six stages, the questions per stage and per detail level:
[Joint details of towers](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/joint-details.md).
- [x] Stage 0 — Geometry › Structure kind (2026-11-02)
- [x] Stage 1 — `[[connection]]` and `[[plate]]`, structure file version
  9; the CSV export (2026-11-02)
- [x] Stage 2 — Design › Joint details: close-up, face view (SVG, PDF),
  the connections table with where each value comes from; View › Joints
  by their details (2026-11-02)
- [x] Stage 3 — defining joints in the application: every value edited
  in the table, the bolt layout window, copies to the joints like it and
  to a group or class, presets (`Connections/*.ohlcp`), plates (2026-11-02)
- [x] Where a member lands (its steel's cut, a sideways shift) and the
  Detail view's tools (edit, add and remove bolts, member end, plate
  around the bolts) (2026-11-02)
- [x] Member details: a member's two ends edited from the member, its
  capacities live, its leg laid flat in the Detail view (2026-11-02)
- [x] A bolt library (`.ohlb`, `Bolts/` beside the structure), imported
  and exported; bolts drawn with head and nut, the members seated leg on
  leg in the drawings (2026-11-02)
- [x] Stage 4.1 and 4.2 — the ASCE 10-97 check takes each end's
  eccentricity and restraint (given, the member's, worked out at an end
  with a connection, assumed) and its bolts (a library bolt's strengths)
  for the bolt shear, bearing and net section, the weaker end governing;
  a tower without connections unchanged; `ohl structures fe --bolts`
  (2026-11-02)
- [x] Stage 4.4, eccentricities — a connection's `shift` as a rigid end
  offset in the FE model: the moment carried where a frame member meets
  the joint, left out and said where only bars do; reported per member
  and case; validation `structfe-015` (2026-11-02)
- [x] The ASCE 10-97 connection rules on the safe side (no end restraint
  from bolts onto a gusset plate only, punched holes, block shear, the
  short-leg rule, up to three gauge lines) and bolt tools that keep the
  design code's minimum distances (snapping onto gauge lines, breaking
  bolts ringed with the clause) (2026-11-03)
- [x] Plates: several per joint, bolted or welded, drawn round their
  bolts with the code's end and edge distances in the plate
  (2026-11-03); a welded plate as several plates welded together, a
  member's roll (Lay flat, Turn it flat), gauge lines from the holes
  (2026-11-04)
- [x] Weld size and length (`[[plate.weld]]`) and the plate checks per
  case — bearing, block shear, the section across the bolt group, end
  and edge distances, fillet welds by SIA 263 (welds not checked under
  ASCE 10-97, said); the joints marked by their plates' worst usage
  (2026-11-04)
- [x] A plate's outline corrected by hand in its own plane, back to
  automatic, corners dragged in the face view (2026-11-04); what the
  values of a joint mean, drawn and dimensioned above the connections
  table and in the user guide; a plate in a bolt's grip drawn as a
  solid; joints like it copying the end's stops, shift and rolled edge
  (2026-11-04)
- [x] The members' profiles in OHL-Structure's 3D view as the Detail
  view places them (seat, cut, roll, shift), View › Display options ›
  Profiles as placed (2026-11-05)
- [x] Lap joints, double covers and continuous members (decided
  2026-11-05): a connection's `face` (outside, inside, nested with its
  fit), `[[splice]]` covers giving two shear planes and checked as
  plates for their share by area, continuous members as one part
  (Design › Continuous members…, never set by itself); bearing on the
  leg bolted onto; `splices.csv`, `parts.csv`, IFC covers
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-laps-splices.md))
  (2026-11-05)
- [x] Ends seated without bolts, bolts on both legs (`leg = "both"`,
  `other_leg_points`; the net section counting both legs' holes), bolts
  in the 3D view (2026-11-05)
- *The open-items queue of 2026-11-18* (decision: "Go ahead"), in its
  order: **A, the safe side first** — 1 a weld's moments about its seam,
  2 a shift where only bars meet, 3 a gusset plate in compression, 4
  tearing towards a plate's side edge and a frame member's end shear and
  moments in the plate checks (all built 2026-11-18, below); **B**
  buckling lengths (stage 4.3, built 2026-11-19); **C** — 6 the joints'
  own checks (stage 4.5, built 2026-11-19), 7 weight and quantities
  (stage 4.6, built 2026-11-19), 8 end releases and bolt slip (stage 4.4,
  open), 10 the validation (stage 5, open).
- [x] Stage 4.3, buckling lengths from what braces a member (2026-11-19,
  built, in active development, not approved yet): the core's runs and
  bracing points, each code plugin's rules; given ratios still win, each
  result says worked out, given or assumed
  ([ASCE 10-97](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/asce10.md#buckling-lengths-from-what-braces-the-member)).
  Decided 2026-11-19: SIA 263's strict reading stays the default (a joint
  held only across the direction of buckling does not hold it); ASCE
  10-97's practice only as an option marked "not in SIA 263's text"; the
  ASCE "panel" taken as the stretch between one face's bracing points
  (accepted); at a run's end where every other member there lies in one
  line or plane, the end is held only in that plane (the safer variant);
  the 20 % crossing rule kept also for given lengths. To build: the
  option for SIA 263 and the run ends held in one plane.
- [x] Stage 4.4, end releases and bolt slip as options of the FE model,
  measured before any default (queue C8) — *built 2026-11-23, in active
  development, not approved yet*
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/structures-fe.md#end-releases-and-bolt-slip-from-the-joints-bolts-options),
  [decision](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-23-structure-analysis-end-releases-and-bolt-slip-as-options-o19-stage-44)):
  both **off by default**, stored in no file (OHL-Structure's Results ticks
  for the session, `ohl structures fe --end-releases --bolt-slip`). **End
  releases**: a frame end with one bolt pinned, one with a single row of
  bolts in one leg free out of that leg's plane (condensed out of the
  element), read from the connections, else from the members' bolts where
  the end does not run on in line; **bolt slip**: each bolted end slips by
  its hole clearance before its bolts bear (friction not counted), secant
  passes. Where a joint would be held by nothing or the solve finds a
  mechanism or buckling mode, the options are taken back there, said. Every
  run with an option solves each case without it too and says the effect.
  Measured on 72 real towers (one case, kept privately) and two invented
  ones: the releases change little (the top's displacement and a tower's
  largest usage by about 0.1 % in the median, single members up to 2.4
  times), the slip much (the top's displacement about 2.9 times, a tower's
  largest usage +15 %, most bracing relieved and the legs loaded more, the
  solve 16 times slower); runs fail with them on 3 (releases), 6 (slip)
  and 10 (both) of 72 towers. Alone neither is on the safe side for every
  member; the tower program's results match the model without them.
  Validation `structfe-017` to `structfe-020`. **Follow-up built 2026-11-24**
  (the decision on question (2) below; built, in active development, not
  approved yet;
  [decision](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-24-structure-analysis-the-joint-options-never-lower-a-usage-o19-stage-44-follow-up)):
  with either option on, each member's and joint check's usage is the
  larger of with and without it (the solve without it, already made for the
  effect, now used; said "without the joint options" where it governs; the
  effect line counts the members each solve governs); each joint's larger
  displacement; each support's reaction component by component the larger
  in magnitude (a sign flip said not on the safe side); OHL-Structure and
  `ohl structures fe`. Neither option can lower a usage now. Measured on
  the 72 private towers: with the slip 68 % of the members are governed by
  the solve without it (up to +47 points on relieved bracing), a tower's
  largest usage raised on 13 of 66 towers (at most ×1.29); with the
  releases 2 092 members raised by more than a point, the largest usage on
  14 of 69 towers (at most ×1.08). Still as before: a case failing with the
  options fails; the stiffness for the line at levels 3–4 without the slip.
  **The towers where the taking back failed** (2026-11-24, built, in active
  development, not approved yet): traced on the private towers — the
  slip's buckling modes moved the top most while their cause (bracing
  inside its clearance) lay lower down, beyond the three rings; now, with
  nothing left within the rings, the members the mode strains most are
  taken back, and each round's slip passes start where the last stopped
  (and runs with the options no longer use the solves' memo of failed first
  iterations, whose key ignores the members' slip and releases). The slip
  solves on 70 of 72 towers (66 before), both on 68 (62); the releases
  still fail on 3, the slip on 2, both on 4 (2 of them P-Delta not
  converging), at joints held out of a face only by members in it; the
  towers solved before unchanged (with both, four within 0.4 points). The
  newly solved take the slip back at 7 % to 43 % of their joints (said
  with the share), 11 s to 64 s a case, and members kept rigid beside
  slipping ones can draw much force (crossing members at 1.2 to 1.5
  against 0.03; on the safe side, shown by the larger of the two). See
  (5).
  > **Questions (asked 2026-11-23):** (1) Keep both off by default? →
  > yes: the releases change little for the time they cost and fail on a
  > few towers; the slip is a different model of the tower, not a
  > correction. (2) With the slip on, each member's usage the larger of
  > with and without it (as the foot movements), so the slip never relieves
  > a member? → yes, build it before the slip is used in design. (3) A
  > friction branch (no slip below the bolts' slip resistance) from a
  > measured source? → yes, later, with the source's numbers read from the
  > paper (to be checked; not in the repository's documents). (4) Store the
  > options per structure (a file field, version bump)? → only once (1)–(2)
  > are decided. **Built since:** (2), 2026-11-24 (above).
  > (questions, 2026-11-24) (5) Where the taking back reaches a large share
  > of a tower's joints (7 % to 43 % on the towers solved only since
  > 2026-11-24), refuse the case instead of giving a model that is in large
  > parts the one without the options (with rigid members beside slipping
  > ones drawing force)? → yes above a limit of 10 % of the joints, said
  > with the share, until the friction branch (3) exists — it is the
  > frictionless slip that leaves such towers near-mechanisms; below it,
  > keep the result (the larger of the two keeps it on the safe side).
  > **Built 2026-11-24** (built, in active development, not approved yet;
  > [decision](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-24-structure-analysis-a-case-refused-where-the-joint-options-are-taken-back-at-more-than-10--of-the-joints-o19-stage-44)):
  > `FeError::TakenBack`, said with the joints, the share, the last
  > failure and what to do; stops as soon as the share passes 10 %;
  > tested on an invented beam (1 of 3 joints refused, 1 of 12 solved).
  > (6) The remaining failures (a joint held out of a face only by members
  > in that face, pinned by the releases): leave them refused (said where,
  > as now)? → yes; they are the tower data's near-mechanisms that the
  > model without the options carries only through the joints'
  > stabilisation.
- [x] Stage 4.5, the joints' own checks: the plates', covers' and fillet
  welds' (2026-11-04, above); the safe-side items of 2026-11-18 — a weld's
  moments about its seam (SIA 263; no weld rule in ASCE 10-97, said), a
  shift where only bars meet carried into the member's check, a gusset
  plate in compression as a strut of Whitmore's width (an assumption on
  the safe side, said), tearing towards a plate's side edge and a frame
  member's end shear and moments in the plate checks; the bolt groups
  under the members' forces together, the leg's bearing and a usage per
  joint in the tables, the report and the 3D view's joints (2026-11-19,
  [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-groups.md)),
  all built, in active development, not approved yet.
  Decided 2026-11-19 and built the same day (step 3 of the order;
  built, in active development, not approved yet;
  [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-groups.md)):
  a gusset plate's own bolts onto the leg in the file format
  (`[plate.leg_bolts]`, structure file version 20) and checked; a joint
  that does not fit (a bolt's hole off its flange, a holding bolt outside
  the plate, holes overlapping, a bolt beyond a member's known end) reads
  "does not fit", coloured as failing and counted apart, never an
  infinite usage; in-line pieces not marked continuous end at the joint
  (on the safe side); the bolts in tension checked, with prying (the
  T-stub model of Struik and de Back, α = δ = 1; ASCE 10-97 4.3.3, 4.3.4;
  SIA 263 (77), (78)); the elastic method for the moments stays. Still
  assumed or not checked, said: a member's own gauge eccentricity in its
  plane as a moment on its bolts, the plies' offsets in the levers, the
  joint's own loads through its plates, the holding bolts of a welded
  plate's several plates (a plate's own prying and bending under bolts in
  tension: built since). Decided 2026-11-19 and built the same day (built, in active
  development, not approved yet): a **bolt grade set by command**
  (OHL-Structure's Design › Bolt grade…: the members picked, a group's or
  the whole tower; SIA 263:2013 Table 2's strengths, recorded in the
  structure file as set by command with their source, structure file
  version 21; no default grade — a bolt without strengths stays said not
  on the safe side; [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/bolt-grade.md));
  a bolt library's `tension_capacity` defined as the bolt's ultimate
  tensile load F_u × A_s; **a gusset plate's own prying and bending** by
  the same T-stub model, the plate a flange without a web (the additive
  plugin interface `joint-check-groups-prying`), no longer said not
  worked out. **The joint layout proposing "continuous"** for in-line
  pieces, for the user to confirm: built 2026-11-19 (O44 J9), in active
  development, not approved yet. To build: a window for a plate's own bolts onto the leg
  (typed in the file until then), and those bolts drawn in the 3D view,
  the close-up and the IFC export (counted in the bill of materials
  already).
  **Decision (2026-11-19):** "Okay go with recommendations" ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-19-decided-22-recommendations-approved)):
  a gusset plate's prying lever stays measured to the farthest bolt (B6);
  no "web" credit for members bolted across a plate unless a source is
  cited (B7); bolt grade 8.8 in the current line's bolt library (B8, done
  in the private data, with its rebuild step); the NOT ON THE SAFE SIDE flag
  for a moment about the line of a plate's holding bolts stays (B9); **a
  "does not fit" only on placements assumed** (not given by the user, not
  laid out by the layout) reads "does not fit as assumed — not detailed",
  still failing, counted apart in the run's summary, the report and the
  3D view (orange) — built the same day, in active development, not
  approved yet (D14); J9 proposes "continuous" for same-section pieces in
  line, the user confirms (a "confirm all" button), never a silent
  default (D15); the mutual-host guard with J9, not before (D16) — both
  built 2026-11-19 (O44 J9). On the
  78 real towers (kept privately), one case: as imported 23 128 of 33 544
  joints do not fit, 22 993 only as assumed; with the layout 17 821 of
  55 970, 11 057 as assumed — not detailed, 6 764 as given.
- [x] Stage 4.6, weight and quantities (2026-11-19, built, in active
  development (not approved yet)): a tower's members, gusset plates,
  splice covers, bolts and welds counted from the connection records and
  weighed, a heavy and a light count; the bill of materials in
  OHL-Structure (Design › Weight & quantities), as CSV
  (`bill_of_materials.csv`), XLSX and in the structure report; where
  every joint is defined a run's self-weight is, until the counting is
  validated, the larger of the counted mass and the members × the
  dead-load factor where the weight loads the tower and the lesser where it
  holds it (`self_weight_from`, structure file version 19: `"factor"`, or
  `"counted"` alone, not on the safe side)
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/structure-weight.md)).
  Decided 2026-11-19: the typed factor stays the floor until the counting
  is validated (built); a typed allowance per structure for galvanising
  and fittings (no default number: the note stays until one is given);
  provisional bolts block the switch to the counted mass; a record for
  fillers and packs, together with the layout's filler-plate question
  (O44); OHL-Design keeps the typed factor until the counting is
  validated; a per-case "weight favourable" mark in the load-case recipe
  (the light count for it). To build: the allowance, the provisional
  bolts' block, the fillers' record, the favourable mark.
- [x] Stage 5, exports — the bolts and gusset plates in IFC4 and IFC2x3
  (a joint assembly per joint), the members seated as the Joint view
  draws them (2026-11-02)
- [x] Stage 5, validation — connection capacities against hand
  calculations and a tower program's results (on the real towers, kept
  locally); the theory page (queue C10) — *built 2026-11-23, in active
  development, not approved yet*: `benchmarks/structures-fe/joint-capacities.toml`
  (`joints-001` to `joints-014`, `ohl validate`): invented bolt groups and
  plate parts sent to the bundled plugins as a run sends them (calculations
  `structures.joint_groups`, `structures.joint_parts`) — bolt shear in one
  and two planes, bearing, end and edge distances, prying (the flange's
  bending and the bolt's tension governing), block shear between two planes
  and towards a plate's side edge, the Whitmore strut, fillet welds with
  their moments about the middle and about the seam (SIA 263), SIA 263's bolt
  shear (73) and (74) — against hand calculations written out in
  `benchmarks/structures-fe/reference_joint_capacities.py`: all agree to
  10⁻⁹, no discrepancy between the theory pages, the plugins and the hand
  calculations. Against a tower program's capacities of the real line's
  towers (163 690 members, kept privately): bolt shear and bearing agree
  within 1 % on 99.3 % of the members it governs, the net section is 1.3 %
  lower (the punched hole, on the safe side); 100 members are higher than the
  program's (validation pages:
  [textbook](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/validation/textbook.md#connection-capacities-benchmarksstructures-fejoint-capacitiestoml)).
  > **Questions (asked 2026-11-23):** (1) 64 members whose design data
  > gives no bolt or hole are checked on their gross section, where the
  > tower program takes a net section 20 % lower: take a hole per leg until
  > the bolts are known? → yes, on the safe side (said). **Built
  > 2026-11-24** (approved that day; built, in active development, not
  > approved yet;
  > [decision](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-24-member-checks-a-bolt-hole-in-each-leg-of-a-member-without-bolts-in-its-data-o19-stage-5)):
  > both code plugins, a hole in each leg of an angle (2, 4 for two angles,
  > 8 for four), the member's typical bolt's or a 20 mm bolt's (the
  > program's default, not the code's), said not on the safe side with
  > what it leaves out; another section keeps the gross section, said;
  > validation `asce10-009`, `sia263-004`. On the private towers the 64
  > members are no longer above the program's; 343 members fell below it
  > (median 0.66; the program took no hole where its data give none). (2) A built-up
  > member's bearing at member level counts both its angles (2 × t), the
  > program one (36 double angles, up to 1.8 times ours against it); the
  > plate between them is checked only where the joint's plate is defined:
  > take one ply's thickness at member level until the plate is known? →
  > yes, on the safe side (a plugin change: both codes' plugins). **Built
  > 2026-11-24** (built, in active development, not approved yet;
  > [decision](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-24-member-checks-a-built-up-members-bearing-on-one-ply-until-the-plate-between-is-defined-o19-stage-5)):
  > all plies only where the end bolts onto a plate of known thickness,
  > else one ply's, said not on the safe side (a thinner plate bears
  > less); validation `asce10-010`, `sia263-005`. The 36 double angles are
  > no longer above the program's, but the program counts both plies on
  > about 15 200 other built-up members, now rated lower (median 0.63 of
  > its; usages in its case up to +35 points, none over 100 %).
  > (questions, 2026-11-24) (3) The program counts both plies on most
  > built-up members (it knows their plate between); keep one ply until
  > the joint's plate is defined? → Recommended: keep (approved, on the
  > safe side); next, an imported tower's plate between written as a
  > joint plate where the source gives its thickness (the private
  > importer), so that both plies count there. (4) The 20 mm default hole
  > is harsh on small angles (an L40 leg loses about half its area with
  > two holes) → Recommended: the default bolt the largest the leg's
  > usual gauge takes, or the structure's most used bolt, sent with the
  > members (an interface change, to ask).
  > **Decision (2026-11-25):** "Ok for plugin fixes": (3) keep one ply, approved; (4) the
  > default bolt sent with the members, approved, to build.
  > **Built 2026-11-26** (built, in active development, not approved yet;
  > [decision](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-26-the-plugin-fixes-the-default-bolt-sent-with-the-members-a-rolled-angles-own-leg-a-rolled-edge)):
  > a new optional export `member-check-default-bolts` (additive; a plugin
  > without it keeps its own 20 mm bolt); OpenOHL sends each member
  > without bolts in its data the largest bolt of the structure's library
  > its leg's usual gauge (mid-leg) takes by the plugin's own edge
  > distance, else (no library) the structure's most used bolt, else none
  > (the 20 mm bolt, the reason said); both bundled plugins take it after
  > the member's other end's bolt, said with the member, still not on the
  > safe side; validation `asce10-011`, `asce10-012`, `sia263-006`.
  > Measured (both plugins built fresh, checked to load; before: the
  > plugin of before this change, which the core calls by
  > `member-check-bracing` as before): the public examples unchanged (one
  > has angles without bolts, no library and no bolts given: the 20 mm
  > bolt kept, the reason said). On the private towers (77, kept
  > privately) the same 343 members: with their bolt library the largest
  > bolt the usual gauge takes is large on large angles (22 to 30 mm; a
  > redundant's smaller edge distance lets a 22 mm bolt on a 45 mm leg),
  > their tension capacities 5 to 24 % lower (median 13 %), 139 usages
  > in the program's case up (by at most 6 points), no new failure, none
  > above the program's; without a library the most used bolt (16 to 24
  > mm): 204 capacities up, 139 down, none above the program's, no new
  > failure.
  > (questions, 2026-11-26) (5) The order: with a library of bolts up to 30 mm the
  > largest the usual gauge takes is harsher than the 20 mm bolt on large
  > angles (the aim was the small ones) → Recommended: the structure's
  > most used bolt where the leg's usual gauge takes it, else the largest
  > the leg takes (a bolt the structure uses and the leg fits; measured
  > above as "without a library" where it fits).
  > (6) The usual gauge is OpenOHL's own (mid-leg:
  > no gauge table in the data; a larger bolt at another gauge is possible)
  > → Recommended: keep mid-leg; a usual-gauge table per leg width as
  > optional data of the bolt or section library later, used where given.
  > (7) The structure's most used bolt is taken only where the library's
  > fit cannot be worked out, without checking it fits the leg → Recommended:
  > keep (a larger hole is on the safe side; a structure without a library
  > has no other bolt to offer).
- [x] **Safety gaps of the 2026-11-24 audit** (2026-11-25; built, in
  active development, not approved yet; [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md)):
  places where a check left something out and no input made it safe,
  each turned into a check on the safe side. (1) The pole check takes a
  post insulator's moment (bending and torsion, P-Delta). (2) More than
  six forces a level plate may pass: each bolt's largest over every share
  exact (the zonotope's corners), the rest bounded. (3) ASCE 10-97: bolts
  beyond the leg's centre line bend the angle (C3.7.4's due
  consideration: P·Δe about the principal axes, amplified, added to the
  curve's compression); the angle's lateral-torsional buckling under it
  said NOT ON THE SAFE SIDE (no rule for angles). (4) An end through a
  splice's outer cover: the cover's thickness an offset of unknown sign in
  the member's own check at level 4; the packing said on the cover's row.
  (6) A bent plate's bend takes a frame member's end shear and moments
  where the case's end forces are known. (5) A plate in compression lying
  on a flange: not built, a question below.
  > **Open questions (asked 2026-11-25):** (1) The cover under a brace bolted through it
  > is a packing; the bolt's bending across it is not checked — ASCE
  > 10-97 and SIA 263 give no rule (searched). → Recommended: take the
  > Eurocode for joints' packing reduction of a bolt's shear resistance
  > (SN EN 1993-1-8) as an assumption on the safe side, once its text is
  > in local-data/documents (its values are not in the documents we
  > have, so not built); until then, said NOT ON THE SAFE SIDE on the
  > cover's row, as now. **Decision (2026-12-08):** "keep as is, I'll
  > give the documents later" — kept as now until its text is given.
  > (2) A gusset plate in compression is checked as
  > a strut (Thornton's method, an assumption): from the member's bolts to
  > the nearest leg's bolt within the spread, else to the plate's edge,
  > K = 2. A plate lying on a flange (a short plate, a level plate on its
  > holders) is taken as held there — by contact on one side where it has
  > no bolts of its own onto that flange (said NOT ON THE SAFE SIDE in the
  > theory: the plate can lift off, so its free length, and its buckling,
  > can be worse). The fix changes how many plates read "not checked", so
  > it awaits a decision: → Recommended: where a plate in compression has no
  > bolts of its own onto the flange it lies on and no leg bolted onto it,
  > its strut check reads NOT CHECKED, NOT ON THE SAFE SIDE ("how plate …
  > is held", as its holding bolts' row already does), never a usage;
  > a plate with its own bolts onto the flange (a level plate's
  > `[plate.leg_bolts]` and `[plate.also_bolts]`, L5o's bolts) keeps K = 2
  > to its edge, the holding bolts its fixed end; measured on the private
  > towers before it is made the default.
> **Decision (2026-11-02):** "a roadmap for a tool to show and allow to
> define the joints in the OHL structure in details for a pylon that
> isn't a pole … where the bars are coming from, what's their condition
> on the joint and where are the bolts, how many. And then how this is
> expected to impact the conditions on the calculations later on."
> (2026-11-02) "Go ahead with 0-2, yes and yes" (both questions of the
> detail levels: yes). "Go ahead with the next stage" (3). "A bolt
> library could be nice to have too so that it can be easily added and
> imported/exported." (2026-11-02) "Go with … C" (stage 5, exports).

### O20. Built-up members: two angles back to back, in a star, four in a cross
Members made of several profiles: shown as their parts and calculated
with the rules for built-up members. Today they are `general`
cross-sections of typed values, drawn as boxes. Five stages and the
questions: [Built-up members](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/built-up-members.md).
- [x] B1 — built-up cross-sections in the library, calculated from their
  angles: `double_angle`, `star_angle`, `cross_angle`, the gap required;
  each angle's own properties kept; validation cases `sections-001…003`
  (2026-11-02, built, in active development, not approved yet)
- [x] B2 — importing them: the local importer of a tower program's
  export maps them, the root radius from the area, the gap fitted to
  the export's second moments (within 5 %, else kept `general`, said);
  its bolts as the project's bolt library (library kind `bolts`)
  (2026-11-02, built, in active development, not approved yet)
- [x] `double_channel`: two channels back to back, its properties from
  the outline (2026-11-04, built, in active development, not approved
  yet)
- [ ] B3 — shown: each angle drawn, the joints see the plies
  *(status 2026-11-07: since 2026-11-05 OHL-Structure's 3D view and the
  joint close-up draw a built-up member by its built-up outline (O19,
  the profiles as placed); since 2026-11-10 each part drawn and the
  member view for every section, since 2026-11-11 braces seated and cut
  against built-up legs of angles; the joint details taking a built-up
  member's plies and filler plates: not built)*
- [ ] B4 — the rules for built-up members
- [ ] B5 — joints of built-up members *(awaiting a decision, from the work
  plan of 2026-11-10: plates on built-up legs (it moves the plate checks),
  built-up members as the arriving end, ends onto channels and I
  sections)*
> **Decision (2026-11-02):** "plan the double star and 4 corners to be
> shown or at least calculable". "Go with A" (B1 first).

### O7. Structure–line interaction, levels 3 and 4
Level 3: a stiffness matrix at each structure's suspension points from
level 3 structures. Level 4: structures and line iterated until both
converge. Order and timing to decide.
> **Decision (2026-10-19):** Straight to level 4: level 3 is a simplified
> version of 4 and can easily be derived from it afterwards.
> Also needed (possibly with O7): **anchoring (guy) cables** in the
> structures.

**Where it stands (2026-11-16):** plan approved 2026-11-15 (level 3 first,
level 4 on the same loop). Built, in active development: phases 0–5 —
the structures condensed at their attachment points, the interface loop,
calculation level 3 in the structure loads (never below rigid), and the
line's setting (Line › Criteria › Calculation options, line file version
21, `--structures-as`) taken by the structure loads, the wire tensions,
the string checks and the loads sent to OHL-Structure; phase 5b (decided
2026-11-16) — a **reference state of the structures**: a weather case
solved once at level 3 and kept with the line (version 22), the
structures drawn deflected in it and every level-2 solve taking their
points as moved there while it is current (the LiDAR comparison by
default); then (decided 2026-11-16: towers built from their plans, moved by
the measured movements of their feet and the reference case's lean) a
placed structure's **foot movements** (version 23): prescribed support
displacements in the structure engine, taken by the reference state,
level 3, the level-2 solves without a reference state (the feet alone)
and the structure checks (each member's larger usage of with and
without), sent to OHL-Structure; phase 6 (2026-11-16) — **calculation level
4**: from level 3's solution each flexible structure solved in full in every pass (P-Delta,
tension-only members and guys; the structures side by side, the checks
once at the end), a structure failing there taken linear and reported
failing, the reference state solved at level 4 when the line's setting
is full structures. Next: the clearances taking the level (after the
swing-arc band work); levels 3 and 4 linearised at / started from a
current reference state (not built).

The plan of 2026-11-15 ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/structure-flexibility.md);
**Decision (2026-11-15):** "keep the larger of rigid and flexible, otherwise your
recommendations"; the structures solved side by side with a progress bar,
the code checks once on the converged state), its phases:
- [x] 0 the theory page; 1 the structures condensed at their attachment
  points; 2 the wires' stiffness and moved attachments; 3 the interface
  loop and level 3; 4 level 3 in the structure loads (the larger of rigid
  and flexible kept per structure, point and case); 5 the line's setting
  and the checks taking it; 5b the reference state and the foot
  movements; 6 level 4 (2026-11-15 to 11-16), twice as fast on a real
  line with the same digits (2026-11-17); 8 measured on a real line
  (kept privately, 2026-11-16 to 11-18).
- [ ] 7 completing: the internal clearances with the deflected body; the
  clearances taking the level (rigid today, said — since 2026-11-24 by the
  line's level, the decision of that day: "at level 3 yes, keep it;
  at level 4 no", the note dropped at level 4 only where that level really
  takes the flexibility; no clearance check takes the level yet, so at
  levels 3 and 4 the note now names the level and that the check still
  solves rigid (the clearance checks taking the level kept under this
  item, decision 2026-11-25: "Ok for plugin fixes") — built, in active development, not approved yet;
  [decision](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-24-clearance-reports-the-rigid-structures-note-by-the-lines-calculation-level));
  OHL-Design updated
  near moved structures only; a level per structure group and per check;
  springs per attachment point at level 2 (only if wanted); a fixed
  post's tilt; levels 3 and 4 linearised at or started from a current
  reference state.
- [ ] **Reference state: each section's own case** — **Decision
  (2026-11-29):** "also for the saved case displayed with the towers, i
  would like to be able to choose the line's own as the first choice so
  that if we implemented a thermal caluclation with weather data
  corresponding to the survey data, we can show it". Built, in active
  development (not approved yet): the first choice of the reference
  state's list, each section's wires in its display case in one coupled
  solve, line file version 24, out of date when a section's display case
  or a case's weather changes, the As-built wires window comparing each
  span in its own section's case
  ([decision](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-29-the-reference-state-of-the-structures-each-sections-own-case-first-in-the-list)).
  **Decision (2026-12-06):** "Ok with recommendations, go ahead but i
  would rather not have the 117 cases just for 1 scan" — one special
  case, "Each section's own case (Sections table)", solved once for the
  whole line with each section in its own conditions (its first display
  case, else still air without ice, its conductor temperature replaced
  by the section's display temperature when it has one); the
  per-section view draws every section from that one solve; the
  sections' display cases (by name) and display temperature saved with
  the line; no weather case per section's temperature.
  **Decision (2026-12-06):** "i would like to have the solve and keep
  based on this. we might also need to be able to set conditions on the
  pylons for this but this part comes later (wind, sun, temperature,
  etc... ) to make sure the structures themself match the
  displacements" — Solve and keep's reference "Each section's own case"
  is this case's solve (the same conditions, the same solver).
  Built, in active development (not approved yet), 2026-12-06: the two
  section fields (`display_cases`, `display_temperature_c`, line file
  version 26, edited in the Sections table as logged, undoable
  commands; an older project's kept state gives them back once), a
  section's own conditions (one function for the case and the state),
  the case "Each section's own case (Sections table)" in View › Display
  weather cases (one solve in the background, kept while its inputs
  hold, the per-section view drawn from it), Solve and keep keeping that
  solve when current, the command line's `--solve-reference "each
  section's own case"` with `--keep-reference USER`
  ([user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/calculation-level.md#the-case-each-sections-own-case-sections-table),
  [performance](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#each-sections-own-case-one-solve)).
  Open questions:
  - A structure between sections in different cases takes its own wind
    and ice of the one case deflecting it most, or per direction the
    largest of the cases' deflections (an envelope, not possible at level
    4)? **Recommended:** the one whole case, as built.
  - Sections sharing an assembly or spacer in different cases: their
    first section's case (said), or refused? **Recommended:** as built.
  - **The thermal calculation from the survey's weather data** (not
    built): for each section, the weather data at its survey time (air
    temperature, wind speed and direction, sun) and a thermal model of
    the conductor (its current at that time) give its conductor
    temperature then; one weather case per section made from them (named
    after the section and the time), written to the weather case file
    and set as the section's display case — the reference state of each
    section's own case then shows the line as surveyed, and the As-built
    wires window compares each span with its section in that case.
    **Recommended:** an action of the Sections table ("weather cases from
    the survey's times": the survey times per section from the LiDAR
    points' time stamps or typed, the weather from a file), building only
    the cases and display cases — the reference state and the comparison
    then work as built.
    **Decision (2026-12-08):** "This comes later for now it's manually
    built. Maybe displaying the time of scan would help you can go
    ahead" — the action later; the weather cases made by hand for now;
    the time of scan shown per section — built 2026-12-08 (built, in
    active development (not approved yet)): Checks › As-built wires ›
    4 Time of scan reads each section's first and last LiDAR time stamp
    of the wire classes over its spans from the files the cloud was
    imported from (the store keeps no times; GPS time to this computer's
    local date and time, its offset said; week time as a day and time),
    or *no time stamps*, also in the Sections table's *scanned*.
- [ ] **Scanned towers bending more than computed** (asked 2026-12-05:
  on a real line the scanned structures lean more than the reference
  case at a similar condition, by a visible margin; "are the P-Delta
  calculations accurate? What could explain the difference and what
  could we put in place to correct it?"). **Waiting for** a model of the
  line with each section's weather case from the thermal calculation at
  its scan time (the conductor temperature then, not the air's), so that
  the comparison is made at the scan's own condition. P-Delta itself is
  not a likely cause: at a lattice tower's deflections the second-order
  effect is a few per cent of the deflection. Causes the models leave out
  (most already said as NOT ON THE SAFE SIDE with the results), roughly
  by size, each with what it leaves in the deflection along the height:
  1. the deflection already present at stringing — the drawn structures
     are taken as the structures as strung, so only the change from
     stringing is computed, while a scan shows the whole lean from the
     unloaded tower (angle and dead-end towers: in the direction of the
     permanent pull);
  2. bolt slip — bearing bolts in holes larger than the bolt slip until
     they bear, at every connection, adding up over the height (kinks at
     splices and panel levels; the truss open items' "slip");
  3. foundations — rigid in the models; a few millimetres of uneven
     settlement or rotation give centimetres at the top (a straight lean
     from the base);
  4. erection out of plumb within the erection specification's limit
     (a straight lean, the same in every case);
  5. uneven temperature of the steel — the sun on one face bows the
     tower away from it (changes with the time of the scan; a uniform
     temperature only lengthens it);
  6. joint eccentricities and flexibility — angles bolted by one leg,
     gusset plates (not at level 4);
  7. the wires' loads on the scan day — conductor temperature from sun
     and current, creep since stringing (mostly dead-end towers);
  8. the measurement — the scan's accuracy, how the tower is fitted to
     the points, tower body or clamp points (a clamp's point includes the
     string's swing);
  9. at level 3 only: the linearisation is stiffer where members go
     slack (compare at level 4).
  **Recommended first step**, measurement only: on that line, the scanned
  and the computed lean per tower at level 4 in each section's scan-time
  case; the difference split by direction, profile along the height and
  tower type (suspension against angle and dead-end), and the causes
  above ranked by what it shows. **Then, by that ranking** (each its own
  decision): the structures solved from unloaded (as erected) to strung,
  the drawing said "as erected" or "as strung"; bolt slip at level 4 (a
  safe-side bound — each loaded bolted member lengthened or shortened by
  the hole clearance in the direction of its force — then slip elements
  if needed); foundation springs (vertical, horizontal, rotation) per
  foundation; an out-of-plumb allowance from the erection specification;
  a case of uneven steel temperature; a per-tower slip or stiffness
  factor fitted to the scans, beside the results, never in place of the
  design check.
- [ ] **Conditions on the structures themselves** (decided 2026-12-06,
  "this part comes later"): for the scan comparison, each structure's
  own conditions at the scan time — wind on the structure, sun, the
  steel's temperature (uneven over its faces) — so that the structures
  themselves, not only the wires, match the measured displacements. Not
  built; with the item above (scanned towers bending more than
  computed).
- [ ] Smaller, from the notes: foot movements are not carried by OHL XML;
  a twist about the vertical is not in the format; the condensation's
  note "offset taken as the joint's translation only" fires for the
  millimetre offsets of imported points rounded to centimetres (could be
  quiet below a tolerance); a tower model unstable at the reference state
  is taken rigid (said).

### O8. Exports tried in other programs
IFC4, IFC2x3 and SAF are written from the public specifications and
checked with free tools (2026-10-19: IfcOpenShell's schema and rule
validation, geometry and content checks; the SAF workbook read back with
its references; `tools/check_structure_exports.py`, one rule fixed in
IFC2x3). They have not been imported into the target programs yet: the
sample files in `examples/exports/` are for someone with those programs
(what to look at: its README).
> **Decision (2026-10-19):** Both: check the files now with free open-source
> tools (IfcOpenShell for IFC, the SAF schema), and have a test file opened
> in the real programs when someone can.

### O10. A pole with both `solid` and a library section
Today *solid* wins (the section still gives elasticity and density).
Alternative: refuse the combination.
> **Decision (2026-10-19):** Poles need their own user-defined volumes: some
> shapes fall outside the standard library.

**Proposed for O10 (to confirm):** a pole's shape is either a library
section or its **own shape**, never both (the combination is refused with a
clear message). Its own shape is given along the height in segments, each
with a cross-section (circle, polygon with n sides, rectangle, or a drawn
outline), solid or hollow (wall thickness), tapering from bottom to top;
area, inertia, section modulus, weight and wind area are computed from that
geometry, and the material (steel, concrete, wood) is chosen per pole.
> Confirmed (2026-10-19).

### O12. Bowed tension-only members: usage and buckling length
Since U1 a tension-only member carries compression up to its own buckling
load. Its usage is checked against its compression capacity *without* the
buckling reduction (the solve already caps its force at N_cr; otherwise
every bowed member would show 100 % or more). Its buckling length is its
own length between joints (k = 1) unless `lk` or `k` is given, so a
diagonal drawn in halves buckles at half length.
> **Decision (2026-10-19):** Usage: OK for now, to be discussed again later.
> Buckling length: depends on the joint type; OK for now.

### O21. Equipment on a structure: permanent loads
A structure type has no place for a piece of equipment fixed to it (a
switch, an antenna, a platform, a cable end): its weight, its wind area
with a drag factor and its ice area, at a joint, acting in **every** load
case. A type's own `[[load]]` only acts in the model's own case, not in
the cases built from the line's forces. Wanted: a permanent load of a
structure type (weight; wind area and drag, taking each case's wind on
the structure; ice area, taking each case's ice), shown and edited in
OHL-Structure, counted in the loads table and the reports. Until then a
structure carrying equipment is checked without it — on the unsafe side,
to be said by whoever models it.
> **Decision (2026-11-10):** Agreed in principle; kept on the roadmap for
> now, not built yet.

### O44. Automatic joint layout
From the plan of 2026-11-18 (asked: "a plan for an automatic setting on
the joints … so that you can click on a button and it makes the
necessary eccentricities and creates the plates on the joint so that it's
physically doable … the optimal bolts and bolts placement we'll do this
later with the codes"; approved the same day with every recommendation).
Built, in active development, not approved yet
([user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/joint-layout.md),
[theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md),
[joint details](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/joint-details.md)).

**Status (2026-11-30): the automatic layout does not lay out every joint
yet.** On the eight private towers it is measured on, it lays out about
half of the joints it can lay out whole — 3 420 of 6 365 (53.7 %,
2026-11-29; 3 392 with one load case a tower and the plates' thickness
chosen by the checks, 2026-11-30; L34 below). The rest is listed with its
reason in *Review the joints left* for a person to detail or check. Its
results are proposals to check: built, in active development, not
approved yet.

- [x] Stages 1 to 6 (2026-11-18): the 3D clash check at joints; the plane
  layout engine (concentric first with the ends pulled back, a sideways
  shift up to a limit only where that fails, else *needs a hand detail*
  with the reason — never forced); the plates; the app (Design › Lay out
  joints…, a preview, one undo step, the *automatic* marks, copies to
  similar and symmetric joints, a laid-out joint laid out again by a later
  edit in the same undo step); the effect and the docs; measured on 78
  real tower files (kept privately). Bolts provisional until the codes
  choose them; a tower with provisional bolts stays level 3.
- [x] Orient angles from the tower's shape, a member turned only where it
  helps, a faster follow (2026-11-18); tuned on real towers to the
  order of steps decided 2026-11-18 and 11-19: everything pulled back;
  the biggest profiles first — one part when the same and aligned (1a),
  nested (1b), else a plate; the next size directly on a flange of the
  bigger (2a), on a plate where needed (2b); an end arriving out of plane
  on a welded plate (4).
- [x] Step 4, the welded plate (in the member's own plane, welded to a
  flat plate on the flange) where its extra offset is at most one plate
  thickness; step 1c, splice covers between in-line angles of other
  sections where nothing else bolts onto them; leg splices said first
  among a joint's reasons (2026-11-19).
Decided 2026-11-19:
- leg splices: a change of section is a splice; the same section is one
  part unless marked; a command proposes the splice places and the user
  confirms;
- the welded plate's extra offset goes into the analysis through the
  automatic eccentricities (O45, the out-of-plane offsets), not
  separately;
- a weld gets a `sides` (fillet count) field and its check (today a weld
  bent about its seam is said NOT ON THE SAFE SIDE);
- bracing bolted through the outer splice cover: yes, after the splice
  places;
- ends whose bolted leg faces away: first the other leg of an equal-leg
  angle bolted where it lies in the face, a bent plate later, else a hand
  detail.
Next — getting the automatic layout to work on real towers (asked
2026-11-19: "plan ideas to get the automatic layout working", approved
"with recommendations", in this order). On the 78 real towers about 27 %
of the joints are laid out whole; most of the rest fail on a chain: the
members are placed one after the other, and one that does not fit blocks
the joint. Each step is measured on the same towers (share laid out per
step, reasons left), and the work stops where it stops paying:
- [x] J1. **A search per joint** instead of one member after the other:
  per end its choices (flange, outer or inner side, leg bolted, direct or
  on a plate, a few shift steps), searched with backtracking for no clash
  and the least eccentricity; deterministic, no new clash, values given
  by hand kept. Built 2026-11-19, in active development, not approved
  yet: the planes on the biggest members first, each plane's ends in
  every order that can matter (the decided order first, at most 400
  placings per joint), clear of the joint's fixed steel and of what the
  planes before laid out; after writing, an end in a clash pulled back
  past it (up to three times) before it is left. The flange, the side and
  the leg bolted follow the member's roll (a choice for the whole member:
  J3); direct or on a plate stays per plane (mixed was tried 2026-11-18
  and lost joints). On the 78 real towers: joints laid out whole 27.6 % →
  44.1 %, member ends laid out 48.9 % → 62.8 %, a whole tower 6–9 s →
  10–15 s. The order search itself changed nothing there (stops paying;
  kept for the joints where it does): the gains are the fixed steel seen
  in the plan and the pull-back past a clash.
- [x] J2. **The ends that fit are kept** in a joint that is not whole: the
  space of a member left for a hand detail reserved so nothing laid out
  runs into it; the joint then needs only that member by hand. Built
  2026-11-19, in active development, not approved yet: a member left for
  its own sake keeps its place as it is (about 1 % of the ends laid out on
  two real towers); one left for want of room beside the others, or for a
  clash, is said with what it runs into (keeping every member's place
  cost a quarter to a third of the ends); the window names the members
  left, those whose place is kept, and the ends laid out of all.
- [x] J2b. **The bent plate** (the example joint, approved
  2026-11-19, before J3): an end on a flange's inner face leaving over
  the heel (through the angle's other leg) onto a plate folded along the
  member's line round the heel — one flat where the end lies, one on the
  other leg's outer face bolted to it (two provisional bolts,
  `[plate.leg_bolts]`), the ends of one plane sharing the flat; after the
  half turn onto the outer face, before a hand detail; never forced, no
  new clash, values given by hand kept. Built 2026-11-19, in active
  development, not approved yet: `[plate.bend]` (structure file version
  22: the two flats, the bend line, its angle, the inside radius — two
  thicknesses to start with, the program's value), each flat checked as a
  flat plate, the bend's own bending said NOT ON THE SAFE SIDE, weighed
  from the developed area, in the 3D view, close-up, sheets and IFC; the
  end's offset for the estimated eccentricities 0 (it lies where it lay).
  On the 78 real towers (kept privately): joints laid out whole
  44.1 % → 45.8 %, member ends laid out 62.8 % → 64.3 %, joints with a
  hand detail 49.7 % → 47.9 %, the ends over the heel left 13 370 → 5 705
  (most left now: the other leg too narrow for the holding bolts), a run
  again identical, about 5 % more time; the estimated eccentricities'
  upper bounds 24.3 % → 22.0 % of the ends. An inside radius of one
  thickness changed almost nothing. **Decision (2026-11-19):** ("Okay go
  with recommendations"; [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-19-decided-22-recommendations-approved)): no bent plate for tilted ends,
  J5 takes them (C10); the inside radius stays two thicknesses, no shop
  value given (C11); **a bending check at the bend in both code plugins**
  (C12) — built the same day, in active development, not approved yet:
  the additive plugin interface `joint-check-bends`, ASCE 10-97 3.13-1 with
  the gross elastic section and von Mises' criterion for the shear (no rule
  in the standard: on the safe side), SIA 263 4.3.5.4 (6) with elastic
  stresses and Table 14's radius; a plugin without it: not checked, NOT ON
  THE SAFE SIDE as before; on 45–55 mm legs without room for the holding
  bolts the hand detail stays until J8 (C13).
- [x] J3. **Each angle's turn chosen for the whole member**: a roll that
  lets both its ends lie flat, the leg bolted allowed to change between
  its ends where that is how towers are built. **Decision (2026-11-19):** "You can
  do 90 degrees turn or more if necessary also start with aligning the
  main legs then diagonals and finally secondary braces with redundant
  members being last". Built 2026-11-19, in active development, not
  approved yet (`whole_roll`): the turn from both ends' needs together,
  any turn, the smallest; an equal-leg angle's leg bolted changing between
  its ends where a quarter turn more serves both (never an unequal
  angle's); never forced, said; class by class — legs and chords never
  turned to suit bracing, then diagonals, secondary bracing (no class:
  with them, said), redundants, each with the classes before turned; the
  same order in J1's search (the decided order used; the biggest member
  first within the bracing measured too: 0.06 % more ends, the same
  joints whole within 7); Orient angles keeps a roll the layout chose for
  both ends; O45's planner the same. On the 78 real towers (kept
  privately): joints laid out whole 45.8 % → 45.8 %, member ends 64.3 % →
  64.2 %, a run again identical 78/78, a whole tower about 5 % slower —
  **stops paying**: the members left
  off their flange need turns at their ends 5°–20° apart (seven in ten),
  their faces turned against each other about the member; no roll removes
  that (J5, a bent welded plate). A turn leaving every end within the
  whole 5° of flat was tried: fewer ends.
- [x] J4. **Lay out once, apply to the joints like it**: the joints
  grouped by kind (the tower's symmetry and repeated panels), one
  solution per kind applied, mirrored, to the others; a command *Apply
  this joint's detail to similar joints* for hand details too. Built
  2026-11-19, in active development, not approved yet (`joint_kinds`,
  `apply_detail`): the eight rigid maps keeping the vertical, matched
  geometrically (a tenth of a degree, 2 mm — the tool's tolerance) on
  members, sections, rolls, classes and what the planner reads; each copy
  checked for clashes in its own place, planned on its own where it fails;
  the command a tool window from the joint's bar (a preview of the joints
  it changes, one undo step), its copies checked in place too. On the 78
  real towers: 30 % of the joints laid out with the plan of a joint like
  them, joints laid out whole 45.8 % → 45.9 %, ends 64.3 %, a run again
  identical 78/78; **no time saved** (planning is 1–1.5 % of a run: the
  joint details and clash checks per round take the rest).
  > **Questions:** (1) J1's search in your order of the classes costs 0.06 %
  > of the ends against the biggest member first within the bracing:
  > keep? (2) Legs are never turned to suit bracing (816 leg ends on the
  > real towers now kept off what they bolt onto, said): keep, or allow it
  > where Orient angles left a leg? (3) J4 saves no time but makes the
  > joints of a kind identical: keep it on by default? (4) ~~The 5° a leg
  > may lie off and still bolt flat is the tool's: your shop's value?~~
  > **Decision (2026-11-19): 2°** ("2° for both", with J9's roll
  > tolerance; `FLAT_OFF`, built the same day; which members count as
  > horizontal keeps its 5°, `HORIZONTAL_OFF`).
- [ ] J5. **Larger shifts once the analysis takes them** (after
  [O45](#o45-joint-eccentricities-and-member-shifts-set-automatically)):
  the shift limit and the welded plate's offset limit growing with the
  member's size, the moment checked instead of the end refused.
- [ ] J6. **Built-up members**: each angle of a back-to-back or star
  member a surface to bolt onto. The safe part built with L6 below
  (2026-11-20, in active development): a plate on the angle facing the
  ends; the rest (between the angles, built-up members arriving, holding
  bolts onto them) not yet.
- [x] J7a. **Leg splices** as decided above, then the bracing bolted
  through the splice cover. **Built 2026-11-19, in active development,
  not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#leg-splices-proposed-j7),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-19-joint-layout-leg-splices-proposed-bracing-through-the-outer-cover)):
  Lay out joints' preview proposes the leg splice places — two leg
  pieces of other sections spliced (covers outer and inner on each leg
  bolted, the thicker piece's leg thick, the import's bolts, else
  provisional ones), two of one section with bolts one part (the rule
  decided; their bolts then not checked there: NOT ON THE SAFE SIDE where a
  splice of one section is really there) —, *Confirm* per joint and
  *Confirm all*, one undo step each, never written silently (step 1c's
  silent splices gone); confirmed, bracing lapped on a spliced leg's outer
  face where an outer cover lies bolts through it (seated on the cover,
  its grip the covers and the leg, the cover checked for its whole force;
  directly only, else a hand detail). On the 78 real towers (kept
  privately; J9's proposals confirmed, 2°): every leg place confirmed,
  joints laid out whole 39.1 % → 41.5 %, ends 53.1 % → 55.3 %, misfits as
  given 525 → 475; 503 splices, 10 572 pairs one part; 1 336 bracing ends
  through a cover, 1 242 left (the splice's own bolts in the way — the
  main limit now); a run again identical 78/78, no time change. The 2°
  flatness alone (main at 5° against 2°): joints whole 41.9 % → 39.1 %,
  ends 56.1 % → 53.2 %, misfits as given 605 → 525.
  > **Open questions:** (1) The same section one part by your rule: 10 572 pairs,
  > their import bolts not checked there — a splice of one section in a
  > long run would be missed (NOT ON THE SAFE SIDE). Recommended: keep,
  > and give the shop's longest piece so that a run of one section longer
  > than it is said. (2) 1 242 bracing ends at a confirmed splice are left
  > because the splice's own bolts are in their way: recommended next,
  > the bracing's bolts taken as some of the splice's (one bolt through
  > the brace, the cover and the leg), then a plate over the cover. (3)
  > The covers as thick as the thicker leg (the program's value): keep
  > until the codes size them? Recommended: yes. (4) 554 pairs where the
  > smaller leg angle nests in the bigger are not proposed (the layout
  > nests only the biggest pair of a joint): propose them nested for you
  > to confirm? Recommended: yes. (5) Inner covers stop plates on a leg's
  > inner face (about 450 clashes): keep both covers (two shear planes)?
  > Recommended: keep until the shop drawings say otherwise.
- [x] J7b. **A weld's sides** (decided above: a `sides` field and its
  check). **Built 2026-11-25, in active development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-plates.md#a-welds-sides-j7b),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-25-joint-checks-a-welds-sides-one-fillet-or-two-and-their-check-o44-j7b)):
  `[[plate.weld]] sides` (1 or 2 fillets, structure file version 28); not
  given, the worse of one fillet and two (a file of before never checked
  weaker; a weld of two fillets with its length given both together took
  up to half the moment along it before — that gap closed). SIA 263's
  check by the bundled plugin's new additive export `joint-check-welds`:
  one fillet bent about its seam by its throat bent across, elastic (an
  engineering model; 6.3.6.5's "avoid it" said), two fillets a couple
  across the thinner plate; a plugin without the export as before, with
  "the weld's sides not sent" said NOT ON THE SAFE SIDE where they matter;
  ASCE 10-97 no weld rule (said). The sides from Joint details (the welds'
  *Sides* column) and the layout's welded plate in a member's own plane
  (`sides = 2`). Validation `joints-018`–`joints-021`.
  > **Open questions:** (1) One fillet bent about its seam: checked by its throat
  > bent across (elastic) and said "avoid it (SIA 263 6.3.6.5)", its usage
  > not marked not on the safe side. Recommended: keep; the alternative is
  > to refuse such a weld (no usage, NOT ON THE SAFE SIDE) as the standard's
  > "should be avoided" might be read. (2) The two fillets' lever arm is
  > the thinner plate's thickness (the plate whose edge is welded is not
  > known from the data): keep? Recommended: yes, until a weld names its
  > standing plate. (3) Towers laid out before 2026-11-25 have no `sides`
  > on their layout welds (checked as the worse of one and two, often the
  > one fillet governing): lay them out again, or let the layout mark its
  > own old welds two-sided on reading? Recommended: lay out again (no
  > silent change of a file's data).
- [ ] J8. **Short members**: the class's smaller bolt, one bolt where the
  code's text allows it for a redundant, else a plate shared with the
  neighbouring member.
- [x] J9. **Pieces in line proposed "continuous"** (decided 2026-11-19, a
  follow-up of the joint checks, O19 stage 4.5): the layout proposes
  `continuous` where two pieces run on in line through a joint without a
  splice, for the user to confirm; until then such pieces each end at the
  joint in the checks (on the safe side). Decided 2026-11-19 (D15, D16):
  proposed for same-section pieces in line, the user confirms (with a
  "confirm all" button) — never a silent default; the mutual-host guard
  (two ends bolting onto each other) built together with J9. **Built
  2026-11-19, in active development, not approved yet**
  ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-19-joint-layout-pieces-in-line-proposed-one-part-the-mutual-host-guard)):
  the proposals in Lay out joints' preview (*Confirm*, *Confirm all*, one
  undo step; rolls up to 5° apart given one roll, their mean; legs with
  splice bolts not proposed — J7); the guard; ends on a member ending at
  the joint kept on its steel past its cut (else a plate, else by hand);
  ends laid onto a member left as it was checked as written. On the 78
  real towers (kept privately): every proposal confirmed, joints that do
  not fit 31.8 % → 28.8 % (as given 6 764 → 605), joints laid out whole
  46.1 % → 41.9 %; nothing confirmed 36.2 % whole, 839 as given; the guard
  alone 42.1 %; a run again identical 78/78; no time change. The leg
  splices (J7) are now the main limit.
  > **Questions:** (1) ~~the 5° roll tolerance for proposing pieces one part
  > (the mean roll written; seen 0.1°–1.1°): keep?~~ **Answered 2026-11-19:
  > 2°** ("2° for both", with the flatness of J3's question 4; built the
  > same day); (2) ~~Not confirmed, the layout treats the pieces as ending
  > at the joint (fewer joints whole, almost no misfit of its own):
  > keep?~~ **Answered 2026-11-19: stays as it is**; (3) ~~J7 next?~~
  > J7a built 2026-11-19 (above).
- Asked (open): shop drawings of real towers, to tune to how the steel
  is really detailed; example joints were looked for
  (2026-11-19) and three came that day: a bent gusset plate at a corner,
  folded to follow the two faces, members bolted on both sides of it;
  diagonals bolted directly on a main angle's flanges; gusset plates on a
  leg where diagonals meet it in the middle of a panel. The last two are
  steps 2a and 2b (invented versions in the tests); the bent plate is a
  new element — proposed next: of the joints left for a hand detail after
  J1 and J2, 60 % have an end it would take (an end off its flange, its
  leg bolted facing away, or on an inner face running towards the other
  leg), the only reason for 29 % — built for the ends over the heel (J2b
  above); the ends off their flange stay with step 4's welded plate.

New ideas for the automatic layout (2026-11-19, approved the
same day in this order; each measured on the same real towers, kept
only where it helps):
- [x] L1. **The quick round.** (a) Bottom up, then out (asked: "try to
  go bottom up and out. More things align on the body from the bottom up
  and then less at the mast ends (arms and top)"): the joints of the body
  first, from the bottom up, then the arms and the top, working outwards
  from the body — the body and the arms worked out from the geometry (the
  legs' lines give the body's outline at each height), the order
  deterministic. (b) Slightly more plates (asked: "maybe increase
  slightly the possibility of having plates"): the plate option also
  tried where it lays out more ends or clears a clash, with a small
  penalty so that bolting directly wins a tie. (c) Redundants and the
  body's diagonals bolted directly (asked: "Redundant members are usually
  bolted into another and diagonals of the shaft too but it can depend"):
  bolted directly onto another member first, plates the fallback — not a
  hard rule. (d) What an end bolts onto (`onto`) chosen in the search:
  the other members it could bolt onto tried too, today's rule first and
  the tie-break, the extra work bounded. **Built 2026-11-20, in active
  development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-quick-round-l1),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-joint-layout-the-quick-round-l1)):
  (a), (b) and (d) kept, each a switch, on by default; (c) left out (no
  gain: the members bolted directly ran into the plate of the others on
  the same flange). (a) the body, arms and top from the legs' lines; the
  joint a kind is planned at and a member no one roll lays flat (none of
  its ends flat now) taken bottom up, then out — the order matters
  nowhere else (each joint is planned on its own). (b) a plate also tried
  where it lays out more, and for an end bolted directly before it is
  given up after writing. (d) at most two other members per end left,
  kept at a joint only where it lays out more after the clash rounds than
  today's plan (the guard). Found measuring: three more of the joint
  checks' rules checked after writing (holes of the ends in one member
  overlapping; a plate's own bolts outside its outline or beyond the
  steel of the member it lies on) — the misfits as given 475 → 41. On
  the 78 real towers (kept privately; J9's and J7a's proposals
  confirmed): joints laid out whole 41.5 % → 42.7 % (body 44.0 % →
  45.2 %, arms and top 38.3 % → 39.5 %; (a) +0.3, (b) +0.3, (d) +0.8
  points alone), ends 55.3 % → 56.5 %, plates +4.5 %, a run again
  identical 78/78, the time per tower 12.3 → 20.7 s (median; largest
  18.8 → 33.2 s).
  > **Open questions:** (1) The three together take about 1.7 times the time of a
  > run for 1.2 points more joints whole: keep all on by default?
  > Recommended: yes (a follow lays out only the joints an edit touches).
  > (2) (c) is left out; redundants bolted onto another member come from
  > (d) where that lays out more: agree? Recommended: yes, and look at it
  > again with L2 (a direct end kept clear of the plate while planning).
  > (3) The guard keeps L1's plan at a joint only where it lays out at
  > least as many ends as today's *plan* (today's result after the clash
  > rounds is not known without a second run, about twice the time):
  > keep? Recommended: yes. (4) ~~A bent plate's own bolts are placed
  > without the cut of the member they bolt onto, and on some members
  > drawn just outside the flat's outline: the layout now leaves such ends
  > (said). Fix in the bent plate next? Recommended: yes, before L2
  > (small).~~ **Built 2026-11-20 as recommended** (the J2b fix, with L2
  > below).
  > (5) The body's tolerances — legs within 30° of the vertical, 0.10 m
  > from the outline — keep? Recommended: yes. (6) More plates put more
  > ends a plate's thickness out of the flange, not in the analysis (NOT
  > ON THE SAFE SIDE, as for every plate): leave to O45 D? Recommended:
  > yes.
- [x] J2b fix and L2. **The bent plate's own bolts; clash-aware
  planning**: the real 3D shapes while planning, not boxes; before an end
  is given up for a clash, the other face or the plate's other side
  tried. **Built 2026-11-20, in active development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#clash-aware-planning-l2),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-joint-layout-the-bent-plates-own-bolts-clash-aware-planning-l2)).
  The clash-kind reasons left on the real towers before it (36 837), by
  the two parts: a plate with a member's steel 51 %, a bolt's head, nut or
  shank with a plate 19 %, member with member 13 %, plate with plate 9 %,
  the bent plate's own bolts 4 %. The bent plate's own bolts now lie on
  the steel of the member they bolt onto (past its cut by the end
  distance, where that member will be drawn), not through a hole there.
  L2, three parts, each a switch, on by default: (a) **each plate names
  the member whose flange it lies on** (`on`, structure file version 23 —
  found looking into the clashes: the joint details took every plate to
  lie on the joint's leg, so a plate on a bracing member's flange was drawn
  elsewhere than planned and its clash with the leg hidden; now seen, on
  the safe side); (b) **the planner sees what the clash check sees** — the
  outstanding leg to its full height, the nuts and shanks behind the
  flange or plate, each plate's outline as it will be drawn against the
  fixed steel and the planes before, the laid-out bolts whole, and a member
  laid out at the same joint taken where it will be drawn for what bolts
  onto it (deterministic, no new search); (c) **tries**: an end on a plate
  bolted directly where its bolts land (in the plan where its plate hits;
  after writing once per end), the half turn for an end the plan leaves
  for a clash; an end on its own plate not built (it would reach the work
  point and the flange as the shared plate does). Found measuring, for
  every run: two more of the joint checks' rules after writing (a member's
  bolts within the outline of a plate laid out in the plan; a member not
  laid out, nor left by hand, still fitting onto one laid out). L1 (c)
  measured again on top: no gain, left out. On the 78 real towers (kept
  privately; J9's and J7a's proposals confirmed): joints laid out whole
  42.7 % → 48.6 % (body 45.2 % → 48.2 %, arms and top 39.5 % → 49.0 %),
  ends 56.5 % → 61.8 %, joints not fitting 29.7 % → 24.7 % (as given
  41 → 42), clash-kind reasons 36 837 → 22 960 (8 945 of them said in the
  plan, not written), plates +15 %, a run again identical 78/78; the time per tower about the same (median 19.3 → 17–18 s on six towers laid out back to back, the largest about a tenth more).
  The bent plate's own bolts alone: +949 joints whole, the ends left for
  them 1 456 → 872.
  > **Questions:** (1) Each plate the layout makes names the member it lies
  > on (`on`): a laid-out tower with plates is written at structure file
  > version 23 (an older program refuses it). Keep? Recommended: yes — the
  > plates were drawn on the wrong member before; a plate given by hand can
  > name it too (by hand in the file for now; in the Joint panel later).
  > (2) The two new after-writing checks take 2 384 ends back out (joints
  > that would be written not fitting): keep? Recommended: yes (nothing
  > that does not fit is written). (3) A member left for a hand detail is
  > not asked by the second: its bolts may no longer fit the member laid
  > out under it (as given 41 → 42; leaving that member too cost about four
  > times the ends on a sample). Keep? Recommended: yes (its hand detail
  > places its bolts; said). (4) About 9 000 ends are now left in the plan
  > because their plate would run into steel already there, mostly near the
  > work point (a plate's outline always reaches the work point and the
  > flange under it — the rule for plates of 2026-11-02, "keep hidden in
  > the shape of the corner"). Let the layout give such a plate an outline
  > that stops short of what it would run into (round its bolts and the
  > flange it is held by)? Recommended: measure it next, it is the biggest
  > group of L2's. (5) The bent plate's own bolts through a hole of another
  > member there (about 670 ends): slide the pair along clear of the holes?
  > Recommended: yes (small). (6) An `onto` given by hand is replaced by
  > the plate when the layout puts the end onto a plate on that member, and
  > the record then takes it as the layout's (a run again from the file
  > takes it out): keep the hand value in the record? Recommended: yes.
  > **(4)–(6) built 2026-11-20 as recommended** (L2's follow-ups, below).
  > **Decision (2026-11-20): as recommended** ((1)–(3) kept as
  > they are; [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-decided-joint-layout-l2-l3-l3b-recommendations-approved)).
- [x] L2's follow-ups. **Built 2026-11-20, in active development, not
  approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#l2s-follow-ups-2026-11-20),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-joint-layout-l2s-follow-ups-a-plate-bent-by-a-few-degrees-l3)):
  (a) a plate whose outline round the work point would run into
  something stops short of the work point — round its members' legs from
  the flange's toe over their bolts (each bolt's end and edge distances)
  and the flange under them —, cut straight short of what it would still
  run into (at most four cuts), where it still lies on the flange over half
  a square of its width; convex, its bolts inside with their distances
  (checked after writing); the plate checks take the outline as cut (the
  strut's free length still to the flange's toe: less conservative than
  round the work point, said). (b) a bent plate's holding bolts slid along
  the leg clear of the holes there (the default minimum spacing). (c) an
  `onto` given by hand kept in the record (`onto=<member>`). Each of (a)
  and (b) a switch, on by default. Measured: below with L3.
- [x] L3. **A plate bent by a few degrees** for ends whose members need
  rolls 5°–20° apart at their two ends (about 24 900 ends on the real
  towers, the second group; the example joint shows such plates).
  **Built 2026-11-20, in active development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plate-bent-by-a-few-degrees-l3)):
  an end at most 20° off its flange goes first onto a plate bent by as
  much from step 4's flat plate — away from the flange, or towards it past
  the flange's toe, whichever moves the member's axis least (within one
  plate thickness either way, step 4's limit) —, then welded as before;
  `[plate.bend]` as J2b's, **no new format field** (no version 24); the
  bend's curved part (r + t) tan(θ/2) from its line, the member's steel
  half the gap beyond it, its bolts their edge distance beyond it. The end
  that takes the bend: unchanged rules — an end flat now stays flat, else
  the end first bottom up, then out lies flat (the arms' and the top's end,
  or the higher one, takes the bend). The bend check C12 applies as it is
  (plugins unchanged). On the 78 real towers (kept privately; J9's and J7a's proposals confirmed;
  L2's result 48.6 % whole, 61.8 % of the ends): (a) alone 49.0 % / 64.0 %
  (5 533 plates stop short, the plates said to run into steel 8 290 →
  5 396), (b) alone the ends left for a hole under a holding bolt 668 →
  129, Part 1 together 49.0 % / 64.0 % (as given 42 → 28), **L3 on top
  49.7 % whole (body 49.5 %, arms and top 50.0 %), 64.7 % of the ends**,
  joints not fitting 24.7 % → 24.1 %, a run again identical 78/78; 4 085
  bent plates written and the welded plates 2 758 → 11 (a bent plate fits
  wherever the welded one did); the ends at most 20° off left 17 840 →
  15 907 (most bends are of 2°–5°; of the 5°–20° ends left, 4 100 have
  their outstanding leg towards the flange, 2 639 lie on an inner face
  running towards the other leg, 2 598 would lie more than a plate's
  thickness out). The bend check C12 as it is, under the comparison's one
  vertical case: 83 % of the L3 bends pass (median usage 0.20, 90 % below
  1.49, largest 6.97 — short bends of thin plates); J2b's 90° bends 50 %
  (median 1.00). Time per tower (six back to back, twice): median
  17.5–18.2 s → 19.3–20.1 s, the largest 24 s → 22 s.
  > **Questions:** (1) Plates stopping short of the work point (a): keep on by default?
  > The strut check of such a plate is less conservative than of the plate
  > round the work point (its free length still reaches the flange's toe).
  > Recommended: yes. (2) Bent before welded up to 20° off (the welded
  > plates almost gone): keep? Recommended: yes (galvanised towers are
  > rarely welded; no weld to check). (3) Bent towards the flange past its
  > toe (the member then nearer the flange than on a flat plate): keep?
  > Recommended: yes. (4) The bend check stays strict for now (no contact
  > relief): 83 % of the L3 bends pass under one vertical case, J2b's only
  > 50 %. Recommended: decide after a run with the design cases; then, if
  > still many fail, a least bend length in the layout rather than relief.
  > (5) Which end takes the bend: the existing rules (the end flat now, else
  > bottom up then out — the arms' and top's end takes it); the end with
  > fewer members not preferred. Recommended: keep; next, choose the flat
  > end's half turn so that the bent end's leg faces its flange (4 100
  > ends 5°–20° off are left for that alone). (6) 20° as the most a plate
  > is bent (`BEND_SMALL_MAX`) and a bolt's edge distance from a bend's
  > curved part as from a free edge: keep? Recommended: yes, until a shop
  > gives its rules.
  > **Decision (2026-11-20): as recommended** ((4): the run with the
  > design cases done with L5 below; (5)'s next step built with L3b).
- [x] L3b. **The bent end's turn, the end running back to its bend, L3's
  small things.** **Built 2026-11-20, in active development, not approved
  yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-bent-ends-turn-and-the-end-running-back-to-its-bend-l3b),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-joint-layout-the-bent-ends-turn-the-end-running-back-to-its-bend-l3b);
  no format change). (1) **The flat end's turn chosen for the bent end**:
  looked into on the real towers — the half turn was already tried (step
  2b) and mostly leaves the bent end's axis more than a plate's thickness
  out, or the flat end on the flange's other face; built: an equal-leg
  angle the half turn did not help tried with its other leg bolted (the
  quarter turn facing its bent end's leg away from the flange), kept as
  the half turns are (`bend_facing`, on); a turn picked from the geometry
  alone measured and left out (fewer ends). (2) **An end running back
  towards its bend** bent away from the flange, its steel kept clear of the
  bend only over the flange (to half the gap past its toe) — within L3's
  limits otherwise (`bend_back`, on); bent the other way was tried already
  (fails the axis limit), the flap on the joint's side of the bend line not
  built (the flat plate would leave the work point). (3) The holding bolts'
  slide unit-tested; the 131 ends left for a holding bolt over a hole
  looked into, not fixed (below); the user guide's picture of a
  few-degree bend. On the 78 real towers (kept privately; L3's result
  49.7 % whole, 64.7 % of the ends): joints laid out whole 49.71 % → 49.78 %
  (body 49.5 % → 49.6 %, arms and top 50.0 %), ends 64.66 % → 64.85 % ((1)
  alone +39 joints whole, +199 ends; (2) alone +8 and +132), joints not
  fitting as given 28 → 28, the ends 5°–20° off left 11 260 → 11 037 (their
  outstanding leg towards the flange 4 100 → 3 955, running back to their
  bend 1 600 → 1 529), L3 bends written 4 085 → 4 398 (the strict bend check
  under the one vertical case: 83 % → 84 % pass), a run again identical
  78/78; the time per tower (six back to back, twice) median 19.3–19.7 s →
  20.0–21.0 s, the largest 21.0–21.4 s → 21.9–22.8 s.
  > **Questions:** (1) Keep the other leg tried for the bent end (one more
  > planning pass)? → Recommended: yes (+39 joints whole, +199 ends; the
  > pass costs a few per cent of the time). (2) Keep an end running back to
  > its bend bent away from the flange, its steel past the bend's plane
  > beyond the flange's toe (the clash check checks it)? → Recommended:
  > yes (+8 joints whole, +132 ends; nothing of the joint lies there, and
  > what is written is checked for clashes). (3) The ends left for a holding
  > bolt over a hole (131): the
  > hole is the end of the member the plate is held to, not laid out at that
  > joint and drawn after writing where the plan did not see it (its `onto`
  > named only while planning, or its end off its flange). Write that end's
  > `onto` when a plate is held to it, or leave such ends? → Recommended:
  > leave them for now (a hand detail, said); look again with L4.
  > (4) Most of the bent ends with their outstanding leg towards the flange
  > (3 955 left) cannot be laid out within one plate thickness either way
  > round: allow a filler (a packing plate) under the bent flap? →
  > Recommended: not before the decisions on L3's questions 4–6.
  > **Decision (2026-11-20): as recommended** ((4) measured with L5
  > below).
- [x] L5. **Ends moved to bolt directly** (an idea of 2026-11-20:
  "move the 2 diagonal a bit forward maybe to have one bolt on the main leg
  without them touching each other. The second bolt needs the plate anyway
  but maybe shorter"). **Built 2026-11-20, in active development, not
  approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#ends-moved-to-bolt-directly-one-bolt-through-the-leg-looked-into-l5),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-joint-layout-ends-moved-to-bolt-directly-l5);
  no format change): on a face that goes onto a plate, each end whose bolts
  do not land pulled back further, else moved sideways by at most the
  plate's thickness, until its bolts land on the flange; where every end of
  the face then lands, no plate (`direct_moved`, on). The move is the end's
  `shift` (the analysis takes it at level 4, and at level 3 with the
  estimated eccentricities; without them NOT ON THE SAFE SIDE, as every
  shift); the limit on the safe side relative to the plate it replaces
  (whose own offset out of the flange is as large and not in the analysis).
  Kept at a joint only where it lays out more ends, or as many on fewer
  plates. The one bolt through the leg with the rest on a shorter
  plate: **looked into, not built** — the bolt through the leg must lie on
  the flange and the next one past its toe by its nut, so the two lie apart
  across the flange by about three bolt diameters (edge distance, nut, gap):
  only for members nearly square to the flange; 3.7 % of the plate ends on
  a sample (63 % of them have one bolt), and a bolt through three plies
  needs a format field. On the 78 real towers (kept privately;
  J9's and J7a's proposals confirmed): joints laid out whole 49.7 % → 50.4 %
  (body 49.3 % → 50.7 %, arms and top 50.1 %), ends 65.0 % → 65.3 %, plates
  written 65 878 → 61 800 (−6.2 %; their steel by the bill of
  materials 94.2 → 90.8 t, −3.7 %), shifts written 346 → 2 333 (the
  moves median 3 mm, at most 8), joints not fitting as given 26 → 28 (L2's
  question 3: a member left for a hand detail onto one laid out), a run
  again identical 78/78; the time per tower about a quarter more (median
  19.6 → 24.8 s on six towers back to back: the plan made twice for the
  guard, the moves searched).
  > **Questions:** (1) Moves up to the plate's thickness to bolt directly (no
  > plate), on by default, for about a quarter more time: keep? →
  > Recommended: yes (fewer plates, more joints whole, the eccentricity no
  > larger than the plate's own and in the analysis; the time to win back
  > later by planning the moves only where a face goes onto a plate).
  > (2) Up to the shift limit (30 mm) instead (L5a below: on a sample 12 %
  > fewer plates and 0.6 points more joints whole on top of L5, but moves of
  > 18 mm median, e·A/W median 2.3 — the member's usage rises much where the
  > analysis takes it) → Recommended: not by default; after O45 A5 (the
  > estimated eccentricities on by default), as a proposal shown with its
  > usage.
  > (3) One bolt through the leg, the rest on a shorter plate (a format field,
  > version 24, for 3–4 % of the plate ends) → Recommended: not now; again
  > when the codes choose the bolts (O45 B: a pitch that takes the second
  > bolt past the toe). (4) Found: a flat plate the layout lays on a leg
  > running through the joint has no bolt of its own into that leg (the
  > joint checks say its holding not checked) → Recommended: give such
  > plates two provisional holding bolts as J2b's flats have (next, small;
  > measured first). (5) The bend check under the design cases (L3's
  > question 4): the line's checking cases (ice ×1.3, wind 300 Pa
  > ×1.5 from four sides; not a design code's): L3's bends 80 % (the one vertical
  > case) → 57 % pass, J2b's 49 % → 24 % → Recommended: keep the check strict; the
  > bent plate made thick enough for its bend at the forces (with O45 B),
  > else a flat or welded plate, before any relief. (6) A packing plate under
  > the bent flap (L3b's question 4): +1.0 point of the joints whole on a sample (its
  > own target barely), the member a further plate's thickness out of the
  > flange, not in the analysis → Recommended: after
  > O45 D (the out-of-plane offsets in the analysis), not before.
  > **Decision (2026-11-20): as recommended** ("Go ahead with it";
  > (4) built with L6 below).
- Proposed (2026-11-20, L5's part 3; asked: "imagine more ways the
  number of automatically laid joints can increase. The goal is to have a
  level 3 pylon where the steel is defined and to help the designer to go to
  level 4"). Not built; each measured on every thirteenth of the 78 private
  real towers, or counted on all 78. **What is left** after L5 (the joints
  not laid out whole, by the reasons the layout and its after-writing
  checks give; of 64 760 joints, 61 915 member ends left — main of
  2026-11-20, before L5): ends off their flange (no one roll lays both ends
  flat) 26 262 — at most 20° off 15 674 (their outstanding leg towards the
  flange 5 738, on an inner face running towards the other leg 4 604, the
  axis more than a plate's thickness out 4 389), 20°–45° 6 941, beyond 45°
  3 647; clashes after writing 12 914 and plates planned into steel 6 015;
  built-up members 8 630; flat on an inner face running towards the other
  leg 4 804; a splice's cover in the way 1 119; the longest pull-back 1 432;
  too short for their bolts 725. The only cause at a joint: the clashes
  after writing 4 632 joints, ends ≤ 20° off 4 517, built-up 2 542, inner
  face 1 647, 20°–45° off 1 379, beyond 45° 953, plates into steel 875, too
  short 446, the pull-back 230, a splice 184.
  - L5a. **Moves up to the shift limit** (30 mm) to bolt directly: on the
    sample, on top of L5, +0.6 points of the joints whole, +0.6 of the ends,
    12 % fewer plates; but moves of 18 mm median, the member's extra stress
    from N·e (e·A/W) 2.3 times the axial one at the median, 4.8 at most. No
    steel; the work point moved — shown with its usage, never silently.
  - L5b. **A packing plate under a bent flap** (the axis allowed two plate
    thicknesses out instead of one): +1.0 point of the joints whole, +0.9 of
    the ends on the sample (its own target, the outstanding leg towards the
    flange, barely: 257 → 246 such ends); one small part more per end; the
    member's axis a further plate's thickness out of the flange, not in the
    analysis (NOT ON THE SAFE SIDE until O45 D).
  - L5c. **A longer pull-back** (400 mm instead of 300): +0.2 points of the
    joints whole, +0.25 of the ends, plates +0.5 %: stops paying. L5d. **A
    larger shift limit** (60 mm) and L5e. **bends up to 30° or 45°**: no
    change on the sample (the axis limit fails first).
  - L5f. **A larger member** (a wider flange of what the ends bolt onto):
    of the ends on plates on the sample, 9 % (+10 mm of flange), 17 % (+20)
    and 23 % (+30) would bolt directly at the same cut, the plates of 6, 12
    and 18 % of the joints with plates gone. It lays out few more joints (the
    plates lay them out already): a trade of plates against the steel of a
    whole member (about +10 % of its weight per 10 mm of leg), and it
    changes the level 3 design (stiffness, forces, every joint of that
    member) — proposed to the designer with its usage, never applied.
  - L5g. **Other bolts**: one diameter less (16 → 12 mm) lands 9 % of the
    plate ends directly on the sample — more bolts for the same force, so
    only with the codes choosing them (O45 B); two gauge lines or staggered
    bolts for long ends, and the other leg of an unequal angle (J3: few):
    not measured. L5h. **The one bolt through the leg** (L5 above):
    3.7 % of the plate ends, a format field.
  - L5i. **Built-up members** (J6): 8 630 ends, the only cause at 2 542
    joints (up to +3.9 points). L5j. **The bracing's bolts as some of a
    splice's** (J7a's follow-up): 1 119 ends, 184 joints (+0.3). L5k.
    **Short members** (J8): 725 ends, 446 joints (+0.7). L5l. **Ends off
    their flange on an inner face** (J5, a bent or welded plate for tilted
    ends; C10): 6 446 ends tilted and 4 804 flat, the only cause at 1 647
    joints for the flat ones (+2.5).
  - L5m. **The clashes after writing**, the largest group (the only cause at
    4 632 joints, 7.2 points): a plate into a member's steel 3 962, a nut
    into a plate 1 439, steel into steel 1 397, a head into a plate 859 —
    next to look into one by one (L2's way), the moves of L5 and L5a helping
    some.
  - L5n. **A hand detail copied across towers of a type** (L4): the 78
    towers are 22 types, 63 of them of 7 types with three or more towers —
    each hand detail made once per type would save about seven in ten of
    them on such a line (counted, not measured).
  - L5o. **Holding bolts for the flat plates on a leg running through**
    (found with L5: such a plate has no bolt into that leg; the joint checks
    say its holding not checked): two provisional bolts as J2b's flats.
  **One way to weigh them per joint** (proposed): an ordered rule, each step
  tried only for the ends the steps before leave, within a step the least
  eccentricity, then the fewest parts — (1) as given or concentric, pulled
  back, bolted directly; (2) pulled back further to bolt directly; (3) moved
  by at most the plate's thickness to bolt directly (L5); (4) a flat plate,
  stopping short where it runs into steel; (5) a plate bent by a few degrees
  (L3); (6) a plate bent round the other leg (J2b); (7) a welded plate;
  (8) a sideways shift up to the shift limit — all of these automatic, then,
  **never applied silently, proposed to the designer with their effect on
  the usage**: (9) another bolt layout within the design's capacity (with
  the codes, O45 B); (10) a larger offset of the work point, in the analysis
  (L5a); (11) a larger member (L5f); (12) a hand detail, copied from a joint
  like it (J4, L4). Each step's cost in that order: no part; a cut only; an
  eccentricity no larger than a plate's; a plate; a bend; a bend and two
  bolts; a weld; an eccentricity up to 30 mm; then a change of the design.
  > **Questions:** (7) The weighing rule above, the automatic steps (1)–(8) in
  > that order, (9)–(12) only proposed → Recommended: yes. (8) Next of these
  > → Recommended: L5o (small, the plates' holding), then J6 (the largest
  > single gain, +3.9 points at most), then a look into the clashes after
  > writing (L5m); L5a after O45 A5; L5b after O45 D; L5c–L5e not.
  > **Decision (2026-11-20): as recommended** ("Go ahead with it";
  > L5o, J6 and a first look into L5m built with L6 below).
- [x] L6. **The flat plates' own bolts (L5o), plates on built-up members
  (J6's safe part), the clashes after writing counted (L5m)** (the order
  decided 2026-11-20). **Built 2026-11-20, in active development, not
  approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#holding-bolts-plates-on-built-up-members-and-the-clashes-after-writing-l6)):
  a flat plate on a member running on through the joint, which nothing of
  the joint's legs bolts onto, gets at least two provisional bolts of its
  own onto that member (`[plate.leg_bolts]`; more where one member on it
  has more — the program's starting value), within the flange, inside the
  plate, clear of the holes and steel there — the joint checks then check
  its holding (before: not checked); not on a plate stopping short of the
  work point nor on a built-up member (said). A face onto a built-up member
  whose angles are known goes onto a plate on the angle facing it, kept
  clear of the other angles (never between them: the packing not known),
  kept only where the joint lays out more ends, or as many on fewer
  plates; a built-up member's angles keep their root radius for the bolts
  landing on them (before none: on the safe side now). No format change.
  On the 78 real towers (kept privately): joints laid out whole 50.0 % →
  52.2 %, ends 65.2 % → 68.7 %, the ends left for a built-up member
  8 197 → 1 857, plates 65 240 → 71 499 (their steel 92.6 → 107.4 t),
  bolts 183 149 → 224 254, plates whose holding is not checked 24 491 →
  21 565 (L5o alone: 18 732), joints not fitting as given 26 → 26, a run
  again identical 78/78; the time per tower about 30 % more (median 26.8 → 35 s on six towers back to back: J6's guard plans joints with a built-up member twice more, the holding bolts' places searched). L5m: the clashes after writing counted
  by their parts (a plate into the steel of a member left as it is about
  3 900; a member left as it is no longer fitting the member laid out under
  it about 1 700; a head or nut against a plate about 2 500; steel against
  steel about 1 900) — not changed.
  > **Questions:** (1) The flat plates' holding bolts: two, or the most of one
  > member's on the plate — the program's starting value until the codes
  > choose the bolts → Recommended: keep until O45 B, the joint checks
  > checking them meanwhile. (2) No holding bolts on plates stopping short
  > of the work point (their outline would change) and on built-up members
  > (the format's `[plate.leg_bolts]` names a single angle's leg) →
  > Recommended: the short plates next (their outline planned round the
  > bolts), the built-up members with a reading of which angle (no new
  > field). (3) J6's plates: 6 600 more plates, a fifth more plate steel,
  > for 1 542 more joints whole → Recommended: keep (they are the plates a
  > hand detail would make; the bill of materials counts them). (4) The
  > root radius of a built-up member's angles kept by the nuts (fewer ends
  > bolted directly: about 180 joints) → Recommended: keep (on the safe
  > side). (5) Next for the clashes after writing → Recommended: first the
  > plates running into steel left as it is (about 3 900; the plan's check
  > misses a member drawn on its work line without bolts or a seat), then
  > the members left as they are no longer fitting (about 1 700: their
  > host's cut and move kept within their bolts, or the member laid onto
  > the host's plate), then the heads and nuts against plates. (6) Found:
  > main measured again lays out 32 376 joints whole, not the 32 652 of
  > L5's measured column (plates 65 240, not 61 800) → Recommended: trace
  > it before L5a. (7) Found: a J2b bent plate's own bolts drawn outside
  > its flat after writing, its members then left (about 400 ends before
  > L6, 486 with it) → Recommended: trace and fix next (small).
  > **Decision (2026-11-20):** (1) as built — two, or the most
  > of one member's on the plate; follow-up: the count from SIA 263 (with
  > O45 B; "you can try with SIA 263 later"). (2) as recommended: the short
  > plates next, the built-up members later. (3) keep ("we need them for
  > complex cases"). (4) keep. (5) the order as a starting point, not a
  > fixed rule ("if it needs change to make it better it should not be a
  > fixed decision"): changed where the measurements show a better order
  > or approach, with why. (6) trace it. (7) fix it. (6) and the first of
  > (5) built with L7 below, (7) traced there.
- [x] L7. **An end seated where its member is drawn, the measured columns
  traced, the bent flats' bolts traced, the clashes after writing**
  (the decisions on L6 of 2026-11-20). **Built 2026-11-20, in active
  development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#an-end-seated-where-its-member-is-drawn-the-measuring-traced-l7),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-joint-layout-an-end-seated-where-its-member-is-drawn-l7);
  no format change). **L6's question 6 traced: a difference of the
  measuring**, not a regression nor a merge effect — the bundled code
  plugin (the default member check's bolt minimums) is found beside the
  program or above the current folder; L5's later runs started where it had
  been built, its "before" column and L6's did not. On the same footing
  L5's moves gave +218 joints whole (not +494) and 1.0 % fewer plates (not
  6.2 %); L5's quick "guard" effect was the plugin too. From L7 on the
  measurements run with the bundled plugin (as the program ships). **The
  clashes after writing, first cause found and fixed** (the decided order a
  starting point: the measurements showed one cause under all three
  groups): an end lapped onto a member that is itself drawn off its work
  line (seated on a third, shifted, its gauge line moved through the work
  point) was drawn as if that member lay on its work line — off it, in the
  drawings and every check; now seated on it where it is drawn (the joint
  details; every file, not only laid-out ones; on the safe side). And a
  flat plate's own bolts at a joint laid out like another, mirrored, name
  the leg the map carries the other's onto (before: the other leg, off the
  plate). On the 78 real towers (kept privately; with the bundled plugin):
  joints laid out whole 51.9 % → 52.5 % (+413), ends 68.4 % → 69.4 %,
  plates 67 432 → 69 154, plates' holding groups 18 269 → 21 042, clashes
  after writing: a plate into steel 4 089 → 3 117 ends, a nut into a
  plate 1 519 → 1 204, a member left as it is no longer fitting 1 755 →
  1 734, a plate's own bolts outside its outline 294 → 228; joints not
  fitting as given 28 → 35 (one tower: ends now drawn on what they bolt
  onto where it is), as assumed 13 028 → 12 906; a run again identical
  78/78. **L6's question 7
  traced, not fixed**: the bent flat's member is mostly one the run named
  what it bolts onto in its planning copy and does not lay out — written
  without the name, it is drawn elsewhere; writing the name was tried (on
  six towers 17 → 12 such ends) but turns those members' assumed bolts into
  given ones (not fitting as given 34 → 102) for no more ends: not kept.
  L5o on short plates: not reached.
  > **Open questions:** (1) An end seated on its member where that member is drawn
  > (the joint details of every file change where such ends are) →
  > Recommended: keep (the drawings and checks then see the steel where it
  > lies; on the safe side). (2) The measurements from now on with the
  > bundled code plugin, L5's figures corrected as above → Recommended:
  > yes. (3) The bent flats (and plates, ends) on a member the run names but
  > does not lay out: plan such a member where the file will draw it (the
  > joints with such members in detail once more without the run's names)
  > → Recommended: next, measured first. (4) The members left as they are
  > no longer fitting (about 1 700; mostly the partner of a member bolting
  > onto it, off its flange): when the plan lays out the member such a
  > partner bolts onto, keep the partner's bolts on it — its cut no further
  > than the partner's first bolt less the end distance, its move within
  > them — else leave it → Recommended: try next, measured. (5) Heads and
  > nuts against plates (about 2 300 after L7; mostly of members left for
  > a hand detail against plates on members left as they are): keep the
  > heads and nuts of members left for a hand detail clear in the plan, as
  > their steel already is (J2) → Recommended: try, measured (it may lay
  > out fewer ends where a hand detail would have moved them). (6) A plate
  > into the steel of a piece running on as one part with another (the
  > largest plate clash left) → Recommended: trace next. (7) L5o on short
  > plates (L6's question 2) → Recommended: after (3).
- [x] L8. **A joint planned where its members are drawn, the partners'
  bolts kept, the bolts already there found** (L7's proposals 3 to 6 in
  L7's recommended order).
  **Built 2026-11-21, in active development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-joint-planned-where-its-members-are-drawn-the-partners-bolts-kept-l8),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-21-joint-layout-a-joint-planned-where-its-members-are-drawn-the-partners-bolts-kept-l8);
  no format change). **L7's proposal 3 built (fixes L6's question 7)**: a
  joint with an end the run named what it bolts onto in its planning copy
  but does not lay out (the name not written, the member drawn elsewhere)
  is planned once more with that member where the file draws it, kept
  where it lays out more ends, or as many on no more plates, leaving no
  member it laid out or left for a hand detail unsaid. **L7's proposal 4
  built**: an end laid out onto a member left as it is that bolts onto it
  keeps that member's bolts — its cut and move only where each hole stays
  within its flange, past its cut by the end distance, its own bolts the
  minimum spacing away (the code's, else the default minimums: assumed);
  else left for a hand detail in the plan, said. **Found measuring,
  fixed**: the bolts already there on a face were missed by the plan away
  from the structure's origin. **L7's proposal 5 tried, not kept** (no
  change on six towers); traced: nearly all heads and nuts against plates
  are the end's own bolts against another plate of the joint. **L7's proposal
  6 traced, not fixed**: a plate whose outline after writing reaches over
  a run lapped on the same face. L5o on short plates: not reached.
  On the 78 real towers (kept privately; with the bundled plugin), before
  → as drawn → L8: joints laid out whole 52.5 % → 53.4 % → 53.3 %, ends
  69.4 % → 70.7 % → 70.1 % (of more ends asked: an end left for a
  partner's bolts is now named by the plan), plates 69 154 → 70 860 →
  70 722 (their steel 111.8 → 116.1 → 115.8 t), the bent flats' bolts off
  their flat 228 → 37 → 39 ends, members left as they are no longer
  fitting 1 734 → 1 379 → 152, plates whose holding is not checked
  21 270 → 21 759 → 20 973, joints not fitting as given 35 → 35 → 42 (one
  joint repeated on seven towers of one type: a member nested in the
  partner carries its bolts onto the end now left; said by the joint
  checks), as assumed 12 906 → 12 877 → 12 883, a run again identical
  78/78; the time per tower (six towers, back to back,
  twice, load 5–6) median 30 → 41 → 45 s, the largest 36 → 47 → 50 s.
  > **Open questions:** (1) Plan a joint again with the members named but not laid
  > out where the file draws them (the run's time about a third more) →
  > Recommended: keep (more ends, the bent flats' bolts off their flat
  > gone; the plan sees what the checks see). (2) The partners' bolts kept
  > on the end they bolt onto: about as many ends on 138 fewer plates, 45 fewer
  > joints whole, the members no longer fitting after writing 1 379 → 152,
  > one joint more not fitting as given (on seven towers) → Recommended: keep (the
  > decision made in the plan where the joint is planned round it, no end
  > taken back after writing for it, fewer plates; on the safe side); the
  > alternative: off (more ends laid out, each taken back after writing
  > where its partner's bolts no longer fit). (3) The plan keeping clear of
  > the bolts already there wherever the structure lies (a fix) →
  > Recommended: keep. (4) Heads and nuts against plates: nearly all
  > (1 751 of 1 754 ends) are the end's own bolts against another plate
  > of the joint, not a hand member's (L7's proposal 5 tried: no change)
  > → Recommended: next, trace where the plan misses them, then the ends'
  > heads and nuts and the plates checked against each other across the
  > joint's planes in the plan. (5) Plates into a run
  > lapped on the same face (L7's proposal 6) → Recommended: next with
  > (4): the plate's planned outline as after writing, checked against the
  > run, else cut short of it as a short plate is. (6) L5o on short plates
  > → Recommended: after (4) and (5).
- [x] L9. **A plate read in its own plane, plates planned as written,
  short plates held, the run faster** (L8's questions 4 to 6 in L8's
  recommended order, then the speed). **Built 2026-11-21, in active development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plate-read-in-its-own-plane-plates-planned-as-written-short-plates-held-l9),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-21-joint-layout-a-plate-read-in-its-own-plane-plates-planned-as-written-l9);
  no format change). **L8's question 4 traced and fixed**: the heads and
  nuts against plates were nearly all an end's own bolts against its
  **own** plate, drawn in a wrong plane — a plate's outline as written
  read back from its first three corners, in a line where it runs
  straight (on the private towers' written files 22 % of the outlines
  more than 2° off); now from all its corners. **Found with question 5,
  fixed**: an end on a plate lying on a member drawn off its work line
  was seated as if that member lay on it, where nothing else bolted onto
  the member directly. **L8's question 5 built**: a welded plate's flat
  plate (step 4) planned with its outline as written (round the work point,
  the seams and the flange under them), else stopping short of the work
  point and cut straight, else the ends in their own planes left for a
  hand detail; and after writing, a flat plate with nothing bolted on it is
  its welded plates' members' (before, its clashes were written unsaid:
  **not on the safe side before L9**). **L8's question 6 (L5o on short
  plates) built**: holding bolts on a plate stopping short of the work
  point where its outline grown round them still fits. **Faster, every
  number the same** (all 78 written towers byte for byte): the least-cut
  clips only where they cut, the joint details' model without the plastic
  moduli, a connection's empty test. On the 78 real towers (kept
  privately; with the bundled plugin), L8 → the plate's plane → the plates
  on members drawn off their line and the flat plates as written → a flat
  plate's clashes after writing owned and short plates held: joints laid out whole 53.3 % → 54.7 % → 56.2 % → 55.8 %, ends 70.1 % →
  71.3 % → 71.6 % → 71.0 %, plates 70 722 → 72 063 → 70 940 → 69 295 (their steel 115.8 →
  120.6 t), heads and nuts against plates after writing 1 754 → 807 →
  804 → 795 ends, plates into steel after writing 2 326 → 2 300 → 1 410
  → 1 517, plates whose holding is not checked 20 973 → 21 049, joints not
  fitting as given 42 → 53 (mirrored twins of joints known since L8, and
  members left as given beside ends now drawn where they are; said by the
  joint checks), a run again identical 78/78; the last step's fewer ends
  (−1 178) are mostly ends laid out before with a clash of their flat plate
  written unsaid (measured alone on six towers, the short plates' holding
  bolts cost 18 ends of 9 537); the time per tower (six towers, back to
  back, twice, load 3 to 8) median 45 → 42.5 (L9 without the speed) → 33 s,
  the largest 50 → 45 → 34.5 s.
  > **Questions:** (1) A plate's plane read from all its corners (every file
  > with plate outlines given reads so; files laid out before too) →
  > Recommended: keep (a fix: the plate and its ends drawn where they are).
  > (2) An end on a plate seated on the plate's member where that member is
  > drawn (every file where such plates lie) → Recommended: keep (L7's rule,
  > for plates too). (3) A welded plate's flat plate planned as written,
  > else short, else the ends in their own planes left; its clashes after
  > writing its welded members' → Recommended: keep (the plan sees what is
  > written; the second was not on the safe side). (4) Holding bolts on
  > short plates: on the 78 towers the plates' holding groups checked 21 908 → 22 443 and the plates whose holding is not checked 22 003 → 21 049; measured alone on six towers: 3 fewer joints whole and 18 fewer ends (of 9 537), 12 fewer plates → Recommended: keep (more plates' holding checked:
  > on the safe side); the alternative: off (`short_holds`). (5) The speed:
  > a method added to the section crate (`elastic_properties`), the
  > finite-element model's sections built with it (the same values) →
  > Recommended: keep. (6) What is left of the heads and nuts against
  > plates (795 ends): mostly an end's own nut 1 to 4 mm into its own
  > plate where two ends on one plate lie a few degrees off each other (each
  > within the 2° decided) → Recommended: next — the plate drawn in the
  > plane of the flange it lies on and an end's own head and nut against its
  > own plate tested as lying on it where its leg lies within 2° of it (it
  > bolts flat by the rule decided), measured first. (7) The plates into
  > steel left (1 517 ends; bent flats, short plates, plates in their
  > members' own planes) → Recommended: trace next, kind by kind. (8) Not
  > written: the tests L8 could not write (the bolts already there away
  > from the origin; an end keeping its partner's bolts — on the invented
  > split joint no cut and move keeps them: the pieces' bolts lie nearer
  > the redundant's end than their end distance) → Recommended: with the
  > next step, from an invented joint built for them.
  > **Decision (2026-11-21):** "Keep what's built and move forward": (1)–(5) kept as built,
  > (6)–(8) go ahead — with L10 below).
- [x] L10. **Members on either side of a leg's flange, bolts that join
  nothing, a plate in its flange's plane** (an idea from
  photographs of real towers, the picture of two bolts joining
  nothing, and L9's questions 6 to 8). **Built 2026-11-21, in active development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#members-on-either-side-of-a-legs-flange-bolts-that-join-nothing-a-plate-in-its-flanges-plane-l10),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-21-joint-layout-members-on-either-side-of-a-legs-flange-l10);
  no format change). **The idea built**: where two or more ends
  on one face of a leg's flange go onto a plate (or one is left for want
  of room beside another), some of them half a turn onto the flange's other
  face — the diagonals onto the inner face first, as in the photographs —,
  kept where the member's joints then lay out more ends, or as many on
  fewer plates (joint by joint, none worse), and applied only where every
  end so moved lies no farther from the work point across the flange than
  now (onto the inner face: nearer); the other way only proposed, with the
  bending it would add. The move across the flange is a seat, not a
  `shift` (the analysis leaves every face's seat out, as before; NOT ON THE
  SAFE SIDE in that sense for every end, as before). **The picture
  traced and fixed**: an end left as it is that bolts onto nothing (pieces
  in line not one part) is drawn with its design data's bolts, which join
  nothing; such a joint is no longer counted whole, the member by hand,
  said; the bolts are not moved onto the plate (a question). **L9's
  question 6 built**: a plate on a flange, its members within 2°, drawn in
  the flange's plane, and an end's own head and nut on its own plate
  touching it within 2° (the 2° rule). **L9's question 7 traced,
  not fixed**: two in three of the plates into steel that take ends back
  run into a piece running on as one part through the joint (mostly at
  crossings left for a hand detail anyway). **L9's question 8**: the bolts
  already there far from the origin and a short plate's own bolts tested on
  invented joints; an end keeping its partner's bolts still not (no
  invented joint reaches it). **The second picture (two diagonals
  on both faces of one plate) traced, not built**: on the same tower laid
  out as measured that joint lays out both diagonals directly, no plate;
  ends on both faces of one plate are left for L11. On the 78 real
  towers (kept privately; with the bundled plugin), L9 → the face step alone → L10: joints laid out whole 55.8 % →
  55.7 % → 55.1 % (the joints with bolts joining nothing no longer counted
  whole), ends 128 092 → 128 237 → 130 329 (71.0 % of more asked), plates
  69 295 → 69 320 → 70 140 (their steel 120.6 → 123.1 t), nuts into plates
  after writing 776 → 20 ends, members left after the clash rounds 10 619 →
  9 438, joints not fitting as given 53 → 48, as assumed 11 633 → 11 461,
  bolts joining nothing in joints counted whole 1 289 ends (3 217 bolts)
  → 0, a run again identical 78/78; the time per tower (six towers, back to back, twice)
  median 33 → 35 s, the largest 34.5 → 38 s (load 2 to 3).
  > **Questions (asked 2026-11-21):** (1) The members on either side of a leg's flange
  > (the half turn tried, kept where the member's joints lay out more ends,
  > or as many on fewer plates, and only where every end so moved lies no
  > farther from the work point across the flange): on the 78 towers,
  > alone, ends laid out 128 092 → 128 237, joints whole 36 130 → 36 102, plates 69 295
  > → 69 320 (1 586 ends turned, 1 385 onto the inner face; 166 proposed
  > the other way); small, as the clash check after writing takes back
  > some of what the plan saved → Recommended:
  > keep on. (2) The move across the flange written as the end's seat, not
  > as a `shift` (the plan asked for the shift; the format's `shift` lies in
  > the face, and the analysis leaves every face's seat out, the inner
  > face's nearer the work point than the outer's) → Recommended: keep;
  > every end's offset across its flange into the analysis later, with
  > O45 D (a new field, structure file version 24). (3) The photographs'
  > pattern first (the diagonals onto the inner face): no gain measured on
  > six towers (the same ends, 8 more plates than the later class first) →
  > Recommended: keep (the pattern decided, no end lost). (4) The half turns
  > the other way (onto the outer face, the flange's and the end's thickness
  > farther out) only proposed in the notes with e·A/W (166 notes on the 78
  > towers) → Recommended: keep as proposals; a list in the window to take
  > them by hand later. (5) A joint with bolts joining nothing not counted
  > whole (the joints whole 55.7 → 55.1 % on the 78 towers with (6)'s gain
  > in: those said honestly); the bolts
  > not moved onto the layout's plate as its holding bolts → Recommended:
  > keep; confirm the pieces in line one part where proposed (J9), which
  > takes them away; using an end's own bolts as a plate's holding bolts
  > only with a format decision. (6) A plate drawn in its flange's plane
  > and an end's own head and nut on its own plate touching it within 2°
  > (every file) → Recommended: keep. (7) L9's question 7: plates into a
  > piece running on as one part (two in three of the plate clashes that
  > take ends back) → Recommended: next, a bent plate's flat and flap
  > planned against such a piece as written (as L9 did for the welded
  > plates' flat plates). (8) Both faces of one plate (the second
  > picture) → Recommended: L11, counted first (how often a flat and a bent
  > plate on one face could be one plate). (9) An end keeping its
  > partner's bolts: no invented joint reaches it → Recommended: write the
  > test from a joint kind found on the real towers, reproduced invented.
  > **Decision (2026-11-22)** on (5), with L12's question 3: "Ok with
  > recommendations go ahead" — an end's own bolts used as a plate's
  > holding bolts, with the format field it needs, allowed (built as L14's
  > base member's end bolts). (1) to (4) and (6) to (9) not decided
  > explicitly.
- [x] L11. **Solve the clashes, an end moved to pass the flange on a plate,
  both faces of one plate, a leg turned against its joints** (four pictures of a real tower and words of 2026-11-21). **Built 2026-11-21, in active development,
  not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#solve-the-clashes-an-end-moved-to-pass-the-flange-on-a-plate-both-faces-of-one-plate-a-leg-turned-against-its-joints-l11),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/joint-layout.md#solve-the-clashes),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-21-joint-layout-solve-the-clashes-face-lining-steps-a-leg-turned-against-its-joints-l11);
  no format change). **A. Joint details**: the problems grouped by kind with
  counts, closed until opened, no button per problem; one **Solve the
  clashes…** working out the joint's best whole solution on copies (the
  layout of the joint, hand values kept then replaced; the layout's
  proposals at the joint confirmed, marked; then the fixes of what is left),
  weighed by clashes, problems, members left by hand, refused where it pulls
  back a leg or a member running on, turns a leg, changes a section or makes
  the joints around worse; what it changes listed (turns, moves,
  confirmations marked), the close-up before and after, usage on request,
  Apply one undo step; when nothing is better it says why. **B. Face-lining
  steps added to the plan** (not one rewritten procedure): an end on a plate
  whose bolts would need more than the longest pull-back to pass the flange
  moved sideways within the shift limit (its `shift`); two plates on
  flanges in one plane of members one part made one; an end on a bent or
  welded plate lying flat in a flange's plane on its inner side, leaving
  over the heel, onto the back of that flange's plate (both faces of one
  plate), drawn there by the joint details. Each kept at a joint only where
  it lays out more ends or as many on fewer plates, and planned again
  without them where the joint lays out fewer ends after writing (the run's
  guard). **C. A leg turned against its joints** found from the bracing
  ends' planes through the leg's axis (two members agreeing within 4°, more
  than 2°; the faces through the neighbouring legs a hint only), listed by
  Lay out joints and offered in Solve the clashes with its effect, never
  applied silently.
  On the 78 real towers (kept privately; with the bundled plugin), L10 →
  L11 (the end moved to pass the flange off in a run): joints laid out
  whole 35 687 → 35 656 (55.1 %), ends 130 329 → 130 097 (70.9 %), plates
  70 140 → 67 532 (−3.7 %; one plate per plane on 822 pairs, both faces of
  one plate 755 ends), joint by joint 1 675 better (more ends, or as many on
  fewer plates) and 240 worse (80 no longer whole, 49 newly whole) — the
  run's guard plans a joint again without the steps where it lays out fewer
  ends after writing, but a joint can still lose an end through a
  neighbour's change; a run again identical 78/78; the time per tower (six
  towers, back to back, twice, nothing else running) median 35 → 38.5 s, the
  largest 38 → 41 s. The end moved to pass the flange,
  measured alone on six towers: fewer ends at 11 joints, more at 8, plates
  +2 — not better in a run, so off there and tried per joint by Solve the
  clashes. The leg-rotation check: after Orient angles 114 of 9 429 leg
  pieces flagged on 22 towers (110 at leg extensions where Orient finds no
  faces, ±3.8° to ±4.1°; four at ±13.5° where Orient's faces say 0°); as
  imported (no Orient) 4 212 of 8 695 (the import's rolls). The example
  joints: the splice joint, as imported, Solve the clashes 35 clashes → 4,
  with the leg turn it proposes (+3.8°, the tower's faces agree) → 0, all
  six ends bolted directly; after Orient angles → 0 with the end moved
  sideways, one plate per leg plane (the picture); the joint of
  bolts joining nothing → 0, nothing left, the pieces confirmed one part;
  the joint of two diagonals → 0 clashes with three plates (the second
  diagonal 3.6° off its flange by its roll as imported: not flat enough for
  the plate's back; with hand values replaced one plate, the diagonal
  half-turned, its other end one problem more → refused).
  > **Questions:** (1) Problems grouped and closed, one Solve the clashes, no
  > button per problem; the per-problem fixes now only a last step of the
  > solution, never pulling back a leg or a member running on → Recommended:
  > keep. (2) The solution may confirm the layout's own proposals at the
  > joint (pieces in line one part, a leg splice place), marked, applied
  > with Apply (one undo step) → Recommended: keep (the rules decided for
  > them; marked, one click to undo); the alternative: a tick, off by
  > default. (3) The end moved sideways to pass the flange on a plate: off
  > in a run (measured not better), tried per joint by Solve the clashes →
  > Recommended: keep so. (4) Both faces of one plate and one plate per
  > plane on in a run: 3.7 % fewer plates, 1 675 joints better, 240 worse
  > (232 ends fewer in all) → Recommended: keep on, and next trace the
  > worse joints (a neighbour's merged plate or back-face end taking room
  > after writing); the alternative: off in a run, tried per joint like (3).
  > (5) A member on a plate's back drawn there by the joint details (every
  > file; before: drawn off the plate) → Recommended: keep (a fix). (6) The
  > leg-rotation check: proposals only; after Orient angles 114 pieces,
  > mostly leg extensions Orient finds no faces for → Recommended: next,
  > Orient angles turning such pieces by the joints' estimate (proposed with
  > its effect), and a look at the one tower where the joints and the faces
  > disagree by 13.5°. (7) Not built: the plates at a leg splice as the
  > splice's outer covers ("everything bolted to the plates", the legs'
  > splice bolts through the gusset) → Recommended: next with J7a's
  > follow-up (a cover grown into a gusset; a format field). (8) Not built:
  > one general per-joint procedure replacing the special passes (the plan's
  > generalisation) — the new steps were added to the plan in the decided
  > order and measured → Recommended: continue step by step, each measured
  > joint by joint, rather than one rewrite.
  > **Answered 2026-11-21 (evening): (1) and (2) approved** (the problems
  > kept grouped and closed, one Solve the clashes; one-click Apply,
  > including the layout's own proposals at the joint, marked); **(3)–(8)
  > not answered yet** (the joints grouped first was asked for: L12
  > below).
- [x] L12. **The joints grouped by what comes in and how it lies; a chord
  turned against its joints (a setting, off)** (asked 2026-11-21:
  "grouping the joints based on how they are laid out and what kind of
  members come in … see if we would need to apply per group methods or
  have it working differently based on the incoming parts … The goal is to
  lay the joints so that it works most of the time"). **Built 2026-11-21, in active development, not
  approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-joints-grouped-by-what-comes-in-and-how-it-lies-l12),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/joint-layout.md#a-joints-group),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-21-joint-layout-the-joints-grouped-by-what-comes-in-and-how-it-lies-l12);
  no format change). **The grouping**: every joint described from its
  details alone — its host (what the other ends bolt onto: class first,
  then the steel area), what runs through along it (one part, the same
  section, a splice, the section changing, nothing), its place (body, arm,
  top) and per incoming end its class, a plan member or not, its size, its
  angle to the host, how far its axis runs out of the host's flanges'
  planes (in within 2°, a few degrees out within 16°, out beyond) and how
  far its leg lies off (its roll). Measured on the 78 private real towers,
  as imported and after Orient angles: the place and the members' counts
  explained less than **how the incoming ends lie against the host's
  flanges** — all in a flange's plane 80 % whole after Orient angles (65 %
  as imported), some a few degrees out 13 % (16 %), some out of plane 5 %
  (3 %), in every place. So a group is *what the ends bolt onto · what
  comes in · how they lie* (89 groups; the 30 largest hold 88 % of the
  joints); shown in Joint details as "Group: …". The largest groups (after
  Orient angles; whole as imported → after):

  | group | joints | whole | of the ends left by hand |
  |---|---|---|---|
  | chord running on (arm, top) · with plan members · all in a flange's plane | 12.9 % | 34 → 70 % | 8.3 % |
  | member running on (body) · redundants · all in plane | 10.9 % | 62 → 98 % | 0.4 % |
  | chord running on · bracing · all in plane | 6.8 % | 75 → 87 % | 1.4 % |
  | built-up member · redundants · all in plane | 5.6 % | 46 → 47 % | 6.3 % |
  | leg running on · redundants · all in plane | 5.0 % | 14 → 98 % | 0.3 % |
  | chord running on · redundants · all in plane | 4.5 % | 43 → 97 % | 0.2 % |
  | built-up leg · redundants · all in plane | 4.2 % | 4 → 97 % | 0.4 % |
  | leg running on · bracing · all in plane | 4.1 % | 52 → 96 % | 0.5 % |
  | member running on (body) · with plan members · all in plane | 4.0 % | 24 → 83 % | 1.1 % |
  | built-up member · redundants · a few degrees out | 3.4 % | 15 → 11 % | 2.5 % |
  | member running on (body) · with plan members · a few degrees out | 2.0 % | 16 → 20 % | 3.3 % |
  | nothing runs through · bracing · out of plane | 2.0 % | 0 → 0 % | 9.4 % |
  | member running on (body) · with plan members · out of plane | 1.9 % | 0 → 0 % | 5.8 % |
  | crossing · nothing else · none to measure | 1.9 % | 23 → 51 % | 0.2 % |
  | chord running on · with plan members · out of plane | 1.8 % | 4 → 1 % | 5.5 % |
  | built-up member · with plan members · out of plane | 1.8 % | 3 → 7 % | 6.0 % |
  | leg running on · with plan members · out of plane | 1.5 % | 0 → 0 % | 3.6 % |

  **Why ends are left** (43 909 after Orient angles): an end's axis more
  than 2° out of the host's flanges' planes 43 %; in a flange's plane but
  its leg not flat there (its roll set at its other end, or its leg on the
  host's other flange) 19 %; room (a plate into steel, clashes, the
  pull-back, too short) 18 %; a built-up host 10 %; bolts joining nothing
  7 %; a leg splice 3 % — the same causes in every place. Pareto: ten
  groups hold 57 % of the ends left; seven of them have a plan member
  coming in (plan and hip members: 57 % of the ends left). **Per group
  or general**: what is missing is general and driven by the incoming
  ends (an end's host chosen by the plane its axis lies in, a member ending
  at the joint too — the plan members onto a horizontal's level leg; a
  built-up member's seat by that plane, then J6's plates), except two
  causes of their own group: where nothing runs through, the base member's
  own bolts join nothing (565 joints left for that alone — L10's question
  5, a format decision), and chords whose joints say they are turned
  (built as a setting, off). **A chord turned against its joints**
  (`LayoutSettings::chord_turns`, off): L11's leg turn read for a chord
  (a host piece running on that is not a leg), in rounds — turned, the run
  made again, kept per chord where its joints lay out more ends or as many
  on fewer plates, none fewer at any — until nothing flagged helps.
  Measured (78 towers, after Orient angles; L11 → the setting on): joints
  whole 35 656 → 35 884 (230 gained, 2 lost), ends 130 097 → 130 943,
  plates 67 532 → 67 798, joint by joint 858 better and 60 worse, the time
  per tower median 41 → 164 s (four to five runs of the layout);
  a run again identical on 5 of 6 towers tried (on the sixth some chords are turned back: not stable there). Unweighed, every flagged chord turned: +633 whole but
  1 396 joints worse. L11's leg turns applied (its question 6): +54 whole,
  101 better, 14 worse.
  > **Questions:** (1) The grouping (what the ends bolt onto · what comes in ·
  > how they lie), shown in Joint details, nothing depending on it →
  > Recommended: keep. (2) Per group or general: general rules driven by
  > the incoming ends, two group causes apart → Recommended: next, an
  > end's host chosen by the plane its axis lies in, including a member
  > ending at the joint (the plan and hip members onto a horizontal's level
  > leg or a level plate across two), measured joint by joint; then the
  > built-up member's seat by that plane and J6's plates. (3) Where nothing
  > runs through: the base member's end bolted onto the gusset the others
  > bolt onto, its own bolts the gusset's holding bolts (a format field;
  > 565 joints wait for it alone) → Recommended: yes, with the format
  > decision. (4) The chords turned against their joints
  > (`chord_turns`, off): +228 joints whole, 858 better and 60 worse, but
  > four times the time, and a chord's roll is Orient angles' → Recommended:
  > keep off in a run; next, propose the chord turns as L11 proposes the
  > leg turns (Lay out joints' preview and Solve the clashes, with their
  > effect, a tick to apply), and trace why Orient angles' turn of a chord
  > (to the faces through its neighbouring chords) and its joints disagree
  > by a few degrees (a fix there costs no time). (5) The leg turns L11
  > proposes (its question
  > 6), measured applied after Orient angles: 114 pieces, joints whole
  > +54 (58 gained, 4 lost), ends +145, plates −28, 101 joints better and
  > 14 worse → Recommended: offer them in Lay out joints' preview with a
  > tick (applied with the run, one undo step), as Solve the clashes does
  > per joint. (6) The ends 2° to 5° out of their host's flange plane
  > (12 039 ends, 41 % left; from 5° to 20° 82 % left): the 2° rule
  > decides them → Recommended: keep the 2°; the chord turns bring about a
  > tenth of them within it (measured), the rest are for the bent plate —
  > next, trace why the bent plate fails from 5° to 20° (its outstanding leg
  > towards the flange, the inner face over the heel, the welded plate's
  > offset limit).
  > **Decision (2026-11-22):** "Ok with recommendations go ahead" — (1)–(6)
  > approved with the recommendations: the grouping kept;
  > general rules driven by the incoming ends (L13 below); (3) the base
  > member's own end bolts as the gusset's holding bolts where nothing runs
  > through, with its format field (a structure file version) — allowed,
  > also for L10's question 5; (4) the chord turns off in a run, offered
  > with a tick, the disagreement with Orient angles traced; (5) the leg
  > turns offered with a tick; (6) the 2° kept.
- [x] L13. **An end's host chosen by the plane its axis lies in** (L12's
  recommendation, the decisions of 2026-11-22). **Built 2026-11-22, in active development, not
  approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#an-ends-host-chosen-by-the-plane-its-axis-lies-in-l13),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-22-joint-layout-an-ends-host-chosen-by-the-plane-its-axis-lies-in-l13);
  no format change). **A. The host by the plane** (`plane_hosts`, on): an
  end more than 10° out of today's choice's flanges' planes, held by no
  member running through, named onto a single angle **ending** at the joint
  whose flange's plane holds its axis (a plan diagonal onto a face
  horizontal's level leg) — of a class at least its own and as wide, the one
  it already lies flat on first, no chains, where nothing runs through only
  a plan or hip member; the name taken back where its member's turn would
  spoil its other ends; every such joint planned once more without it (its
  member turned as without it) and written, today's kept where not worse.
  An end laid onto a member that ends at the joint (also L1 d's): that
  member's own end bolts carry its force too, checked for its own force only
  — **NOT ON THE SAFE SIDE**, said in the run's notes. On the 78 real towers
  (kept privately; with the bundled plugin), L12 → A: joints whole 35 656 →
  35 692, ends 130 097 → 130 444, plates 67 532 → 67 894, 390 joints better
  and 41 worse, a run again identical 78/78. Not built: a level (or bent)
  plate across two horizontals.
  > **Questions (asked 2026-11-22):** (1) The host by the plane, an end more than 10° out of
  > today's choice (the ends 5° to 10° out renamed too: 250 joints worse,
  > 137 better) → Recommended: keep (10°, measured). (2) Where nothing runs
  > through, only plan and hip members so named until the base member's
  > bolts are decided (the face members there: 123 worse, 34 better) →
  > Recommended: keep; look again with item 5 (the base's bolts). (3) An
  > end laid onto a member ending at the joint: that member's end bolts
  > checked for its own force only — NOT ON THE SAFE SIDE, said →
  > Recommended: next, the joint bolt groups follow the force through (the
  > host's end bolts with the vector sum of what bolts onto it near its
  > end).
  > **Decision (2026-11-22):** "for L13 go with recommendations" — (1) to
  > (3) approved as recommended (with questions 4 to 7 below).

  **B. A built-up member's seat by the plane** (every file's joint
  details): an end on a built-up member whose angles' flanges' planes hold
  its axis lies with its leg in that plane; an end naming nothing it bolts
  onto has its leg chosen against the member the layout plans it onto (before
  its long leg: L12's ends "out of the face by 60° to 76°"). L13 A → B:
  joints whole 35 692 → 35 940 (none lost), ends 130 444 → 130 779, plates
  67 894 → 67 917, 601 joints better and 301 worse (mostly plan members now
  flat on a built-up member's flange whose plate runs into steel: J6's
  rest); the time per tower (six towers, back to back, twice) median
  38.4 → 37.8 s, the largest 40.3 → 40.1 s (L12 → A and B). Traced, not
  built: a built-up member running on given the
  redundant as what it bolts onto (none on the 78 towers with the pieces in
  line confirmed); a plate between a built-up member's angles (J6's rest).
  > **Questions (asked 2026-11-22):** (4) The built-up seat by the plane, on every file (301
  > joints worse, 601 better, +248 whole) → Recommended: keep; next, J6's
  > plate between a built-up member's angles (where such ends belong).
  > **Decision (2026-11-22):** "for L13 go with recommendations" — (4)
  > approved as recommended.

  **C. Leg and chord turns offered with a tick** (the decisions on
  L12's questions 4 and 5; [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/joint-layout.md#leg-or-chord-turned-against-its-joints)):
  Lay out joints' preview lists the leg and chord pieces the joints say are
  turned, a tick each (off by default); ticked, the preview is worked out
  with the turns and says the run with and without them (measured); Apply
  writes them with the layout, one undo step. Solve the clashes offers the
  chord pieces as the leg pieces. The run's `chord_turns` stays off.
  **Orient angles against the joints traced**: every flagged chord piece
  Orient angles set (839 on the 78 towers) is flagged by exactly half its
  faces' difference from square (Orient bisects; the joints' estimate counts
  only the ends bolting onto the piece and asks for one flange in their
  face, the other then twice as far off); a rule tried (a flange in the face
  that alone has members ending on the chord) changed 2 of 839 — not a fix
  at no cost, left as built.
  **D. The few-degree bent plate, 5° to 20° (traced, not fixed)**: of the
  ends 5° to 20° out of their host's flange plane after L12 (10 101), 7 704
  left: the welded plate's tests after the bent plate — its outstanding leg
  towards the flange (1 405), its axis farther out than a plate's thickness
  (1 174) —, the inner face towards the angle's other leg (about 1 230),
  measured against a flange its axis does not lie in (about 1 800, partly
  what B now seats right).
  > **Questions:** (5) The turns offered with a tick, the preview's run with and
  > without them → Recommended: keep. (6) Orient angles' chord turn left as
  > the bisector (faces off square: neither face flat within 2° where the
  > difference is over 4°) → Recommended: keep; the ticks weigh per chord.
  > (7) Not built: L12's question 3 (the base member's own bolts as the
  > gusset's holding bolts, a format field — allowed 2026-11-22) →
  > Recommended: next, as its own step (a structure file version, the reader
  > keeping older files, the joint checks' holding group from those bolts).
  > **Decision (2026-11-22):** "for L13 go with recommendations":
  > questions 1 to 7 approved as recommended.
- [x] L14. **The force through a host's own end bolts; the base member's
  end bolts as the gusset's holding bolts** (the decisions of
  2026-11-22: L13's question 3, L12's question 3 / L10's question 5). **Built 2026-11-22, in active
  development, not approved yet.**
  **1. The force followed through**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-groups.md#the-force-through-a-members-own-end-bolts-l14),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-22-joint-checks-the-force-through-a-members-own-end-bolts-l14);
  no format change, the plugins' interface unchanged): an end bolted onto a
  member that ends at the joint (L1 d's and L13's names) — that member's
  own end bolts carry its force and the end's (each along its line, their
  moment about the bolts' centroid, shared elastically; each bolt the
  larger of that and the member's own force alone, on the safe side), in
  the group of what it bolts onto, a plate's holding bolts, a welded
  plate's welds and a group of its own end bolts ("its end bolts with … laid
  onto it": shear, bearing on the member and the plate). Still NOT ON THE
  SAFE SIDE, said on a row and in the run's notes: the member's own steel at
  those bolts (net section, tearing out) and a plate's own checks under them
  (its own force only). On the 72 real towers with loads (kept privately,
  one vertical case): 414 such groups (usage median 15 %, at most 78 %); 5
  usages of the rows before change, all up (largest 54 % → 137 %, a plate's
  holding bolts); 867 ends onto a member bolting onto nothing or whose
  bolts are not placed now said NOT CHECKED (before silent); the layout
  unchanged.
  > **Open questions:** (1) Each bolt the larger of the force followed through and
  > the member's own alone (a relieving end not counted on) → Recommended:
  > keep (on the safe side; a usage can only grow). (2) The member's own
  > net section and tearing out at its end bolts still under its own force
  > (said NOT ON THE SAFE SIDE) → Recommended: next, the member check
  > given the force followed through at that end (a core change the code
  > plugins' member check reads: asked first).
  **2. The base member's end bolts as the gusset's holding bolts**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-base-members-end-bolts-as-the-gussets-holding-bolts-l14),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-22-joint-layout-the-base-members-end-bolts-as-the-gussets-holding-bolts-l14);
  **structure file version 24**, a plate's `held_by`): where nothing runs
  through the joint, a member left by hand only because its bolts join
  nothing, with a flat plate of the plan on its own flange, is bolted onto
  that plate and holds it (the plate's own provisional bolts onto it, where
  planned, become its end bolts; else its own as drawn), applied as a plan
  is written; the joint checks take it as the plate's holder. On the 78
  real towers (kept privately): bolts joining nothing 3 303 → 2 833 ends,
  121 plates held so, joints whole 35 940 → 35 964, ends 130 779 → 130 902, plates
  67 917 → 67 928, 108 joints better and 11 worse, a run again
  identical 78 of 78; most such joints keep other hand details, and where the member's bolts as drawn run into steel near the
  work point it is put back (members left after the clash rounds 11 875 →
  12 260).
  > **Questions:** (3) The base member's own bolts as drawn used where the plate
  > has no provisional bolts of its own (they often run into steel near
  > the work point and are put back) → Recommended: keep; next, lay the
  > base member's end bolts out as the plate's (placed clear, pulled back
  > along it) where its own run into something. (4) Applied as a plan is
  > written, not while planning (measured: while planning 16 joints worse
  > on six towers, at writing none) → Recommended: keep. (5) Not where an
  > end left as it is bolts onto the base member directly (without that
  > condition: the same joints whole, 364 ends more instead of 123, 355
  > joints better and 11 worse, but 19 more joints that do not fit as given
  > — the base's bolts against that end's holes) → Recommended: keep (the
  > layout writes nothing that does not fit); next, the base's bolts placed
  > clear of such an end's.
  > **Decision (2026-11-22)**: question 2 **yes** ("you should check
  > the impact on the bolt on the other member to make it safe") — built
  > the same day (in active development, not approved yet;
  > [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-22-joint-checks-a-members-own-steel-and-its-plate-under-the-force-followed-through-l14s-question-2)):
  > the member's own steel at those end bolts (its tension capacity by the
  > code's plugin — the least over its ends of net section, block shear and
  > bolts — against the larger of its own force and the resultant) and a
  > plate's own checks under them (the larger of the two, along the
  > member's line) now under the force followed through; no plugin
  > interface changed; the NOT ON THE SAFE SIDE row gone where covered;
  > still said: no tension capacity from the plugin (NOT CHECKED), the
  > plate's sections under a resultant turned more than 15° off the
  > member's line (NOT ON THE SAFE SIDE on the row). On the 72 private
  > towers with loads (one vertical case): 414 such rows now checked
  > (usage median 0.12, at most 0.47), 28 plate rows up (the largest
  > +0.10), none newly failing. Questions 1, 3 to 6 not answered
  > explicitly: kept as built and recommended.
- [x] L15. **A plate between a built-up member's angles** (L14's item 3 —
  J6's rest; L13's question 4). **Built 2026-11-22, in active development, not approved
  yet.**
  **1. The plate between the angles**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plate-between-a-built-up-members-angles-l15),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-22-joint-layout-a-plate-between-a-built-up-members-angles-l15);
  **structure file version 25**, a plate's `between`): an end whose leg
  lies flat on the back of a built-up member's angle facing another across
  a gap, its outstanding leg across it (L13's seat puts plan members
  there), goes onto a plate in the gap, as thick as the gap (the
  section's), where the gap is at least half the thickest leg on it; the
  ends on its far face pulled back clear of the other angle (the member's
  own steel across the gap now in their way); its own provisional bolts
  through the plate and both angles back to back (two shear planes in the
  joint checks), the plate grown along the member in the gap round them,
  checked clear; the joint details seat it on that back, in its plane; the
  clash check tests it against the member it lies between. Weighed: the
  plan without where it lays out more ends or as many on fewer plates —
  on a tie the plate between. On
  the 78 real towers (kept privately; with the bundled plugin), L14 main
  → with it: joints whole 35 964 → 37 059, ends 130 902 → 133 015, plates
  67 928 → 69 226, members left after the clash rounds 12 260 → 11 670,
  not fitting as given 50 → 50, a run again identical 78/78; joint by
  joint 1 490 better and 218 worse; 3 327 plates between the angles; their
  members' bolts' joint checks failing as often as the run's other
  plates' (5 % against 6.9 % of rows, one vertical case).
  > **Open questions:** (1) The plate between as thick as the gap (the section's,
  > fitted to its properties on imported sections: 3 to 15 mm, often
  > thinner than the legs on it), laid out where the gap is at least half
  > the thickest leg on it (the program's value) → Recommended: keep (the
  > joint checks check it as thick as it is); set the real gusset thickness
  > as the sections' gap where known. (2) On a tie the plate between kept
  > (concentric, its bolts through both angles; an approved order changed)
  > → Recommended: keep. (3) 218 joints worse (109 fewer ends: the plan with
  > the plate between taken back after writing, the joint then planned as
  > before L1 rather than as L14 made it; 109 more plates) → Recommended:
  > next, the run's guards tried in turn (without the plates between, then
  > as before L1) so that no joint ends worse than L14's. (4) Found: an end
  > naming nothing it bolts onto, on a built-up member, planned on the outer
  > face of the angle the joint details seat it on by its inner face →
  > Recommended: next, plan it on the face the joint details seat it on
  > where it lies across no gap.
- [x] L16. **The newest step never leaving a joint worse; the plan's face
  as drawn** (L15's questions 3 and 4 and its item 4). **Built 2026-11-22, in active development,
  not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-newest-step-never-leaving-a-joint-worse-the-plans-face-as-drawn-l16),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-22-joint-layout-the-newest-step-never-leaving-a-joint-worse-the-plans-face-as-drawn-l16);
  no format change). **1.** A base member holds no plate where an end
  left with no connection bolts onto it as the file written gives it (its
  `onto` there, else the joint's leg worked out: `Arrival::joint_leg`) —
  L15's item 4: not fitting as given 50 → 48. **2.** The turns (the half
  turns, L10's other faces) weighed on plans without the plates between
  (184 of L15's 218 worse joints had a member turned otherwise); the
  fallback without the plates between also where a joint lays out as many
  ends on more plates, planned as L14 planned it (its ends searched for
  other members to bolt onto, those names written only on the fallback),
  and the plan with the plates between taken again and kept where the
  fallback lays out less; the guard's measures worked out again at every
  planning. **3.** An end planned on the face the joint details seat it
  on (`joints::seat_face`, `LayoutSettings::seat_as_drawn`, on). On the 78
  real towers (kept privately; with the bundled plugin), L15 main → 1 and
  2 → 3: joints whole 37 059 → 37 031 → 37 100, ends 133 015 → 133 060 →
  133 075, plates 69 226 → 69 197 → 69 391, members left after the clash
  rounds 11 670 → 11 744 → 11 366, a run again identical 78/78; joint by
  joint against L14 main: 218 worse → 81 (better 1 490 → 1 517); 1 and 2
  against L15 185 better, 43 worse; 3 alone 227 better, 221 worse; the time
  per tower +2 % to +3 % (median 40.8/39.8 → 41.7/41.1 s). **4. Traced,
  not changed** (L15's question 6): a 60 mm leg's "22 mm from its heel and
  41 mm from its toe" — the heel distance its thickness, root and the nut
  (the program's clearance); the toe distance the bundled code plugin's
  ASCE 10-97 edge distance (4.5.1 Eq. 4.5-1, 4.5.3 Eq. 4.5-7, a sheared edge
  assumed) with the force per bolt, without an analysis, the bolt's own
  design shear capacity (4.3.2; an M20 bolt on a 5 mm flange of steel with
  f_u 490 MPa: 94 kN, end 46 mm, edge 41 mm). Item 5 (a level or bent
  plate across two horizontals) not built.
  > **Questions:** (1) The turns weighed without the plates between (the
  > newest step never changes a roll; 30 joints whole under L15 no longer,
  > 218 → 81 worse against L14) → Recommended: keep. (2) The remaining 81
  > worse against L14 (41 a member turned otherwise after writing, 42 where
  > nothing runs through) → Recommended: next, a turn refused after writing
  > (no joint of it laid out with it) tried as before the plates between
  > first; then look at the joints where nothing runs through with item 5.
  > (3) The face as drawn: plan and drawing now agree (227 better, 221
  > worse, +69 whole, members left after the clash rounds −378, ends an
  > inner face cannot take now left and said) → Recommended: keep (a plan
  > that the drawing does not follow is no sound layout); next, the ends on
  > a built-up member's inner face (most of the worse) — their half turn or
  > the plate between. (4) The force per bolt without an analysis for the
  > code's end and edge distances: ASCE 10-97 4.4 limits the force a bolt
  > passes into a part to 1.5 f_u d t (bearing), so 1.2 P/(f_u t) needs not
  > exceed 1.8 d — on that 60 mm leg the edge 41 → 32 mm (31 mm for its
  > rolled toe, Eq. 4.5-6), a band of 5.5 mm where there is none now →
  > Recommended: yes, the plugin's force basis without an analysis the
  > smaller of the bolt's shear capacity and its bearing in the part (a
  > code plugin change, the source cited; the joint checks still check the
  > bearing), and the toe of a rolled angle taken as a rolled edge.
  > (2026-11-24) → approved. **The force basis built 2026-11-24** (the
  > `asce10` plugin; built, in active development, not approved yet;
  > [decision](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-24-bolt-distances-asce-10-97s-force-per-bolt-without-an-analysis-capped-by-its-bearing-o44-l16-question-4)):
  > the smaller of the bolt's design shear capacity and 1.5 f_u d t,
  > the basis said; validation `joints-015` to `joints-017`. **The rolled
  > toe not built**: the edge is the core's choice
  > (`bolt_rules::basis`, sheared unless `rolled_edge = true`, the rule
  > decided 2026-11-03), sent to the plugin as `sheared-edge`; taking an
  > angle's toe as rolled is a core change → asked: a member's own leg
  > (no plate thickness given) of a rolled angle profile sent as a rolled
  > edge unless its connection says otherwise? Recommended: yes (the
  > profile is rolled; a flame-cut or sheared toe is then given as
  > `rolled_edge = false`).
  > **Decision (2026-11-25):** "Ok for plugin fixes": approved, to build.
  > **Built 2026-11-26** (built, in active development, not approved yet;
  > same decision): `ohl_structures_fe::bolt_rules::sheared_edge` — a
  > member's own leg of a rolled angle profile (single, double, star,
  > cross) a rolled edge unless its connection says `rolled_edge = false`,
  > a plate sheared as before; the bolt tools and the joint layout follow;
  > the joint checks' bolt groups send a member's toe given
  > `rolled_edge = false` as `member-sheared` (sheared; they took every
  > member's toe as rolled); validation `joints-022` to `joints-024`.
  > Measured on the private towers (kept privately): 325 336 member ends
  > now a rolled edge (1 344 without an angle profile still sheared); of
  > the 1 134 ends whose data give an edge distance, 718 were below the
  > sheared minimum and none is below the rolled one (all within the 1/16
  > in. band); no member capacity changes (no private connection says
  > `rolled_edge = false`); the joint layout not re-run.
  > (question, 2026-11-26) (5) Every angle of the section library is taken
  > as hot-rolled (the library does not say how a profile is made) →
  > Recommended: an optional `rolled = false` on a library section (a
  > cold-formed or cut angle) next, so that a whole profile is not left to
  > each connection.
- [x] L17. **One plate in one gap; a turn refused after writing tried as
  before the plates between** (L16's questions 2 and 3). **Built 2026-11-23, in active development,
  not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#one-plate-in-one-gap-a-turn-tried-as-before-the-plates-between-l17),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-23-joint-layout-one-plate-in-one-gap-a-turn-tried-as-before-the-plates-between-l17);
  no format change). **1. Traced**: most joints worse than before the
  plates between that are not where L16 made plan and drawing agree came
  from **two plates between in one gap** — two ends across a built-up
  member's gap from either side (mirror-image redundants), or on the two
  pieces of a member one part through the joint, each given a plate in the
  one gap (L15 keyed a plate by the back it lies on): the clash check after
  writing found the plates in each other, the joint was taken back and fell
  back. Now the ends across one gap **share its plate**, each on its own
  face (the plan's plane the gap's own; the joint details seat each end on
  the face its outstanding leg looks out of, as before). And a turn refused
  after writing (its member laid out at none of its joints) is first tried
  with its joints that were planned onto a plate between planned without
  them (the turns are weighed so since L16), each member once. On the 78
  real towers (kept privately; with the bundled plugin), L16 main → L17:
  joints whole 37 100 → 37 315, ends 133 075 → 133 265, plates 69 391 →
  69 295, members left after the clash rounds 11 366 → 11 179, not fitting
  48 / 11 538 → 48 / 11 537, a run again identical 78/78; joint by joint
  273 better and 47 worse (whole gained 217, lost 2); against L14 main
  1 761 better and 321 worse (L16: 1 744 and 301). Of the 47 worse, 26
  have a member turned otherwise: its one roll now lays it out at a built-up
  joint on the shared plate (that joint whole) and no longer onto a bent
  plate at its other joint (as many of its ends, one joint each way); 21 lay
  out as many ends on two plates where L16 had one. The time per tower
  (six towers, two at a time, back to back, twice) unchanged within the
  scatter: median 90.7 and 78.7 s → 77.9 and 83.2 s (the computer busier
  than for L16's 41 s). **2. Tried, not kept**: the ends on the inner face of a built-up
  member's angle that run towards its other leg (574 left; 981 more on
  single angles where the bent plate round the other leg finds no room for
  its own bolts — the code plugin's edge distance, L16's question 4) — the
  half turn onto a plate between weighed with the plates between: 10 joints
  better, 17 worse, 4 whole lost on 70 towers; not built. **3. Not built**
  (time): a level or bent plate across two horizontals (the plan and hip
  ends left: about 6 700 lying off their host's flange with no roll laying
  them flat, about 3 200 with their axis out of its face).
  > **Open questions:** (1) One plate between in one gap, its ends on its two faces
  > (whole +215, 273 better, 47 worse — 26 of them a member's one roll
  > now serving its other joint) → Recommended: keep. (2) The joints still
  > worse than before the plates between (321 against L14 main): mostly
  > where L16 made plan and drawing agree (built-up members' angles whose
  > inner face a bolt or a plate cannot take as drawn) and members' one
  > roll serving one joint or the other → Recommended: accept as the sound
  > layout (the L14 result there was planned on another face than drawn);
  > next, the joint checks' view of those joints by hand. (3) The ends on a
  > built-up member's inner face: the half turn onto the plate between made
  > more joints worse than better → Recommended: next, a bent plate round
  > the angle's other leg on a built-up member (the leg's outer face free in
  > two angles back to back) — the joint details to draw it first. (4) The
  > 981 single-angle ends whose bent plate finds no room for its own bolts
  > wait for L16's question 4 (the edge distance) → Recommended: answer
  > L16's question 4 first. (5) A level plate across two horizontals for
  > the plan and hip members → Recommended: next, as its own step (a plate
  > on two members, a format field).
- [x] L18. **Lay out by planes first: rolls from the joints' planes**
  (asked 2026-11-22: "the axes of the incoming members into a joint
  define planes together and we should have the parts rotated accordingly
  and then shifted and either bolted to each other when possible and if not
  with a new plate, and if there are multiple planes … then we should go
  from high to low"; approved the same day with four decisions — automatic
  on imported towers, proposals on designed ones; side by side with L11's
  turns; every joint a turn reaches checked). **Built 2026-11-23, in active
  development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#lay-out-by-planes-first-rolls-from-the-joints-planes-l18),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/joint-layout.md#leg-or-chord-turned-against-its-joints),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-23-joint-layout-lay-out-by-planes-first-rolls-from-the-joints-planes-l18);
  no format change). **1. The planes of a joint** (`joint_planes`): each
  other end's axis and the host's span a plane through the host's axis;
  within 2° one plane; high to low (the biggest member, then force where
  given — none in the structure file —, then the number of ends); per plane
  the host's nearer flange, the turn laying it there, each end's angle out
  of it. **2. Orient angles v2** (`plane_rolls`, the default; the outline
  alone kept selectable): each leg's, then chord's, then face member's run
  in line turned as one (one roll per member) so that the most ends at all
  its joints lie within 2° of its flanges' planes, centred in the turns
  keeping them so, at most 22.5° from the outline's turn; residuals per end
  and joint reported. On the 78 real towers (kept privately; with the
  bundled plugin; L17 main reproduced exactly) the columns asked
  for, and v2 weighed (each run's turn kept only where every joint it
  reaches is laid out better):

  | | L17 main | v2 automatic | L11 proposals applied | both | v2 weighed |
  |---|---|---|---|---|---|
  | ends within 2° of the host's flange plane | 79.2 % | 81.0 % | 80.8 % | 81.5 % | 80.0 % |
  | joints whole | 37 315 | 38 042 | 38 046 | 38 317 | 37 882 |
  | member ends laid out | 133 265 | 135 259 | 134 466 | 135 912 | 135 444 |
  | plates | 69 295 | 69 840 | 68 392 | 69 172 | 69 927 |
  | members left after the clash rounds | 11 179 | 11 670 | 11 268 | 11 919 | 11 273 |
  | not fitting as given | 48 | 46 | 48 | 46 | 48 |
  | joints better / worse than L17 | — | 3 461 / 2 400 | 2 776 / 1 414 | 4 450 / 2 593 | 1 935 / 293 |

  Of v2's 2 400 worse joints 2 365 have a member turned otherwise (a turn
  helping one joint of a run, costing another). Gains where ends lie a few
  degrees out (a body's member running on with plan members: whole 255 →
  692 of 1 281; an arm's chord with bracing: 107 → 300 of 747); found: a
  built-up leg with bracing in plane loses whole joints with every unweighed
  turn (413 → 338 of 560; weighed 411). The bound: each joint's host turned
  on its own lays 82.5 → 87 % of one tower's ends within 2° — most ends out
  of plane are so by the geometry, not by a roll. The time per tower (six towers, back to back, twice):
  Orient angles 0.3 → 2.0 s, the layout after it median 71.3 / 80.0 → 79.2 /
  81.8 s; a run again identical on 16 of 16 towers run again (every sixth and the first four).
  **3. Plane by plane, high to low**: the plan already works plane by plane
  (directly where every bolt lands, else one plate shared by the plane);
  a rank's planes from the biggest member down measured worse on six
  towers (whole −4 / −15, more plates): `planes_high_to_low`, off. Not
  built: the special passes as one general procedure, forces (none in the
  file). **4. Side by side**: Lay out joints lists the plane turns of the
  leg's and chord's runs beside L11's, each its own tick (ticked by default
  where the roll is the program's), each with its effect at every joint its
  members reach; Solve the clashes offers both, each solution laid out at
  every joint the turned members reach and refused where those are left
  worse; Lay out joints ticks a plane turn of a program roll by default only
  where every joint it reaches is laid out better.
  > **Open questions:** (1) Orient angles from the joints' planes as the default on
  > imports (unweighed: +727 whole, +1 994 ends, but 2 400 joints worse)
  > → Recommended: next, weigh it in the run — each automatic run's turn
  > kept only where every joint it reaches is laid out better (measured
  > +567 whole, +2 179 ends, 1 935 better and 293 worse; a layout run more);
  > until then keep v2 as built. (2) L11's proposals applied lay out as many
  > joints whole with 903 fewer plates; both together the most (+1 002
  > whole) → Recommended: keep both offered side by side; next, measure
  > both weighed (v2, then L11's, each kept where it helps). (3) Step 3: a
  > joint's planes high to low by size measured worse (−4 / −15 whole on six
  > towers) → Recommended: keep off; the plan already works plane by plane,
  > and what is left out of plane is mostly plan and hip members between a
  > host's flanges — next, L17's question 5 (a level plate across two
  > horizontals). (4) Forces: the structure file stores no analysis forces,
  > so planes are ordered by size → Recommended: no change until analysis
  > results are kept with a structure (a format decision). (5) "Imported"
  > read from the file's record (a roll set by Orient angles or the layout,
  > or none, is the program's; else the designer's) — no new flag →
  > Recommended: keep (no format change). (6) Face members turned from their
  > planes too, after legs and chords (+60 against +31 whole on six towers)
  > → Recommended: keep, with (1)'s weighing.
- [x] L19. **Turns weighed over every joint they reach** (L18's questions
  1 and 2; the rule decided 2026-11-22, "when turning a member both
  sides should be reverified"). **Built 2026-11-23, in active development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#turns-weighed-over-every-joint-they-reach-l19),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/joint-layout.md#orient-angles),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-23-joint-layout-turns-weighed-over-every-joint-they-reach-l19);
  the layout record's `plane_turns`, no version change). **1. Weighed
  automatic turns**: Orient angles lists each run it turns from the
  joints' planes (roll before and with); the next layout run weighs them —
  every turn taken back (the base), then the legs' and chords' runs, then
  the face members', each kept only where every joint its members reach is
  laid out no worse and one better, and where no joint elsewhere laid out
  worse meets a member the layout turned otherwise beside it (a bracing's
  one roll turned for its end at the turned member); laid out again with
  only the turns kept until they all still help. A turn refused: its roll
  back, said, offered in Lay out joints; a turn weighed only by a run
  laying out every joint it reaches; Lay out joints weighs once per
  preview on the whole tower. On the 78 private towers (the bundled
  plugin; L17 main and L18 main reproduced exactly):

  | | L17 main | L18 main (unweighed) | weighed | its base |
  |---|---|---|---|---|
  | joints whole | 37 315 | 38 042 | 37 796 | 37 434 |
  | member ends laid out | 133 265 | 135 259 | 135 194 | 133 610 |
  | plates | 69 295 | 69 840 | 69 763 | 69 211 |
  | members left after the clash rounds | 11 179 | 11 670 | 11 179 | 11 177 |
  | not fitting as given | 48 | 46 | 46 | 48 |
  | joints better / worse than L17 | — | 3 461 / 2 400 | 1 679 / 122 | 225 / 80 |
  | joints better / worse than L18 | | — | 2 391 / 1 946 | |

  | every third tower (26) | L17 main | L18 main | weighed | both weighed (L11's turns too) |
  |---|---|---|---|---|
  | joints whole | 12 161 | 12 382 | 12 304 | 12 342 |
  | member ends laid out | 42 967 | 43 587 | 43 572 | 43 797 |
  | plates | 22 232 | 22 409 | 22 368 | 22 314 |
  | joints better / worse than L17 | — | 1 083 / 768 | 539 / 43 | 828 / 90 |

  Weighed keeps 66 % of the joints whole the turns gained and 97 % of the
  ends; of its 122 joints worse than L17, 44 are worse than its base (no
  turn reaches them, no member turned otherwise meets them), the rest where
  the base differs from L17 (pieces confirmed one part after the turns;
  runs one part with a piece not listed, left as written). Kept: 18 of 156
  legs' runs, 462 of 1 938 chords', 684 of 18 519 face members'. Groups: a
  body's member running on with plan members a few degrees out whole 255
  → 692 (L18) → 406 of 1 281; the unweighed turns' losses gone (a built-up
  leg with bracing in plane 413 → 338 → 411 of 560). A run again identical
  8 of 8. The time per tower (six towers, twice, load 2.6–7.6): the layout
  after Orient angles median 45.0 / 70.9 s unweighed, 265.7 / 335.3 s
  weighed (about five and a half layouts), 426.7 / 433.9 s both weighed —
  once per imported tower. **2. Not built** (time): a level or bent plate
  across two horizontals (L17's question 5) — counted: 6 793 plan and hip
  ends off their host's flange with no roll laying them flat, 5 092 of them
  where two other horizontals (or one and a leg) meet; 3 282 with their
  axis out of the host's face.
  **3. Plates with several bends and welded assemblies of several plates**
  (**Decision (2026-11-23)**, asked about them: "go ahead to improve").
  **3a. Measured** (the weighed column, all 78 private towers; the reason
  the layout gives for each member end it leaves — an upper bound: every
  such end taken as laid out, nothing checked yet): 6 780 ends refused
  because a plate welded in their own plane would have their outstanding
  leg stand on the flat plate (it points into the flange: a flap in their
  plane does not free it — the member would need half a turn, which its
  other end refuses, or a stand-off holding the flap clear; up to 1 062
  joints whole); 5 674 because that plate would put their axis farther out
  of the flange than one plate's thickness (the rule keeping the line of
  action within what the analysis takes; 5 065 of them within 40 mm, 1 806
  with their leg at most 15° off the flange, where a joggle — two bends —
  could bring the axis back; up to 656 joints whole); 7 266 on
  a flange's inner face running towards the other leg (a plate wrapping
  the leg; up to 1 525 joints whole); 9 961 whose axis runs out of the
  host's face (up to 2 305 joints whole); the first three kinds together:
  up to 5 130 joints whole. Plan and hip ends among them: 2 889, 2 270,
  1 490 and 2 656. The format: a chain of bends (a flat bent from a bent
  flat) reads as one part of its flats, each bend on the flat naming it,
  drawn flat by flat, weighed from the developed area and checked bend by
  bend (tested on an invented joint); a welded assembly is every plate
  joined by `welded_to`, any number. **3b. Not built**: what was measured
  does not support the two forms as asked — a flap in the member's plane
  does not free an outstanding leg pointing into the flange, and a joggle
  does not take out a tilt (most of the second kind are more than 15° off)
  — so nothing was built on a guess (the open question below).
  > **Questions:** (1) The automatic turns weighed in the run (the rule
  > decided): 66 % of the joints whole and 97 % of the ends the unweighed
  > turns gained, 122 joints worse than L17 instead of 2 400 — at the cost of
  > the layout run laid out about five and a half times (once, after
  > Orient angles) → Recommended: keep as the default; the time is paid
  > once per imported tower. (2) Both weighed (L11's turns as a stage
  > between legs and chords and face members): the most member ends on
  > fewer plates, 90 worse than L17 → Recommended: keep L11's turns
  > proposals (never automatic, as decided); next, offer "weigh the
  > leg-rotation check's turns too" as a tick in Lay out joints with this
  > measured effect. (3) The guard past the turned members (a joint
  > elsewhere worse where a member the layout turned otherwise beside it
  > meets) and a joint's wholeness in the guard → Recommended: keep (44
  > joints worse than the base remain, where nothing turned meets them).
  > (4) The base differs from L17 (80 worse, 225 better): pieces in line
  > confirmed one part after Orient angles average their rolls with the
  > turns in → Recommended: next, Orient angles' runs joined as one-part
  > proposals join pieces (in line within 1°, rolls within 2°), so that a
  > chain and its run share one turn. (5) The time (a layout run about
  > five and a half times) → Recommended: accept (quality before speed);
  > next, if it matters, weigh a stage's turns on the joints they reach and
  > one ring around (measured equal to the whole first). (6) A level plate
  > across two horizontals (L17's question 5) not built: up to 5 092 plan
  > and hip ends where two horizontals or one and a leg meet → Recommended:
  > next as its own step: a plate held by two members (a format field,
  > `[plate.also_bolts]`, version 26), drawn, clash-checked, its holding
  > bolts on both members checked as holding bolts (L14's force path),
  > weighed per joint. (7) Plates with several bends and welded assemblies
  > (item 3): the format already carries them (a chain of bends tested);
  > the ends they could take are many (up to 5 130 joints whole) but the
  > largest kind, an outstanding leg pointing into the flange (6 780 ends),
  > is not freed by a flap in the member's plane, and a joggle helps only
  > the ends at most 15° off (1 806) → Recommended: next, (a) the axis
  > offset of a plate in the member's own plane taken into the analysis
  > (the estimated eccentricities, O45) instead of refusing it beyond a
  > plate's thickness — most of the 5 674, the plate already drawn and
  > checked; (b) the joggle for the ends at most 15° off; (c) the
  > outstanding leg into the flange: a stand-off (a welded assembly of
  > three parts) or a half turn — awaiting a decision; each weighed per
  > joint with the fabrication order direct → one plate → one bend →
  > several bends → welded (fewer parts, no weld to inspect, first).
  > **Decision (2026-11-24): approved** (every recommendation; 7c
  > answered: *"probably a half turn if possible then other options"*,
  > and added the same day: *"maybe a 90 degrees turn might be better so
  > you could also consider it"* — for an end whose outstanding leg points
  > into the flange both a half turn and a quarter turn tried, weighed
  > over every joint the member reaches, the better kept; a stand-off
  > later, where neither works; L23's question 6, L25).
- [x] L20. **A level plate across two horizontals; the welded plate's axis
  offset carried into the analysis** (L19's questions 6 and 7a, and
  the decision "go ahead to improve" of 2026-11-23 for plates with several
  bends and welded assemblies). **Built 2026-11-24, in active development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-level-plate-across-two-horizontals-l20),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/joint-layout.md#lay-out-joints),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-24-joint-layout-a-level-plate-across-two-horizontals-l20),
  [theory, item 2](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-welded-plates-axis-offset-carried-into-the-analysis-l20-item-2);
  structure file version 26: a plate's `[plate.also_bolts]`). **1. The
  level plate** (`LayoutSettings::level_plates`, on): a level plan or hip
  end lying on no flange of what it bolts onto, where two other level
  single angles ending at the joint (not in line) have their level legs'
  outer faces in one plane with its axis (normals within 2°, faces within
  1 mm), is named onto the first where nothing else is named for it
  (weighed joint by joint as L13's names); the flat plate the plan lays there (held by its own
  provisional bolts onto the first, grown along it) gets its own
  provisional bolts onto the second where both holders' level legs are
  still in one plane as drawn (each moved as the plan moves it), placed as
  the first holder's are, the plate grown round them clear of what it
  would run into — one plate held by both, `[plate.also_bolts]`. Drawn as
  the second holder's end bolted onto the plate, the plate known to the
  clash check (both holders exempt: it lies on them), the after-writing
  checks alike for both holders' bolts; the joint checks take both as
  holding bolts, each holder's group carrying the other ends' forces whole
  (on the safe side), the ends riding on each holder's own end bolts
  (L14's path); NOT ON THE SAFE SIDE, said on the rows: a force the plate
  passes between its two holders. Measured: below (L20 docs).
  **2. The welded plate's axis offset into the analysis** (L19's question
  7a; `LayoutSettings::own_offset_analysed`, on; no format change): an end
  on a plate in its own plane welded to the flat plate whose axis that
  plate puts more than a plate's thickness farther out of the flange is
  laid out up to 40 mm (`OWN_OUT_MAX`, the program's value, measured), the
  offset recorded with the plate (the record's `axis_out=<mm>` mark); the
  estimated eccentricities (O45, an option at level 3, off by default,
  their rules kept) take it as the end's plate offset, whole and of either
  sign in its member's own check; without them, or at level 4, the run
  says NOT ON THE SAFE SIDE (how many such plates, the largest offset);
  weighed per joint (with and without, the better kept, a tie without); an
  end still left off its flange takes the plate case's upper bound at the
  larger of its leg's thickness and 40 mm. **3. Not built** (time): the
  joggle for ends at most 15° off (L19's question 7b); 7c (a stand-off or
  a half turn) awaits a decision.
  > **Questions:** (1) The level plate across two horizontals held by its own
  > bolts onto both (`[plate.also_bolts]`) → Recommended: keep (the usual
  > plan-bracing detail; nothing laid out before is changed where it does
  > not apply). (2) The force the plate passes between its two holders,
  > not counted (said NOT ON THE SAFE SIDE on its rows) → Recommended:
  > next, each holder's bolts also checked under the other holder's force
  > up to what the plate's bolts onto it carry. (3) A plate's own holding
  > bolts (`[plate.leg_bolts]` since L5o, `[plate.also_bolts]` now) are
  > placed clear by the plan but their heads and nuts are no pieces of the
  > clash check after writing → Recommended: add them (measured first, as
  > a change of results). (4) Two level legs a few millimetres apart as
  > drawn (a step: the members' gauge lines through the work point move
  > them differently) take no level plate → Recommended: a filler under
  > the lower one is usual practice — awaiting a decision (a new part).
  > (5) The welded plate's axis offset (item 2) is analysed only with the
  > estimated eccentricities, an option off by default, and not at level
  > 4 (said NOT ON THE SAFE SIDE) → Recommended: turn the option on by
  > default where the layout recorded such an offset; next, the offset at
  > level 4 too (the analysis's end offsets: a core change, asked first).
  > (6) 40 mm as the most such a plate may put the axis out → Recommended:
  > keep (measured; beyond, a hand detail as before).
  > **Decision (2026-11-24): approved** (every recommendation).
- [x] L21. **The force a level plate passes between its two holders; a
  plate's own holding bolts in the clash check** (L20's questions 2 and 3). **Built 2026-11-24, in
  active development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-groups.md#the-force-a-level-plate-passes-between-its-two-holders-l21),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-24-joint-checks-the-force-a-level-plate-passes-between-its-two-holders-l21);
  no format change, no plugin interface changed). **1. The force passed
  between the holders** (L20's question 2): each holder's holding bolts
  take the other ends' forces on the plate whole or none, each with and
  without the other holder's force (and the ends laid onto that holder;
  a holder running on as one part: each of its pieces), each bolt the
  larger over every such corner — a statically safe bound,
  no load path worked out (a bolt's force is linear in each share: its
  largest lies at a corner); each holder's own end bolts (L14), its own
  steel there, a plate's checks under them and a weld they reach take the
  other holder's force the same way. The NOT ON THE SAFE SIDE words on
  the level plate's rows are gone; assumed (said in the theory): a holder
  passes at most its whole force through the plate, a force circulating
  round the joint from its own deformation not counted. Measured (kept
  privately; one vertical case, the bundled plugin): the only level plate
  on 40 private towers laid out by L20 main — its two holding groups' largest bolt
  force 1.2 → 12.8 kN and 2.1 → 9.2 kN (usage 3 % → 27 %, 4 % → 20 %; the
  holders' bearing under them 2 % → 21 %, 4 % → 15 %; both holders run on
  through the joint as one part: each piece's force taken), every other
  row unchanged (that tower's 3 160 rows; 27 other towers, 91 687 rows,
  identical).
  **2. A plate's own holding bolts in the clash check** (L20's question 3;
  [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plates-own-holding-bolts-in-the-clash-check-l21-item-2)):
  `[plate.leg_bolts]` and `[plate.also_bolts]` heads, shanks and nuts are
  tested (`ClashPart::PlateBolt`; excused against their plate, their shank
  against the member they hold it onto, the bolts of ends onto that
  member); a clash is the plate's in the run's checks after writing (its
  members pulled back, then left as they were). Measured
  (kept privately): on L20 main's layouts of 32 private towers 2 418 new
  clashes at 978 of 29 312 joints (3.3 %), the ones traced real
  (another plate the same plan lays over a plate's bolts, a head in the
  angle's corner by a bolt of the holder's other flange); turned the
  other way the same bolts still clash (514 of 531). The guard's reaction
  on eight towers: joints whole 4 304 → 4 278, member ends 15 337 →
  15 233, plates 8 527 → 8 382 (70 joints better, 139 worse); 583 such
  clashes → 170 (with members left as they were, said);
  a run again identical (one tower).
  **3. Not built** (time): the 22 joints L20 item 2 left worse (member
  rolls weighed with the welded plates, as L19 weighs turns).
  > **Questions:** (1) The force a level plate passes between its two holders
  > taken by a statically safe bound — each holder's bolts under every
  > share from none to whole of the other holder's force (a run: each
  > piece's), the other ends' forces whole or none, the larger bolt by
  > bolt (L20's question 2) → Recommended: keep (no load path needed; a
  > usage can only grow; measured on the one private level plate: its
  > holding bolts 3 % → 27 % and 4 % → 20 %). (2) Assumed: a holder passes
  > at most its whole force through the plate (a force circulating round
  > the joint from its own deformation not counted, as everywhere a
  > group's force is shared elastically) → Recommended: accept (said in
  > the theory). (3) A plate's own holding bolts in the clash check (L20's
  > question 3): about 75 new clashes per tower, the ones traced real (another
  > plate the same plan lays over a plate's bolts, heads in the angle's
  > corner) → Recommended: keep them in the check and the run's guard
  > reacting (no clash with what it laid out left written; costs 0.7 %
  > of the member ends, 104 of 15 337, and 26 joints whole on eight
  > towers).
  > (4) The cause → Recommended: next, the plan
  > places a plate's own bolts clear of the plates and ends it lays out
  > itself (their outlines, heads, shanks with what stands out past the
  > nut, the holder's other flange's bolts in the corner), measured, so
  > that the guard rarely has to take ends back. (5) Clashes of those
  > bolts with members left for a hand detail stay said, not acted on (as
  > for every part) → Recommended: keep.
  > **Decision (2026-11-24): approved** (every recommendation).
- [x] L22. **A plate's own holding bolts placed clear of what the plan
  lays out** (L21's question 4). **Built 2026-11-24, in active development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plates-own-holding-bolts-placed-clear-of-what-the-plan-lays-out-l22),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-24-joint-layout-a-plates-own-holding-bolts-placed-clear-of-what-the-plan-lays-out-l22);
  no format change; `LayoutSettings::holds_clear`, on). At the end of
  each plan of a joint each plate's own holding bolts (L5o,
  `[plate.leg_bolts]`) are tested against everything the plan laid out
  there and what it leaves as drawn — the other plates and ends, their
  bolts' heads and nuts (on the holder's other flange in the angle's
  corner too), the other plates' own holding bolts —, drawn as the joint
  details draw them (the head behind the flange, the nut and the shank
  beyond over the plate; the square round the corner circle, on the safe
  side) and excused as the clash check excuses them; where one meets
  something the joint is planned again (at most twice, `HOLD_TRIES`) with
  that plate's bolts kept clear of everything in their slab (by the nut's
  corner radius and half the gap): along the holder, across its flange,
  fewer where no more fit (at least two), inside the plate within the
  edge and end distances the plan already keeps. The plan again kept only
  where fewer of those bolts meet something with as many ends, no more
  members left and as many plates held by their own bolts, else the first
  (as before). No place clear: placed as before, said in the plan's
  notes. Deterministic. Not yet kept clear (the check after writing tests
  them, as since L21): a level plate's bolts onto its second holder, a
  bent plate's flat's bolts, the plates L11 lays on both faces after the
  plan.
  Measured (kept privately; the eight private towers of L21, the same
  settings, L21 main as the base): joints whole 4 278 → 4 283, member
  ends 15 233 → 15 240, plates 8 382 → 8 406, plates' own holding ends
  written 2 552 → 2 599, a plate's own bolts in a clash after writing 170
  at 71 joints → 164 at 69; 18 joints better, 15 worse (within the run's
  spread of some tens of joints: the weighed turns follow every plan). A
  small step: the clashes left lie where no place inside the plate is
  clear (heads into another piece of the leg in line, often thicker; a
  plate of a member left as it was over the whole flange) or at plans the
  run does not finally write. Tried, measured, not kept: the plate grown
  along the holder round its bolts (12 joints of one kind with an end
  fewer after writing); a tighter octagon, the members in line against
  head and nut, the plate drawn round its own bolts for the planes after
  (no change on four towers).
  > **Questions:** (1) The plan's check of a plate's own holding bolts and the
  > joint planned again with them kept clear (`holds_clear`, on) →
  > Recommended: keep (never a plan with fewer ends, more members left or
  > fewer plates held; measured a little better, 47 more plates holding
  > themselves). (2) The clashes left (heads into another piece of the leg
  > in line, plates over the whole flange) → Recommended: next, the plan
  > tests its candidate bolts with the joint details' own clash check of
  > the joint as it would be written (the plan's geometry is close to, not
  > the same as, the drawing: plates seated off the flange, outlines grown
  > round bolts) — its time measured first. (3) The plate grown along its
  > holder round its own bolts → Recommended: not now (measured worse);
  > again with (2). (4) Members in line with the holder not tested by the
  > plan's check (the check after writing tests their heads and nuts) →
  > Recommended: keep until (2) (testing them changed nothing measured).
  > **Decision (2026-11-24): approved** (every recommendation; (2) and
  > (3) tried in L23, measured, not kept).
- [x] L23. **Three steps tried and measured, none kept; the joggle not
  built; the joint layout and plugins planned** (L22's questions 2 and 3,
  L21's item 3 and L19's question 7b, approved on
  2026-11-24). **Measured
  2026-11-25; no change to the program**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plates-own-holding-bolts-tested-by-the-clash-check-after-writing-tried-not-kept-l23),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-25-joint-layout-three-steps-measured-none-kept-l23)).
  Measured on four of the eight private towers of L21 and L22 (3 111
  joints; the same settings — without the code plugin's distances, see
  4.; L22 main as the base — main reproduced it exactly):

  | | joints whole | member ends | plates | a plate's own bolts in a clash after writing (joints) | plates' own holding ends | joints better / worse |
  |---|---|---|---|---|---|---|
  | L22 main | 2 093 | 7 103 | 3 756 | 78 (28) | 1 345 | — |
  | 1: planned again where the check after writing finds a plate's own bolt in a clash | 2 093 | 7 103 | 3 756 | 78 (28) | 1 351 | 0 / 0 |
  | 1 with the plate grown along its holder (L22's question 3) | 2 078 | 7 088 | 3 747 | 78 (28) | 1 321 | 12 / 15 |
  | 1 not for clashes with members left as they were, only the bolts moving | 2 090 | 7 100 | 3 759 | 87 (31) | 1 357 | 0 / 3 |
  | 2: the turns chosen without the far-out welded plates | 2 085 | 7 073 | 3 707 | 100 (34) | 1 354 | 24 / 28 |

  **1. A plate's own holding bolts tested by the joint details' clash
  check** (L22's question 2): testing each candidate inside the plan
  would cost a joint's whole detail per candidate (the run's check after
  writing costs about that per joint and round), so the run's own check
  after writing tested the plan's bolts, and the plan was told the parts
  they ran into (as drawn, the check's own pieces) and planned again first,
  before the plate's members were pulled back. No form lays out an end
  more; the first changes no joint (six more holding ends) at a run about
  1.8 times as long (under varying load); the plate grown along its
  holder again loses an end at L22's joint kind (15 worse); the stricter
  forms leave one joint kind on three towers an end short and nine more
  such clashes; the last form's time about +8 % against a run beside it.
  The clashes left are where no place inside the plate is clear (a head
  into another piece of the leg in line, a plate of a member left as it
  was over the whole flange): moving the bolts only moves the clash. Not
  kept. **2. The joints L20 item 2 left worse** (L21's item 3): the half
  and quarter turns and L10's other faces chosen on plans without L20 item
  2's welded plates (as without L15's plates between since L16), the
  joints planned with them afterwards where the rolls let them: worse
  (24 better, 28 worse, 30 ends and 49 plates fewer) — those plates gain
  mostly through turns (a member turned onto a welded plate lets the
  joint's other ends onto plates: one joint three ends with the turn,
  none without). Not kept. **3. The joggle** (L19's question 7b): not
  built — a straight leg tilted θ over the flange lies a plate's
  thickness above it at its lowest point and rises along its slope to its
  bolts, whatever the plate under it does; the welded plate already comes
  within the seam's room of that bound. On the eight private towers, of
  60 ends at most 15° off refused for their axis, 5 would come within a
  plate's thickness with no room at the seam at all (20 if their bolts
  also needed no edge distance from the bend — no plate allows that).
  **4. After the code plugins' bolt distances** (the ASCE 10-97 plugin's
  force per bolt capped by its bearing without an analysis, and the
  member checks' changes of the same day; the rolled toe not built by
  them), measured with the bundled plugin before and after (four private
  towers, 3 111 joints): plates held by their own bolts 1 126 → 1 209
  holding ends, "no place for 2" notes 1 000 → 1 010, level plates
  across two horizontals 0 → 0, joints whole 2 070 → 2 065, member ends
  7 028 → 7 025, plates 3 472 → 3 508 (24 joints better, 54 worse: 24
  with an end fewer, 30 as many ends on more plates), a plate's own bolts
  in a clash after writing 66 → 67. **Found on the way**: L21's, L22's and
  this step's other measurements ran without the code plugin's distances —
  the measuring setup's copy of the plugin had lost its WebAssembly file,
  so the layout took the structure's default minimums. The comparisons
  within each step hold (the same setup on both sides); with the plugin
  the same four towers lay out 2 070 joints whole instead of 2 093, 7 028
  ends instead of 7 103, on 3 472 plates instead of 3 756, 1 126 holding
  ends instead of 1 345 (202 joints better, 149 worse).
  **5. The joint layout and plugins**: the plan below (L24), approved
  on 2026-11-24.
  > **Questions:** (1) A plate's own bolts tested by the check after writing:
  > no end gained in any form, one joint kind worse in the stricter ones →
  > Recommended: drop it; where no place inside the plate is clear, next
  > hold the plate by the member's own end bolts where they reach it (L14)
  > or leave it for a hand detail, said as now. (2) The plate grown along
  > its holder (measured worse twice, L22 and L23) → Recommended: drop it.
  > (3) The joints L20 item 2 leaves worse (22 on four private towers in
  > L20): the turns chosen without its plates lose more than they save → Recommended: next, each turn the welded plates change decided
  > with and without them, the one with them kept only where every joint
  > its member reaches is laid out no worse and one better (L19's rule;
  > a layout run more per tower); until then keep L20 item 2 as it is.
  > (4) The measurements without the code plugin's distances (L21–L23,
  > found in L23) → Recommended: L24 and later measured with the bundled
  > plugin (the setup checked to load it before each run); L21's and
  > L22's decisions stand (each compared both sides alike). (5) The
  > joggle → Recommended: drop it (it cannot bring the axis back);
  > instead, as the fabrication order puts one bend before a weld, let a
  > plate bent once carry its axis offset into the analysis up to 40 mm as
  > the welded plate does (L20 item 2) — measured first. (6) The half or
  > quarter turn for an outstanding leg into the flange (the decision
  > on 7c) → planned as L25, below.
  > **Decision (2026-11-25):** "use recommendations for l23 to l25" — every
  > recommendation above taken.
- [x] L24. **The joint layout and plugins: a detailing practice as data,
  the core the validator** (an idea of 2026-11-24, after L22; the
  plan written in L23; **approved on 2026-11-24**: *"For the
  joint in plugin go with what you said"* — step 1 next, as its own step
  after L23; step 2 later, once the layout settles). Step 1 built (below).
  **Why not the whole layout in a plugin.** (a) Speed: a tower has
  thousands of joints, and a layout run plans each several times (the
  searched orders, L5's, L11's, L15's, L20's plans with and without, the
  clash rounds, L22's plans again) and lays the tower out about five and a
  half times when it weighs the turns (L19) — a plugin call costs a
  sandboxed call with its records copied in and out, and a user plugin
  has 5 s per call by default (the bundled codes 120 s); (b) one source of
  truth: what the layout plans must be what Joint details draws, clash
  checks and checks — the same geometry code (plates seated off the
  flange, outlines grown round bolts, the bolts' heads and nuts), which a
  plugin would have to copy and keep in step; (c) safety: the checks that
  make a layout safe (clashes, edge and end distances against the steel as
  written, holes overlapping, the bolts' groups, the bend check, the
  NOT ON THE SAFE SIDE words) stay in the core, whatever proposes the
  detail; (d) the layout still changes with every step (L1–L23): an
  interface fixed now would freeze it too early.
  **Step 1 (next, L24): a detailing practice preset as data.** What a
  fabricator or utility does differently is mostly a choice among what the
  layout already does, and its limits: a preset (a table of values, no
  code) that the layout reads — the fabrication order (direct → one plate
  → one bend → several bends → welded, today fixed in the code), the face
  preferences (an end on the outer or inner face of a leg's flange; L10's
  other face allowed or not), the shift and pull-back limits (today the
  settings' starting values), the flatness within which an end counts as
  flat (2°, `FLAT_OFF`), the plate shapes and thickness rules (the
  thickest leg on it, a least thickness, steps of thickness, short plates
  allowed, a plate grown along its holder), bent plates (the inside
  radius in thicknesses, `BEND_RADIUS_RATIO`; the largest bend,
  `BEND_SMALL_MAX`; bends allowed or not), welded plates allowed or not and
  the largest axis offset they may make (`OWN_OUT_MAX`), and the bolt
  patterns (the gauge lines, the least pitch and end distance, the
  provisional bolt). Supplied by a **code plugin** (a new optional export
  answering the preset for its code, as it answers the minimum bolt
  distances today) or by the **project's file** (a preset written with the
  structure, chosen in Lay out joints), the user's values winning; the
  core stays the validator — every value is a choice inside what the core
  checks, never a way round a check (a preset can ask for a smaller gap
  only down to the clash check's tolerance, never for a bolt nearer an
  edge than the code allows).
  **Step 2 (later): a "propose a joint" hook.** For the joints the
  built-in layout leaves for a hand detail only (some per cent of a
  tower's joints): the plugin is given the joint as the layout sees it
  (its members, their legs and bolts, what is fixed) and answers
  candidate details (ends onto members or plates, plates, bolts); each
  candidate is written, drawn, clash-checked and checked by the core
  exactly as a layout's plan, weighed per joint as the layout's own steps
  (kept only where it lays out more ends, or as many on fewer plates, and
  no joint worse), and marked as the plugin's in the record. Called once
  per joint left, not inside the layout's search.
  > **Approved 2026-11-24** (the open design questions of step 1,
  > each with the recommendation after the arrow): (1) Where a preset
  > lives → Recommended: a table `[layout_practice]` in the structure file
  > (a format version step, older files read as today's defaults) and the
  > same table answered by a code plugin's optional export
  > `layout-practice` (additive, a plugin without it as today); the
  > structure's own table wins over the plugin's, value by value.
  > (2) Which values in the first preset → Recommended: those already
  > settings or the program's constants listed above (no new behaviour,
  > only made choosable), each with its present value as the default, so
  > that a preset with nothing in it lays out exactly as today (tested on
  > the private towers: identical files). (3) The fabrication order as
  > data → Recommended: an ordered list of the five forms, each allowed or
  > not; the layout's weighing keeps its rule (more ends, or as many on
  > fewer plates) and uses the order only on ties, as today. (4) Limits a
  > preset may not pass → Recommended: the core's checks are not settings
  > of the preset (the clash check, the code's distances, holes
  > overlapping, the bend check, the NOT ON THE SAFE SIDE words); a value
  > beyond what the core can check is refused with the reason, in Lay out
  > joints and in the run's notes. (5) Presets per member class or per
  > joint kind → Recommended: per member class first (as the connection
  > presets are), per joint kind later if asked. (6) Shown to the user →
  > Recommended: Lay out joints shows the preset in force (its source:
  > the file, the plugin, the defaults) and each value's effect measured
  > as for the other settings (the rule decided: every setting explains
  > its effect and its time).
  **Step 1 built 2026-11-25, in active development, not approved yet —
  the six design questions above built as recommended, awaiting
  confirmation**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-detailing-practice-l24),
  [plugins](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/plugins.md#detailing-practice),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-25-joint-layout-a-detailing-practice-as-data-o44-l24);
  `ohl_structure_link::practice`). (1) `[layout_practice]` in the
  structure file (structure file version 27, written only when present)
  over a code plugin's optional `layout-practice` export (additive to
  interface 0.3), value by value, over the default; a run records the
  plugin's answer in the layout record, the follow and the estimated
  eccentricities lay the file's table over it. (2) Only today's values,
  each defaulting to its present value: **an empty preset lays out as
  today** — proved by tests (the engine's settings equal with the default
  applied, also with switches off; an invented K-brace laid out to the
  same plans, file and estimated eccentricities, its diagonal flat, 10°
  and 30° off; every existing layout test unchanged); not yet on the
  private towers. (3) The fabrication order: the five forms, each once,
  each allowed or not; the order decides only ties (today a plate bent by
  a few degrees against one welded in the member's own plane). (4) Every
  value range-checked; refused with the reason and whose table, in Lay
  out joints and in the run's notes, the default then used; the core's
  checks are no values. (5) Per member class: the picked bolt's pattern
  (`[layout_practice.classes.<class>.bolts]`); other values per class
  refused for now. (6) Lay out joints shows, below its preview, the
  practice in force, its source, and each value's source and effect —
  not yet each value's effect measured.
  **Inventory** of the preferences the layout code hard-coded — **now in
  the practice**: the forms made (`bent_plates`, `small_bends`,
  `bend_facing`, `bend_back`: "bend"; step 4's welded plate in its own
  plane, `rooms_for`, and the corner plates welded together, `welded`:
  "welded"; the bent-or-welded tie, `weld_before_bend`); the face
  preferences (`face_pattern`, `other_face`, `both_faces`);
  `GAP_START`, `PULL_BACK_START`, `SHIFT_LIMIT_START` (the window's
  starting values); `FLAT_OFF` where the planner decides an end lies flat
  (`plan_joint_searched`, `plan_avoiding`, `own_geometry`'s guards,
  `turned_end`, the run's whole roll and L3b's turns); `BEND_SMALL_MAX`;
  `OWN_OUT_MAX`; `BEND_RADIUS_RATIO`; `BETWEEN_LEAST`; `short_plates`;
  the picked bolt's "two in one line" (per class too). **Kept in code**
  (not preferences, or not yet): the search bounds and rounds
  (`NODE_LIMIT` 400, `PLATE_TRIES`, `HOLD_TRIES`, `CUT_TRIES`,
  `CLASH_ROUNDS`, `PULLS`, `ONTO_TRIES`, `AS_DRAWN_PASSES`, `FACE_ROUNDS`,
  `CHORD_ROUNDS`, `WEIGH_ROUNDS`, Solve the clashes' `FIX_TRIES`); the
  geometric tolerances (`CLASH_TOLERANCE` 1 mm; `FLAT_OFF` 2° in the joint
  details, the clash check, the joints' planes and groups, Orient angles,
  the level plates' in-plane tests and J9's roll tolerance;
  `HORIZONTAL_OFF` 5°, `NESTED_ANGLE_DEG` 5°, the in-line angles 5°/10°,
  `NEAR_PLANE_DEG` 16°, `PLANE_HOST_OFF` 10°, `TILT_MAX` 75°,
  `ROLL_WINDOW_DEG` 22.5°, the joint kinds' 2 mm and 0.1°, `OVER_HEEL`,
  `RESULTANT_TURN` 15°); the switches that make the plan agree with the
  check or are measurement options (`exact_plan`, `plate_on`,
  `seat_as_drawn`, `nothing_joined`, `partner_bolts`, `holds_clear`, …);
  the plate's thickness (as thick as the thickest leg on it — a least
  thickness and steps of thickness, in the plan's list, not yet); a plate
  grown along its holder (measured worse in L22); the plates' own holding
  bolts (two provisional, L5o, J2b, L15); the bolt patterns' least pitch
  and end distance (the structure's default minimums and the code's);
  the weld's throat; the class order (as decided) and the planes' order;
  direct bolting winning a tie (it has fewer plates: the weighing's rule).
  Tests: `practice_tests.rs` (the default, the value-by-value merge and
  each value's source, the forms and their order changing the layout as
  they say, a smaller offset limit, three bolts and four per class, every
  refusal, the run's notes, the record, the example plugin's practice
  through the real host) and `ohl-structure-tests/tests/detailing_practice.rs`.
  > **Questions:** (1) The six design questions built as recommended →
  > Recommended: confirm. (2) Each value's effect measured on the private
  > towers (question 6) is not done yet → Recommended: next, with the
  > bundled `asce10` built fresh and checked to load before each run
  > (L23's finding), one run per value changed. (3) The plate's thickness
  > rules (a least thickness, steps of thickness) and a plate grown along
  > its holder, in the plan's list, are not in the practice yet →
  > Recommended: next, the thickness rules as data with the same checks
  > (thicker only, never thinner than the thickest leg on it); the grown
  > plate after L22's question 2. (4) The window's own gap, pull-back and
  > shift may go beyond a practice's ranges (the shift up to 200 mm, as
  > before) → Recommended: keep them the user's choice per run, said in the
  > window where they exceed the practice's. (5) The practice is
  > read-only in the window (the file's table is written by hand) →
  > Recommended: a small editor following the tool-window pattern next.
  > (6) The flatness only stricter than 2° → Recommended: keep (a looser
  > one needs the joint details to follow; a forced fit no check takes).
  > (7) The bundled codes give no practice → Recommended: keep (a
  > practice is a shop's, not a code's).
  > **Decision (2026-11-25):** "use recommendations for l23 to l25" — every
  > recommendation above taken.
- [x] L25. **An outstanding leg pointing into the flange: a half or a
  quarter turn, weighed** (L19's question 7c; **Decision (2026-11-24):**
  *"probably a half turn if possible then other options"* and *"maybe a 90
  degrees turn might be better so you could also consider it"*). **Built
  2026-11-25, in active development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#an-outstanding-leg-pointing-into-the-flange-a-half-or-a-quarter-turn-weighed-l25),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/joint-layout.md#lay-out-joints),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-25-joint-layout-an-outstanding-leg-into-the-flange-a-half-or-quarter-turn-weighed-l25);
  the layout record's `flange_turns`, no version change; the two open
  questions below taken as recommended). After the run (and L19's
  weighing) every member left with an end whose outstanding leg points
  into the flange — not a leg or chord, not one part with another, a
  single angle, every joint it reaches laid out — is laid out turned by
  half a turn, by +90° and by −90° (`flange_turns`,
  `LayoutSettings::flange_half`, `flange_quarter`, on); a turn passes where
  every joint the member reaches is laid out no worse and one better after
  writing; the best passing turn (more member ends; on a tie the half turn)
  is laid out with the others chosen and weighed again with L19's guard
  past the turned members until all still pass. The quarter turn bolts the
  other leg (an unequal angle only where no leg is given: the plan's own
  bolts, gauges and edge distances for that leg; the member check
  unchanged — the short leg taken bolted without a leg given). Applied
  where the roll is the program's, recorded in the layout record
  (`flange_turns` rows: the roll before and with, half or quarter, the
  words; a run keeps that roll and does not weigh the member again);
  offered in Lay out joints where the roll is the designer's (a tick
  applies it); neither helping: left, its row saying so. Measured on the
  eight private towers (kept privately; the bundled ASCE 10-97 plugin built
  fresh and checked to load before each run, main before L25 the base,
  the same setup):

  | eight towers, 6 852 joints | base | half and quarter weighed |
  |---|---|---|
  | joints whole | 4 218 | 4 253 |
  | member ends laid out | 15 141 | 15 268 |
  | plates | 8 047 | 8 196 |
  | joints better / worse than the base | — | 124 / 0 |
  | ends left, outstanding leg into the flange | 460 | 335 |
  | members weighed; half kept; quarter kept (−90° / +90°) | — | 326; 83; 46 (29 / 17) |
  | passing alone, not together; neither helps | — | 23; 174 |

  Each turn alone on four of the towers (3 111 joints): joints whole
  2 065 → 2 072 (half only), 2 068 (quarter only), 2 072 (both); ends
  7 025 → 7 046, 7 052, 7 062; plates 3 508 → 3 536, 3 547, 3 565; joints
  better 23, 30, 38, worse 0 each; members turned 21, 39, 45 (21 half, 24
  quarter) of 103 weighed.
  The half turn wins about two in three of the members turned. Every
  member weighed is an equal-leg angle: the unequal angle's quarter turn
  is not measured on these towers (tested on an invented body). The
  weighing lays each tower out four or five more times (about as long
  again as L19's weighing; once per tower). Tested on invented
  structures: each such member weighed once and recorded, no joint worse
  than without, a run again identical; an offered turn applied by its
  tick and kept by later runs.
  > **Questions:** (1) Keep the weighed half and quarter turns on by default
  > (+35 joints whole, +127 ends, no joint worse, the layout about twice as
  > long once per tower) → Recommended: keep. (2) The 174 members where
  > neither turn helps (335 such ends left) → Recommended: next, the
  > stand-off (a welded assembly of three parts) as its own step,
  > measured the same way. (3) The 23 members whose turn passed alone but
  > not with the turns kept together (L19's guard) → Recommended: leave
  > them for now; later a second confirming pass weighing them one by
  > one, if it pays for its time. (4) The plates rise with the ends (+149
  > for +127): each end gained goes onto a plate; no joint lays out as
  > many ends on more plates (the guard) → Recommended: accept. (5) A
  > member weighed and left is not weighed again until its roll changes
  > (its `none` row) → Recommended: keep (the time); a "weigh again" in
  > Lay out joints later if asked.
  > **Decision (2026-11-25):** "use recommendations for l23 to l25" — every
  > recommendation above taken.
  **The plan, as it stood**: Today a plate in the end's own plane is refused where the end's
  outstanding leg points into the flange (it would stand on the flat
  plate): 450 such ends on the eight private towers L21–L23 measure (29
  under 5°, 115 at 5°–10°, 95 at 10°–20°, 116 at 20°–45°, 95 at 45° or
  more). Built already, in part: the run's half turn (step 2b) and, for an
  equal-leg angle at most 20° off, the quarter turn (L3b), each kept for a
  member where more of its ends are planned laid out with it and its
  joints no worse in sum. **Planned**: for every member with such an end
  (not a leg or chord, not one part with another, its roll the
  program's on an imported tower), both a half turn and a quarter turn
  (either way; an equal-leg angle then bolts its other leg onto the
  flange; an unequal angle its other leg — wider or narrower, with its
  own bolts, gauges and edge distances, said on the proposal) laid out
  and weighed over every joint the member reaches as L19 weighs turns
  (each joint no worse, one better, after writing), the one laying out
  more ends kept (on a tie the half turn: the same leg bolted); on a
  designed tower proposed in Lay out joints, never applied silently; how
  often each wins reported. Where neither helps, the other options later
  (a stand-off: a welded assembly of three parts).
  > **Questions:** (1) Order → Recommended: L25 before L24 (it lays out
  > measured ends now; the preset only makes today's choices choosable).
  > (2) The quarter turn of an unequal angle (its other leg bolted: other
  > bolts and gauges, the member's own check unchanged as its section is)
  > → Recommended: allowed, said on the proposal with the leg it bolts.
  > **Taken as recommended, 2026-11-25** (L25 now; the quarter
  > turn of an unequal angle allowed, said with the leg it bolts).
- [x] L26. **A stand-off where neither turn helps: built, measured, not
  kept** (L25's question 2; **Decision (2026-11-24):** *"probably a half turn
  if possible then other options"*). **Measured 2026-11-25; taken out again, no change to the
  program**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-stand-off-where-neither-turn-helps-built-measured-not-kept-l26),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-25-joint-layout-a-stand-off-where-neither-turn-helps-built-measured-not-kept-l26)).
  **The form tried**: a welded assembly of three parts — the plane's flat
  plate on the flange, a web square to it in the plane of the member's axis
  (welded to the flat plate), a gusset in the member's own plane on the
  back of its leg bolted (welded on the web's top), the member hanging
  under it lifted so that its outstanding leg and bolts' heads clear the
  flat plate by the gap, pulled back so that the web stays on the flange;
  its axis offset at most 40 mm (L20's limit, for the estimated
  eccentricities); the web sized so that its root carries the member's
  gross section at yield (elastic, von Mises over its depth), up to three
  plates thick and 150 mm long; its own section per load case said NOT ON
  THE SAFE SIDE (no plugin export checks it) with what made it safe; weighed
  per member after L25's turns (every joint no worse, one better); off by
  default (a tick), the practice able to forbid it. **Measured** on seven
  of the eight private towers (5 794 joints; the base main — L25's result
  reproduced exactly on all eight —, the bundled ASCE 10-97 plugin built
  fresh and checked to load; the stand-offs weighed on each tower file the
  base laid out): **138 members weighed, none kept**, the 252 ends there
  left as before. Of the 144 ends tried: 82 (most 5°–20° off) at joints
  laid out no better with it (the plan without such plates kept), 45 (most
  20° off or more) with the web too low under a gusset coming down to the
  flat plate, 10 (nearly flat) needing a web over 150 mm even three plates
  thick, 4 with the axis over 40 mm out, 3 with the web past the heel. The
  eighth tower's run ended without a result (stopped before its first
  layout had ended; not traced). Found on the way: laying
  the base's file out again changed three towers (31 joints better, 6 with
  as many ends on one more plate — each tower's same two joints).
  > **Open questions:** (1) The stand-off measured and taken out (none kept on
  > seven towers) → Recommended: accept; the 174 members stay for a hand
  > detail (their L25 rows say so). (2) A lighter web needs a check per load
  > case of a plate's section in its own plane (a code plugin export, additive
  > to interface 0.3 — a change to what OpenOHL sends a plugin) →
  > Recommended: not now; only if stand-offs are wanted again, after the
  > crowded joints are traced. (3) Most ends tried lie in crowded joints
  > laid out no better either way (one traced: its members already run
  > into each other as drawn) → Recommended: next, *Solve the clashes* (L11)
  > on those joints before any new part. (4) A run again on the base's file
  > is not idempotent on three private towers (L16 found it so on 78 towers
  > before) → Recommended: trace it next (a run again should change
  > nothing). (5) The eighth tower not measured → Recommended: measure it
  > with the next joint-layout step's runs (the code is main's).
- [x] L27. **A run again on a laid-out file: traced, two causes fixed**
  (L26's question 4). **Built 2026-11-25, in active development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-run-again-on-a-laid-out-file-l27),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-25-joint-layout-a-run-again-on-a-laid-out-file-l27);
  no format change). L26's run again confirmed the pieces in line and
  leg splice places proposed again before laying out. **Found**: (a) the
  run's weighed turns bring more pieces within the 2° of one part (seven
  per tower), proposed and confirmed then — the user's input (D15), not
  the run; (b) **a defect in confirming**: a piece confirmed onto a part
  already one turned with its new partner alone, the part's other pieces
  kept their roll, so the part was silently two pieces again (the user's
  earlier confirmation undone; each piece then ending at the joint, on the
  safe side) and the joint between them laid out with one more plate —
  **fixed**: the chain takes in the parts already one, all get its mean
  roll (`in_line::confirm`); (c) in the run, the members L25's kept turns
  leave with an outstanding leg pointing into the flange were weighed
  only by a run again — **fixed**: weighed in further passes of the same
  run (`flange_turns`, at most three). Tested on an invented line in three
  pieces (structure-app integration test; fails without the fix). Measured
  on the eight private towers (6 852 joints, kept privately; the bundled
  ASCE 10-97 plugin built fresh and checked to load before every run):

  | | joints whole | member ends | plates | better / worse |
  |---|---|---|---|---|
  | base, first run (eight towers) | 4 253 | 15 268 | 8 196 | — |
  | a run again, nothing confirmed | 4 253 | 15 268 | 8 196 | 0 / 0 |
  | … and a run again on that | 4 253 | 15 268 | 8 196 | 0 / 0 |
  | three towers: confirmed again, run again, before the fix | 1 915 → 1 945 | 6 396 → 6 432 | 3 243 → 3 261 | 30 / 6 |
  | … with the fix | 1 915 → 1 921 | 6 396 → 6 393 | 3 243 → 3 222 | 30 / 18 |
  | … the part keeping its roll (tried, not kept) | 1 915 → 1 927 | 6 396 → 6 384 | 3 243 → 3 222 | 18 / 12 |

  The run alone is idempotent in its joints on all eight towers (the
  eighth, L26's question 5, measured so); its file differed on four towers
  by one or two `flange_turns` rows, the run again then as long as a
  weighing (4 000–5 250 s against 55–1 200 s); with the passes a run again
  on the result is the same file on all eight. The first run is unchanged
  by the fix to confirming (the files it lays out byte for byte the same).
  Also measured (L26's question 3, nothing changed): *Solve the clashes*
  (L11) on the 69 crowded joints of L26's 82 ends: a solution at 63, the
  clashes there 1 476 → 758, other problems 200 → 173, none more around;
  of the 16 solutions laying the joint out again, 15 lay one end more out;
  38 turn a member, 2 move an end (both marked); 78 s per joint.
  > **Open questions:** (1) The fix to confirming (a part confirmed before keeps
  > being one part; with it the joints of the pieces turned along change,
  > 30 / 18 against 30 / 6 where the part was silently undone) →
  > Recommended: keep — an earlier confirmation must not be undone
  > silently. (2) The pieces the run's turns bring within 2° of one part
  > are proposed only after the run (seven per tower) → Recommended: say
  > them in the run's notes after its turns ("n pieces in line now within
  > 2°: confirm in Lay out joints"), never confirm them silently. (3)
  > Joining two parts already one of other rolls turns laid-out pieces (up
  > to about 1° here) → Recommended: say it in the proposal (the pieces
  > turned and by how much) before confirming; a later step if wanted.
  > (4) *Solve the clashes* halves the clashes at the crowded joints (63 of
  > 69) → Recommended: next, a "solve every joint left with clashes" pass
  > after a run, each solution applied only with every joint around no
  > worse, measured on the eight towers. (5) L25's passes (at most three;
  > one more pass weighs one or two members on four of the eight towers,
  > none kept, the first run there longer by about that weighing, a run
  > again quicker by as much) → Recommended: keep.
- [x] L28. **The turns the far-out welded plates change, decided with and
  without them; a plate bent once carrying its axis offset** (L23's
  questions 3 and 5, the decision "use recommendations for l23 to l25" of
  2026-11-25). **Built
  2026-11-26, in active development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-turns-the-far-out-welded-plates-change-decided-with-and-without-them-l28),
  [theory, item 2](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plate-bent-once-carrying-its-axis-offset-l28-item-2),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/joint-layout.md#lay-out-joints),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-26-joint-layout-the-turns-the-far-out-welded-plates-change-l28);
  the layout record's `own_turns`, no version change). **1. The turns the
  welded plates change** (`own_turns`, `LayoutSettings::own_turns_weighed`,
  on): after the run (and L19's weighing) the tower is laid out once more
  with the run's half and quarter turns and L10's other faces chosen
  without L20 item 2's far-out welded plates (L23's variant,
  `turns_without_own`); each member whose roll that changes is decided over
  every joint it reaches after writing — the roll with the plates kept only
  where every such joint is laid out no worse and one better and no joint
  elsewhere is worse where a member turned otherwise meets (L19's rule),
  else the roll without them (a tie too, L20's tie rule), held by later
  runs; in passes (at most three) until a pass holds no roll, and with
  L25's turns in rounds (at most three) until L25 turns none; each member
  said in the notes (both rolls, the effect either way, which kept and why)
  and recorded (`own_turns`). Members one part with another are not decided
  (said). Tested on invented bodies: both kinds decided, each roll kept with
  the plates helping against the layout without them, a run again the same
  file (without the passes, and without the rounds once item 2 was on, a run
  again decided more — found by the tests, fixed). **2. A plate bent once
  carrying its axis offset** (`LayoutSettings::bent_offset_analysed`, on;
  measured first): a plate bent from the flat plate may put its member's axis
  up to 40 mm out of or nearer the flange, **only where no plate welded in
  its own plane fits**, the offset recorded (`axis_out`) and analysed as the
  welded plate's (estimated eccentricities; else NOT ON THE SAFE SIDE, said).
  Bent first (before the welded plate) it was tried and measured worse
  (five towers: 26 joints better, 18 worse; the bends took the welded
  plates' places), taken out, then measured ranked after the welded plate.
  Measured on the eight private towers (6 852 joints; kept privately; the
  base the run on L27's files without L28, every joint as L27's; the bundled
  ASCE 10-97 plugin built fresh and checked to load before every run; the
  machine loaded by other work):

  | | towers | joints whole | member ends | plates | better / worse |
  |---|---|---|---|---|---|
  | item 1 alone | 3 | 1 110 → 1 110 | 4 535 → 4 539 | 2 555 → 2 563 | 4 / 0 |
  | item 2 alone (as kept) | 8 | 4 253 → 4 266 | 15 268 → 15 316 | 8 196 → 8 308 | 49 / 14 |
  | both, as built | 7 | 3 618 → 3 627 | 13 135 → 13 177 | 7 110 → 7 193 | 72 / 21 |

  With both: 131 members decided on six towers (65 kept with the plates, 66
  without); 9 to 17 members per tower one part with another not decided; on
  one tower the third pass still held a roll (said: a run again may decide
  more there). Item 2 alone: 65 more bent plates, 49 more offsets recorded,
  7 fewer welded plates. Item 1 alone and the eighth tower of *both* were
  stopped by the runs' time limit under the machine's load (not measured).
  Each run lays the tower out two to six times more.
  > **Questions:** (1) The turns the welded plates change decided with and
  > without them, on by default (with item 2, against the base on seven
  > towers: 72 joints better, 21 worse, +42 ends; item 2 alone there 36 /
  > 12, +35 ends; item 1 alone on three towers 4 better, none worse) →
  > Recommended: keep. (2) Ties and mixed cases (better at one joint,
  > worse at another) go to the roll without the plates — the approved rule,
  > which gives up some joints the plates' roll laid out better → Recommended:
  > keep (no offset in the analysis for nothing; never silent: said per
  > member); if preferred fewer joints worse than before, the mixed
  > cases could keep the roll with the plates — measured as its own step.
  > (3) Members one part with another whose roll the plates change are not
  > decided (9 to 17 per tower: their rolls must stay alike) → Recommended:
  > next, decide a whole part at once (all its pieces one candidate), as L19
  > weighs a run. (4) The extra layouts on every run, a run again too (at
  > least one more; two to six on these towers) → Recommended: accept (the
  > welded plates' effect on the turns can only be seen by laying the tower
  > out both ways; never a coarser plan). (5) A plate bent once carrying its
  > offset where no welded plate fits, on by default (+48 member ends, +13
  > joints whole, 49 better, 14 worse on eight towers) → Recommended: keep.
  > (6) Its 14 joints worse (5 with 7 ends fewer, 9 with as many ends on
  > more plates; a few joint kinds on several towers) → Recommended: trace
  > those kinds next, before any new form. (7) The one tower where the
  > third pass still held a roll → Recommended: accept for now (said in the
  > notes); measure whether a fourth pass pays with the next step.
  > **Decision (2026-11-27): as recommended** ("Okay with
  > recommendations go ahead"; (3), (6) and (7) are L32, with the
  > pull-back searches to 5 mm:
  > [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-27-decisions-the-joint-layouts-l28-recommendations-the-pull-back-searches-to-5-mm)).
- [x] L32. **A whole part decided at once, item 2's worse joints traced, a
  fourth pass, the pull-back searches to 5 mm** (L28's questions 3, 6 and
  7, the decision "Okay with recommendations go ahead" and the pull-back
  suggestion made with it, 2026-11-27). **Built 2026-11-27, in active development, not
  approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-whole-part-decided-at-once-l32),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-27-joint-layout-a-whole-part-decided-at-once-item-2s-worse-joints-traced-a-fourth-pass-the-searches-to-5-mm-l32);
  no format change). **A. A whole part at once** (`own_turns`): members
  joined `continuous` (in the file or either layout) are one candidate, as
  L19 weighs a run — every joint any of them reaches, L28's rule, every
  member at its roll with the far-out plates or every member held at its
  roll without them, never apart; a row per member; said once per part
  (and where the run's rolls lie more than 2° apart along the part).
  **B. Item 2's worse joints traced**: a bracing half-turned for a far-out
  bent plate at its other joint (decided by L28 item 1 in the default run);
  a piece of a part half-turned alone (decided now by A); L1's guard
  planning a joint again as today, which then wrote fewer ends still
  (three → one) — **fixed**: `LayoutSettings::guard_taken_back` (on), such
  a fallback taken back to the plan before the guard. **C. A fourth pass**
  measured: one tower reaches it; it decides one member more, every joint
  the same, the run 7 % longer — kept at three. **D. The searches over the
  pull-back or shift range** (`LayoutSettings::range_search`): a bent
  plate's holding bolts slid, the shifts of L5, L11 and an end's concentric
  place, a millimetre at a time before; bisection (far end first, back to
  5 mm) and a plain 5 mm scan measured — **the 5 mm scan kept** as the
  default; each place taken is checked and fits; the ordinary cut stays
  exact. Measured on the eight private towers (6 852 joints; kept
  privately; the bundled ASCE 10-97 plugin built fresh and checked to load
  before every run; CPU time; L27's laid files laid out again):

  | | joints whole | member ends | plates | better / worse | CPU time |
  |---|---|---|---|---|---|
  | D: 1 mm (run without L28 item 1) | 4 246 | 15 379 | 8 464 | — | 6 384 s |
  | D: bisection | 4 246 | 15 371 | 8 456 | 2 / 2 | 6 316 s |
  | D: 5 mm scan (kept) | 4 246 | 15 391 | 8 478 | 14 / 0 | 6 309 s |
  | B: guard's fallback taken back (same run) | 4 247 | 15 447 | 8 531 | 65 / 2 | 7 111 s (+11 %) |
  | default run before L32 | 4 235 | 15 382 | 8 446 | — | 12 855 s |
  | A alone | 4 234 | 15 367 | 8 392 | 25 / 16 | 12 939 s |
  | **L32 as built** | 4 234 | 15 450 | 8 479 | **105 / 21** | 13 228 s (+2.9 %) |

  Item 2 in the run as built (on against off, six towers): 42 joints
  better, 9 worse (L28: 49 / 14 without item 1); none of the traced kinds
  left. 59 parts decided (26 with, 33 without the plates). **Found**: the
  run's own turns write the pieces of a part with rolls 180° apart (33 of
  the 59 parts with the plates; 24 kept so) — where a part is held at its
  rolls without the plates they come alike again and ends the run had laid
  out with the pieces apart are lost (the 8 joints A lays out worse on the
  two tension towers of one design).
  > **Open questions:** (1) A whole part decided at once, on with L28's weighing (A
  > alone: 25 joints better, 16 worse, 15 ends fewer — the approved rule
  > on parts, and pieces brought alike again) → Recommended: keep (pieces
  > of one part are never decided apart). (2) The run's own half and
  > quarter turns and other faces turn a piece of a part alone (rolls 180°
  > apart along a part written one piece: 33 of 59 parts) → Recommended:
  > next, turn a part as a whole in those turns (as L19 and L25 do),
  > measured; until then said in the notes. (3) L1's guard's fallback taken
  > back where it writes a joint worse, on by default (65 better, 2 worse,
  > 11 % more time in the run without item 1) → Recommended: keep. (4) Item
  > 2's 9 joints still worse in the run as built (8 on one tower from item
  > 1's mixed-case rule — the roll without the plates kept where with them
  > one joint was better and one worse — and one with one plate more) →
  > Recommended: accept (the approved rule, said in the theory); revisit
  > only if the mixed cases are reopened (L28's question 2). (5) The fourth
  > pass: pays nothing on the eight towers, 7 % more time on the one tower
  > reaching it → Recommended: keep three. (6) The 5 mm scan the default
  > (no joint worse, 14 better, the run's time the same — the searches are
  > a very small part of a run; bisection laid out 2 joints worse) →
  > Recommended: keep the scan; the millimetre search stays selectable.
- [x] L29. **The detailing practice measured, its plate thicknesses, its
  editor** (L24's questions 2 to 5; **Decision (2026-11-25):** *"use
  recommendations for l23 to l25"*). **Built 2026-11-26, in active
  development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-practice-measured-its-plate-thicknesses-and-its-editor-l29),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/detailing-practice.md),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-26-joint-layout-the-detailing-practice-measured-its-plate-thicknesses-and-its-editor-o44-l29)).
  (2) **Each value measured** on three of the eight private towers (the
  three quickest, 1 996 of the 6 852 joints — the machine was shared
  with other measuring runs, the eight would have taken days; the other
  five still to be measured; the bundled ASCE 10-97 plugin built fresh
  and checked to load before every run), one value changed per run, as
  a run again on the laid-out towers (L27's result) against the same run
  again without a practice (1 110 joints whole, 4 535 ends, 2 555
  plates, 604 s CPU; kept privately; the table in the theory page and in
  each field's (?)). Time as CPU time (wall time meaningless on the
  shared machine; within about 15 %: noise). **A stricter value costs
  time as well as joints** (its ends go through the later passes): bend
  not allowed −16 whole / −65 ends, about 4.7 × the time; welded not
  allowed −8 / −134, about 5 ×; gap 20 mm −17 / −51, 4.4 ×; pull-back
  150 mm −191 / −758, 6.6 ×; flatness 1° −82 / −161, 6.3 ×; axis offset
  20 mm −8 / −17, 4.7 ×; between-angles least 1.0 × −26 / −54, 2.6 ×;
  plates not short −50 / −224, 5 ×; flange both sides no −9 / −25 and
  plate both faces no (78 plates more), the later class first (+1 / +2),
  bolts 3 (−8 ends, also for bracing alone) — time within noise; no
  effect: welded before bend, small bend 10°. Better than the default:
  shift 15 mm (+20 ends, none worse) and bend radius 3 × (+14 / +14,
  25 better / 12 worse), time within noise. Plate thicknesses: least
  6 mm 1 408 plates thicker, −37 / −98, steel +6 %; the list 6 to 25 mm
  1 704 thicker, +8 / +1, steel +10 %; least 8 mm with the list 2 032
  thicker, −49 / −106, steel +25 %; each about 4.3 to 5 × the time.

  (3) **The plate thickness rules as data**: `[layout_practice.plates]`
  `least_thickness` and `thicknesses` — a plate the thinnest listed at
  least as thick as the thickest leg on it and the least, never thinner;
  none listed that thick: by hand, said; a plate between a built-up
  member's angles keeps the gap's thickness (the least holds); a plate
  made thicker said NOT ON THE SAFE SIDE with the three parts (its
  members' seat out of the flange, not in the analysis until O45 D,
  grows by the extra); step 4's and L5's limits keep the leg's thickness.
  Structure file version 30 (29 is L31's review tick), the practice's format 2 (1 without the
  rules). (4) **The window's gap, pull-back and shift** stay the user's
  per run; where they go beyond the practice given, said under the
  settings and in the run's notes. (5) **Design › Detailing practice…**,
  the tool-window pattern ([its page](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/detailing-practice.md)):
  only what differs from the plugin's or the default written, one undo
  step. **Found on the way, fixed**: a run on a laid-out file with a table
  after its plates (the practice at its end) wrote the plates' sub-tables
  before their own entry — the file no longer read; the run now takes
  the nested tables' places too. Tests: `practice_tests.rs` (the rule,
  its checks, the layout with it, the editor's table, settings beyond,
  the run again with the practice at the file's end) and
  `practice_ui_tests.rs` (the window: Save, refusal, Escape, Lay out
  joints' line).
  > **Open questions:** (1) A plate made thicker than the thickest leg on it is
  > said NOT ON THE SAFE SIDE (its members' seat out of the flange is not
  > in the analysis and grows by the extra) → Recommended: accept as
  > said, and schedule O45 D (the seat offsets of ends on plates in the
  > analysis), which takes it out for every plate. (2) Step 4's "a plate's
  > thickness farther out" and L5's move limit keep the leg's thickness,
  > not the thicker plate's → Recommended: keep (the stricter; no
  > eccentricity grows silently). (3) A plate between a built-up member's
  > angles keeps the gap's thickness (the least holds, the list not) →
  > Recommended: keep (the gap is the angles', not the shop's choice). (4)
  > An end left for a hand detail because its plate, made thicker by the
  > practice, runs into something says the clash but not that the
  > practice's thickness caused it (the note for a thickness none listed
  > gives does say why) → Recommended: a later small step (the plate's
  > thickness with the practice and without it in that note). (5) The editor writes only
  > the values that differ from the plugin's or the default →
  > Recommended: keep (a plugin's later change still reaches the file).
  > (6) The values measured (three of the eight towers; the other five
  > still to run) → Recommended: keep every default (the layout as it
  > was) and offer the measured effect in each field's (?), as built; two
  > values did better on these towers — a shift of 15 mm (+20 ends, none
  > worse) and a bend radius of 3 × the thickness (+14 joints whole, 25
  > better / 12 worse) — Recommended: measure both on all eight towers
  > (and the shift's gain explained) before making either the default;
  > the plate thickness rules stay off by default (a shop's choice; with a
  > 6 mm least, 1 408 of 2 555 plates thicker and 37 joints fewer whole).
- [x] L30. **Solve the clashes after the run, the joints left by reason,
  an end naming nothing measured on its host** (L27's question 4;
  **Decision (2026-11-26):** *"Okay go ahead with the second run then and also
  setup ways to study the latest joint and lay them out. The goal is not
  to reach 100% but not far off so that a human can relatively quickly
  check the missing joints"*). **Built 2026-11-26, in active development,
  not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#solve-the-clashes-after-the-run-and-the-joints-left-by-reason-l30),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/joint-layout.md#solve-the-clashes-at-the-joints-left-after-the-run),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-26-joint-layout-solve-the-clashes-after-the-run-the-joints-left-by-reason-l30);
  no format change). **The pass** (a tick in Lay out joints, off by
  default; `--solve-left`): after the run, *Solve the clashes* at every
  joint left not whole, a way taken only where the joint is no worse on
  any count and better on one and every joint around no worse, joint by
  joint; never a proposal confirmed, a leg turned, a value given by hand
  or a weighed roll changed; every turn and move said, marked; a run again
  gives the same file. **The joints left by reason**: fifteen classes from
  the layout's words, each with what to look at (`left_reasons`, used by
  the review list). **`ohl-structure-layout run|left`**: the layout and the
  list of joints left without a window. **How flat an end naming nothing
  lies**, measured on what it is planned onto (on by default): such ends
  are no longer bolted flat though more than 2° off (on the safe side) and
  go the way of every end off its flange. **L20's guard per end**: tried,
  no change, taken out. Measured on the eight private towers (6 852
  joints, kept privately; the bundled ASCE 10-97 plugin built fresh and
  checked to load):

  | | joints whole | member ends | plates |
  |---|---|---|---|
  | the run (eight towers, 6 852 joints) | 4 253 (62.1 %) | 15 268 | 8 196 |
  | … flatness measured on the planned host | 4 238 (61.9 %; 130 better / 70 worse) | 15 331 | 8 350 |

  Left for a person after the run: 2 112 joints (487 more have nothing for
  the layout), main classes: leg off the flange 662, axis out of the face
  546, clash 308, plate running into 152, bolts joining nothing 137, … .
  With the planned-host flatness the axis-out-of-face ends become
  leg-off-flange ones (how far off, which plate does not fit); 56 of the 59
  joints laying out fewer ends had an end bolted flat **2° to 20° off**
  (not on the safe side before, never said) — hence fifteen joints fewer
  whole (51 no longer, 36 newly); the run 4 to 9 times slower (L25 weighs
  21 to 62 more members per tower; 72 of 284 turned on seven towers); the
  smallest tower unchanged byte for byte. **The pass**: on the
  smallest tower 42 joints tried, 36 solved, 2 now whole, 15 with no clash
  left, clashes there 202 → 85, 21 s per joint, a run again the same file;
  on four large towers (every eighth joint left, 161) 109 solved, 0 whole,
  10 with no clash left, clashes 1 368 → 814, 82 s per joint on the loaded
  machine (full runs did not end within six hours there); 10 joints with a
  turn or a move, marked. It clears clashes but rarely makes a joint whole:
  most joints are left for reasons a clash solution does not touch.
  > **Open questions:** (1) The pass rarely makes a joint whole and takes hours on
  > a large tower → Recommended: keep it a tick, off by default, and run it
  > in a batch (`ohl-structure-layout run --solve-left`) where wanted;
  > check the joints left by class. (2) A joint the pass only fixes (fewer
  > clashes, its members still left) stays not whole → Recommended: keep
  > (conservative), and say "no clash left" beside "whole" in the pass's
  > last note and the review list (a small later change). (3) The flatness
  > of an end naming nothing measured on its planned host, on by default →
  > Recommended: keep on — on the safe side (no end bolted flat more than
  > 2° off; the fifteen joints fewer whole had such ends) and the person
  > reads the real reason; the run is 4 to 9 times slower; make L25's extra
  > weighing cheaper later. (4) L20's guard per end changed nothing; the ~500 ends left with
  > "farther out than a plate's thickness" are left by L20 item 2's tie
  > rule, and their words are the plan without the offset's →
  > Recommended: on such a tie, say what blocks the end with the offset
  > (the reason a person can act on); a later step. (5) The goal "not far
  > off 100 %": about three joints in ten are left, the largest class a
  > leg off its flange with no bent or welded plate fitting (most: its
  > outstanding leg towards the flange, or the welded plate's offset) →
  > Recommended: next, the review list (L31) for the person, then that
  > class's sub-reasons one by one, each measured. (6) The pass measured
  > in full on the smallest tower only (on the large ones on samples; full
  > runs did not end within six hours on the loaded machine) →
  > Recommended: run it in full on a quiet machine before deciding (1).
- [x] L31. **The joints left reviewed: a list with why, grouped by reason,
  and a reviewer's tick per joint** (asked 2026-11-26: *"setup ways to
  study the latest joint and lay them out. The goal is not to reach 100%
  but not far off so that a human can relatively quickly check the missing
  joints"*). **Built 2026-11-26, in active development, not approved yet**
  ([user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/joint-review.md),
  [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-joints-left-for-review-l31),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-26-joint-layout-the-joints-left-reviewed-l31);
  **structure file version 29**; no change to the layout). **Design ›
  Review the joints left…** (also Joint details at a joint left): a tool
  window listing every joint not laid out whole — the joints whole and left
  of those counted ("312 of 400 joints laid out whole, 88 left (0
  reviewed)"), the joints by reason (counts per group, a group closed by a
  click) or by joint, *Hide reviewed*, in a fixed-height list that scrolls;
  a click selects the joint and its members in the 3D view and opens it in
  the Detail view, its details on the left; ‹ Previous / Next › (P, N),
  *Reviewed, next ›* (Enter); from the joint *Lay out this joint…* and *Solve
  the clashes…* (the existing windows); the clashes and problems Joint
  details finds there now; Close (Escape; a window opened from it closes
  first). The **reviewed tick** is stored with the joint (`reviewed` on its
  `[[node]]`, version 29, older files read as not reviewed; one undo step
  per tick) as a stamp of the joint's layout when ticked, read as reviewed
  only while the joint's layout gives the same stamp: **any change of the
  joint's layout clears it** (a run, an edit followed, a value changed by
  hand, Solve the clashes), a change elsewhere keeps it. NOT ON THE SAFE
  SIDE said in the window (always shown), the guide and the theory: a
  ticked joint is still not laid out or checked by the program where it
  was left; the tick changes no check. **The reasons** are those the layout
  records today, one group per reason decided in **one function**,
  `ohl_structure_link::joint_review::reason_group` (from the reasons'
  words, in the order of the causes the theory counts): **L30's reason
  classes replace its body with a one-line change** (the window, the list
  and the command line follow). **Command line**: `ohl-structure-export
  <file> --format joints-left` (CSV) / `joints-left-text`, `-o -` to the
  standard output. Tests: `joint_review_tests.rs` (splitting, every
  recorded reason's group, the counts, the tick written, read and cleared
  only by a change of the joint's layout), `review_ui_tests.rs` (the
  window: click, N/P, Enter, Hide reviewed, undo, Lay out this joint…, Escape
  order, Joint details' tick), `ohl-structure-tests/tests/joint_review.rs`
  (an invented body laid out, ticked, laid out again otherwise: the ticks
  of the joints changed cleared, the others kept; the joint details and a
  run on a ticked file as without ticks; the command line's CSV and text).
  **Found on the way, fixed**: the finite-element model refused a joint's
  unknown key, so a tick broke the joint details and a layout run on that
  file — `reviewed` is now left out of the model with `made_by` and `kind`
  (`ohl_structures_fe`, one word). **Measured** on the eight private
  towers as L27 left them (kept privately): 4 253 of 6 844 joints counted
  laid out whole, 2 591 left (1 694 laid out in part); by group a bolted leg
  not flat 702, an end out of the flange's plane 588, no reason recorded
  479, bolts joining nothing 289, a clash or check after writing 250, a
  plate into steel 124, a member left as it is 45, a built-up member 42, a
  leg splice 34, the pull-back 34, no room on one plate 4, other 0; every
  reason of a tower of about 1 000 joints split one per member; the list
  read in about 0.3 s of CPU on such a tower (a debug build, the machine
  under load; the window shows the time measured).
  > **Open questions:** (1) A tool window over the two panes (not a docked panel),
  > the tick written at once (one undo step each, Close instead of Cancel)
  > → Recommended: keep; a docked panel later if a long review wants the
  > list beside Joint details. (2) The tick cleared by any change of the
  > joint's layout, through a stamp (also a hand edit there after ticking)
  > → Recommended: keep (on the safe side: a reviewed joint changed is
  > looked at again). (3) The joints with no reason recorded (nothing the
  > layout could lay out) listed last, so that the counts add up →
  > Recommended: keep. (4) The 479 joints (18 % of those left) the layout records no reason
  > for → Recommended: traced with L30's reason classes (a run should say
  > why it left every joint where members meet). (5) Next: L30's classes
  > in `reason_group` (one line).
- [x] L33. **Two plates on one member end** (asked 2026-11-27, with
  O49 stage 1b: *"Also make sure the joint layout can have 2 plates if
   needed and shows them properly"*). **Built 2026-11-27, in active
   development, not approved yet.** A second plate on the other face of an
   end's bolted leg, held by bolts of its own through a packing (as thick
   as the leg) into the first plate, nearer the joint than the end's steel
   (`[plate.paired]`, structure file version 31): the end's bolts in two
   shear planes. Lay out joints plans it (setting on by default; the
   command line's `--loads` / `--no-two-plates`) where an end laid onto a
   plate fails the code's check by the bolt shear at that end (the forces
   of the file's own load cases or the table given), its own bolts as half
   the end's force needs, inside the first plate with the code's distances,
   clear of the end's other leg; kept only where the end's usage falls and
   its joint has no more clashes; each said in the run's notes. Drawn in
   the 3D view, the Detail tab, the close-ups, the joint sheets and Joint
   details' sketch (its two planes said); the end's bolts longer by its
   thickness; its packing and bolts counted in the bill of materials;
   picking it or its packing selects it. Not built: a second plate where
   one plate would be thicker than the practice's thickest (the first
   plate keeps the full force, so a second never thins it); the second
   plate's own bolts in Results' joint checks (question 3 of O49
   stage 1b). **Answered 2026-11-27: as recommended** (O49 stage 1b's
   questions): the split kept; the second plate's own bolts in Results'
   joint checks and the second plate on the first plate's leg bolts (or
   stopped short of them) — O49 stage 1c; its own bolts the joint's bolt
   size (decided: one bolt size per joint).
- [ ] L34. **The joint layout made physically sound** (asked
  2026-11-28: *"Can you please also review the physical aspects of the
  joint layout so that what's done make sense"*). An engineering review of
  the results on real towers, kept privately, made ten points, each with
  a recommendation. **Decision (2026-11-28):** *"Go ahead with
  recommendations"* — the review's ten points, listed under **Decisions**
  below ([decision log](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-28-decisions-the-joint-layout-made-physically-sound-the-reviews-ten-recommendations-l34)).
  In three steps, each measured before the next
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-joint-layout-made-physically-sound-l34)).

  **State (2026-11-29):** step 1 and the first rule of step 2 built
  2026-11-28; step 3's four rules built 2026-11-28, measured on the eight
  private towers and on by default since 2026-11-29; the shared bolt
  (review point 2), ends up to 5° off their flange bolted flat (review
  point 5), a plate's thickness from the stock list by the bound of its
  free length (decision 13) and the lap weighed joint by joint (decision
  17) built and measured 2026-11-29; decision 19 (a plate where an end's
  own line runs out of the face) on by default; the earlier layout taken
  out on a tick (decision 16), the share of the joints the layout can lay
  out (decision 28), the plate buckling row's free length to the plate's
  own holding bolts (decision 22) and the bend row's eccentricity on the
  plate only up to its yield (decision 21) built and measured 2026-11-29;
  the plate's thickness by the checks where load cases exist (decision
  23) built and measured 2026-11-30 — all in active development, not
  approved yet; two light ends stacked on one face as a practice option
  (decision 25) built and measured 2026-12-02; the first part of
  decision 29 (a plan's level end onto a horizontal a few degrees out of
  its plane) and the first part of decision 31 (a plate on a built-up
  member's angle held by its own bolts) built and measured 2026-12-03;
  why a plan with a name failed said in the run's notes and counted,
  and two first rules of decision 29's plate (off by default) built
  and measured 2026-12-03; the plates found held by nothing as written
  traced and the hold rule's legs taken by class (335 joints more
  whole: 3 790 of 6 365, 59.5 %), and built-up members arriving counted
  (the form awaits open question 44), 2026-12-03; the ends left at
  most 5° off their flange, the bolts joining nothing, the clashes
  after writing and the checks' side of the legs' fallback traced,
  the rule that refused a pull-in said, and an end 10° to 20° off a
  run bolting onto it (3 829 whole of 6 365, 60.2 %), 2026-12-03
  (open questions 46 to 48); bent plates and plates' holding bolts
  placed clear of the joint's steel in the plan (open question 47:
  3 883 whole of 6 365, 61.0 %), 2026-12-03; a bent plate's flat
  held by as many bolts as its members have (3 930 whole of 6 365,
  61.7 %), the ends left on an inner face counted (open question
  50) and open question 48 measured on a copy, 2026-12-03; the
  checks take the joint's legs by class (question 48's first part,
  decided and built 2026-12-04; the core's part measured on a copy
  with a second fallback and not built: open question 52); the
  gusset between a built-up member's angles at the practice's
  thickness and a built-up end astride it (question 44's first form:
  4 053 whole of 6 365, 63.7 %), 2026-12-04.
  Still to build: the rest of step 2, decision 29's plate itself,
  decision 30 and the rest of decision 31 (list below).

  **What is built** (each measured on the eight private towers):
  - [x] Step 1, **honest counts** (review point 10): after every run each joint
    written is looked at as written; one with a plate that nothing holds
    (no bolts of its own onto a member, no member's end bolts holding it,
    not between a built-up member's angles, none of its bolts through a
    flange, not the joint itself) or with a clash left is **not counted
    whole** — its reason in the run's notes, the record, Lay out joints,
    the review of the joints left and `ohl-structure-layout left`
    (classes *plate-not-held*, *clash-left*). The counts only: no steel,
    bolt or plate changed. `LayoutSettings::whole_honest` (on),
    `--whole-as-before`. Measured on the eight private towers (6 852 joints asked, 5 967
    written): 2 410 joints whole instead of 4 234 — 1 778 of those had a
    plate that nothing holds, 142 a clash left; the look takes about 2 s
    per tower.
  - [ ] Step 2, **lap first**:
    - [x] (review point 1, its first half) a light end (not a leg, at most two
      bolts) whose bolts do not land on the flange it bolts onto is slid
      along its own line — its steel past the work point, to the heel or
      the root fillet at most, never past the toe — until its bolts lie
      on the flange between the root fillet and the toe's edge distance;
      where every end of the face then lands, bolted directly, no plate.
      Not moved sideways: no eccentricity added. Said in the notes,
      marked `lap` in the record; a `cut` below 0 is **structure file
      version 32**. `LayoutSettings::lap_first` (on), `lap_bolts_max`
      (2). Measured on the eight private towers: 803 ends lapped (462 past
      the work point), plates 8 499 to 8 108, joints whole (honest) 2 410
      to 2 581 (183 gained, 12 lost), 423 joints better and 75 worse
      (traced and fixed, below), the run's time the same. Most one-bolt ends stay on plates: for 44 % of the ends not lapped the bolt's nut would sit in a member on the flange's other face (the shared bolt of review point 2), for 25 % other steel is in the way, for 18 % another end of the face, for 14 % a bolt already there (shares counted on one tower).
    - [x] (review points 2 and 1's second half, 2026-11-29) **one bolt through
      two light ends and the flange between them**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#one-bolt-through-two-light-ends-and-the-flange-decision-2);
      `LayoutSettings::shared_bolt`, on; `ohl-structure-layout run
      --no-shared-bolt`): two one-bolt ends (not legs, the same bolt) on
      the two faces of one flange placed anew with one common bolt on the
      flange's band, each line moved sideways to it within the shift
      limit, the larger of the two shifts made least; the ends'
      `shares_bolt` (**structure file version 33**) and the record; one
      bolt drawn and counted through three plies; each end's check its
      own (one plane, its own force), the flange's bearing under both
      forces by the joint checks' group as it stands; ends with different
      bolts left unshared, said; a mark that no longer holds void, said.
      The pass that bolts an end on a flange's other face (L10) takes a
      face of any single angle whose ends are all light one-bolt ends.
      Taken as recommended (2026-11-29): opposite faces; the other
      face tried for a same-face pair; no stacking; one bolt size.
      Measured on the eight private towers:
      51 pairs share a bolt (at legs 16, bracing 31, redundants 4;
      shifts 4.7 to 23.3 mm, median 13.8), **50 joints better, none
      worse**, joints whole 3 465 to 3 473, plates 5 041 to 4 999, ends
      laid out 12 929 to 12 941, the run 3 % longer; off, the files of
      before byte for byte. Small, as counted: the large group is two
      light ends on the *same* face (decision 25).
    - [ ] (review point 9) clipped corners (the heel rule of the lap is what a clip
      relaxes; the clip drawn, its net section checked).
    - [x] (review point 5, 2026-11-29) **ends a few degrees off their flange
      bolted flat**: a light end (not a leg, at most two bolts, nothing
      of the joint bolting onto it) whose leg lies more than the
      flatness (2°) and at most 5° off its flange — the program's
      default, a practice value — is planned as an end lying flat,
      **pulled in by its bolts**, instead of a plate bent by as much;
      the joint planned without the pull-in too and the better plan
      kept. Said per end with the two parts of its angle (its own line
      out of the flange's face, the twist about it) and NOT ON THE SAFE
      SIDE with its three parts, marked `pulled_flat=<angle>` in the
      record, **drawn and checked for clashes lying flat** (the joint
      details turn the end about the work point; a stale mark is not
      drawn flat). `LayoutSettings::pull_flat` (5°; 0: off),
      `pull_flat_bolts` (2), `ohl-structure-layout run --pull-flat`. No
      format change. Measured on the eight private towers (before →
      with the rule): 514 ends pulled in (251 directly on the flange,
      263 on a flat plate), bent plates 805 → 598, plates 4 845 → 4 605,
      ends laid out 11 629 → 11 926, joints whole 3 056 → 3 146 (102
      gained, 12 lost), 417 joints better and 66 worse (knock-ons of
      turns), the run 8 % longer. Measured too: at 304 of the 514 the
      end's own line runs more than 2° out of the face (not a twist:
      such an end is cranked in the shop) — decision 19.
    - [x] **the joints lap first wrote worse traced** (39 on five towers
      by the old measure: 28 not worse by the honest count — the ends
      "lost" stood on plates that nothing held —, 11 a lap written, then
      refused by the checks after writing and pulled back and plated by
      the run's rounds): first built, an end lapped that those checks
      would pull back, plate or leave planned again not lapped.
      **Measured on the eight towers 2026-11-29: it changed five joints,
      four from whole to not whole, and none of the eleven** (there the
      lap is refused another way than through the lapped end itself) —
      turned off, then taken out with the comparison below. A
      lapped end edited by hand: the face view's drag keeps its place
      past the work point down to the heel rule, the table's cut takes a
      value below 0 (file version 32), the pull-back fix starts from the
      real cut.
    - [x] **the lap weighed joint by joint** (2026-11-29, decision 17; `LayoutSettings::lap_weighed`, `PlanCtx::no_lap`,
      `ohl-structure-layout run --laps-unweighed`): a joint written with
      its laps is weighed, after the checks after writing, against its
      plan without the lap first — fewer ends, or as many on more
      plates: laid out again without it; less still: with its laps again
      and kept (the run's guard, as for the plates between a built-up
      member's angles). The reaction on a refused lap and its setting
      are taken out. **Measured on the eight private towers: 58 joints
      better, none worse, plates 5 095 to 5 041 (bent 535 to 479), about
      60 laps taken back, the run 4 % longer; the joints laid out worse
      with lap first than in a run without it 94 to 36** — none of the
      36 with a lapped end: at six (two of the eleven traced, the same
      joint on three towers) the run without laps turns a light member
      that the run with laps does not; at thirty the run named what a
      member bolts onto otherwise. Nine of the eleven are laid out the
      same with and without lap first since step 3's rules.
    - [ ] **a turn weighed again where a lap is refused after writing**
      (the six joints above; decision 24): **built
      2026-11-29, measured without effect, off by default**
      (`LayoutSettings::lap_turn_again`, `ohl-structure-layout run
      --lap-turn-again`). Where the checks after writing refuse a lapped
      end, its member's half turn is weighed once more with its joints
      planned without the lap, by the half turns' own rule, and the
      joints concerned then planned without the lap first (the run's
      guard). On the tower traced the two members concerned are weighed
      and chosen (one of their ends laid out instead of none), and the
      run then takes the turn back: the written files of the eight
      towers are the same with it on and off. Why is not traced yet —
      the six joints stay (question 32).
  - [x] Step 3, **plates that are real** (built 2026-11-28, measured and
    **on by default 2026-11-29**; `LayoutSettings::plates_before_l34` and
    `ohl-structure-layout run --plates-as-before` turn the four off):
    (7) holding bolts as many as the members' bolts on the larger side
    of the member the plate lies on (a K: both; at least two), none
    fewer, the plate grown along that member for them, a plate without
    them not planned (its ends by hand, said; a bent plate's flat: at
    most two member bolts; after writing, a plate that nothing holds
    taken back); (3) a least plate thickness of 6 mm; (8) an end's first
    bolt on a plate at most 200 / (2 √12) ≈ 28.9 plate thicknesses from
    the work point; (6) no plates welded in a member's own plane. The
    detailing practice's defaults with them: `welded` not allowed, a
    least thickness of 6 mm. Two interplays solved first: the pass that
    bolts an end on the flange's other face (L10) takes the face of an
    end these rules left; a second plate (L33) sharing the first plate's
    leg bolts takes each whose nut it would touch. **Measured on the
    eight private towers** (6 852 joints asked; before → with the rules):
    joints whole 2 577 → 3 056 (802 gained, 323 lost), plates that
    nothing holds 4 055 → 0, plates 8 081 → 4 845 (all 6 mm or more;
    6 082 were thinner), ends laid out 15 427 → 11 629 (those no longer
    laid out stood on plates not held, too thin or too long), the run
    15 % shorter. The review's checks with every member at its bolts'
    capacity, failing at 100 / 20 / 10 %: plate buckling 3 440 / 2 333 /
    1 588 → 1 573 / 936 / 410; holding bolts 2 199 / 275 / 130 of 2 724
    rows → 2 814 / 272 / 28 of 3 999; plates whose holding is not checked
    2 593 → 38; bent plates 916 / 825 / 726 → 805 / 708 / 582 (their rule
    not built).
  - [x] (2026-11-29, decisions 13 and 15) **a plate's thickness from the stock list by the
    bound of its free length**: where an end's first bolt lies beyond
    28.9 thicknesses of the plate as it would be, the plate takes the
    thinnest thickness of the stock list that reaches — the detailing
    practice's list, else the program's series 6, 8, 10, 12, 15, 20 mm
    (`LayoutSettings::plate_stock`) —, said per plate and counted with
    the plates thicker than their legs (NOT ON THE SAFE SIDE, the
    practice's words); none that thick: the end left as before, said
    with how far the thickest reaches. The words of an end left because
    the gap between a built-up member's angles is thinner than the
    least plate thickness stay with the end (decision 14). Measured on
    the eight private towers (with the ends bolted flat → with it): about 1 000 plates raised to 8, 10 or 12 mm, joints whole 3 146 →
    **3 465** (325 gained, 6 lost), ends laid out 11 926 → 12 927, plates
    4 605 → 5 095, ends bolted directly 5 877 → 5 570 (a plate carrying
    every end of a face now wins over a plan that bolted some directly
    and left one), the run 10 % shorter; the plate buckling rows failing
    at a tenth of the bolts' capacity 422 → 633 (the plates raised are as
    long as the bound allows).
  - [x] (2026-11-29) **why the bend and the plate buckling rows fail,
    worked out by hand** before the checks choose a thickness
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#why-the-bend-and-the-plate-buckling-rows-fail-by-hand)):
    the bend's section is a few centimetres of 6 mm plate taken
    elastically under the member's whole force times 40 to 60 mm (its
    eccentricity out of the plate, wholly on the plate, and at a 90° fold
    the cantilever to the holding bolts) plus an in-plane moment; the
    buckling strut is only as wide as the member's leg (every row), its
    free length runs to the plate's far edge with K = 2 (the plate's own
    holding bolts and the flange under it not counted), and the demand
    is every member's bolt capacity at once. At that demand a listed
    thickness passes on a quarter of the bends (20 to 25 mm) and most
    plates with a member of two or more bolts would be 12 to 25 mm
    thick; at a tenth of it 6 to 8 mm does on half the bends and on
    seven tenths of the buckling rows. No check changed: decisions 21 to
    23.
  - [x] (2026-11-29) **Decision 22: the plate buckling row's free
    length runs to the plate's own holding bolts**
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-plate-buckling-rows-free-length-to-the-plates-own-holding-bolts-decision-22);
    `plate_checks::free_length`; in active development): the nearest of
    the plate's own holding bolts within the bolt group's spread (its
    bolts onto the member it lies on, the end bolts of the member that
    holds it) ends the strut, as a leg's bolt does; the width's cap and
    K = 2 stay. No interface or plugin change (the length is OpenOHL's
    own). Measured on the eight private towers, the same files, every
    member at its bolts' capacity, rows failing at 100 / 20 / 10 %:
    plate buckling 2 242 / 1 357 / 633 of 2 246 → 2 208 / 408 / 117 of 2 246.
  - [x] (2026-11-29) **Decision 21: the bend row's eccentricity on the
    plate only up to its yield, the rest in the member**
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-bend-rows-eccentricity-on-the-plate-up-to-its-yield-the-rest-in-the-member-decision-21);
    in active development). Of the moment about the bend line, the part
    that is the eccentricity of the single angles bolted by one leg whose
    own check takes an eccentric connection is sent apart (the additive
    interface `joint-check-bends-eccentric`); the bundled plugins take it
    on the plate elastically where the bend then passes, and otherwise
    take the bend as yielding under it — the plate at most its plastic
    moment, the member the rest: the row shows the usage of the
    equilibrium parts alone, at least 100 % (at yield), marked NOT ON
    THE SAFE SIDE with its three parts. The equilibrium parts (the force
    across the bend held by the flat on the flange, the moment in the
    plate's plane, the force, the shear) as before. Written per code:
    ASCE 10-97 (3.7.4.2, 3.10.2, 3.10.3, 3.12, 3.13; no rule for a plate's
    bending, no plastic capacity: 3.14.1), SIA 263:2013 (5.4.1.2, 5.4.1.6,
    6.2.4.4 to 6.2.4.6, 6.3.5.2; 4.3.4.1), EN 50341-1:2001 (7.3.5.2.1,
    7.3.5.3, 7.3.6.1.3, J.4, J.8, J.9.1; no bundled plugin applies it).
    Measured on the eight private towers, the same files, every member at
    its bolts' capacity, rows failing at 100 / 20 / 10 %: bends 585 / 531
    / 453 of 585 → 585 / 392 / 272 of 585 (at yield, passing and marked: none / 189 / 309).
    Open question 37.
  - [x] (2026-11-30) **Decision 23: the plate's thickness by the checks
    where load cases exist, and the bent plates' rule**
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plates-thickness-by-the-checks-where-load-cases-exist-decision-23);
    `plate_by_checks`, `LayoutSettings::thickness_by_checks`, on by
    default; in active development). After the run the written file is
    solved with its load cases (its own, or the table given with
    `--loads`) and the joint checks' rows worked out; a plate whose plate
    buckling row or bend row fails takes **the thinnest thickness of the
    practice's stock list whose rows pass** and its joint is laid out
    again (at most four rounds; the thickness asked and the bends refused
    are inputs of the planner, `PlanCtx::thick` and `PlanCtx::no_bend`);
    **a bent plate no listed thickness makes pass is not planned** — its
    end left for a hand detail with the reason; a flat plate whose
    buckling row none makes pass is said and left. A bend preferably
    below yield with the whole eccentricity; at yield only where no
    listed thickness keeps it below, said (open question 37, taken as
    recommended 2026-11-29). Without load cases the checks do not choose:
    the least thickness and the bound of the free length do, said in the
    run's notes. No check, interface, plugin or format change. Lay out
    joints' tick "Plate thickness by the checks (with load cases)",
    `ohl-structure-layout run --no-thickness-by-checks`. Measured on the
    eight private towers, each with a load table of one case:
    2 285 plates had a plate buckling or a bend row; 458 ends lie on a plate the checks made thicker (plates of 6 mm 3 565 to 3 225, 8 mm 620 to 642, 10 mm 420 to 514, 12 mm 164 to 241, 15 mm none to 25, 20 mm none to 29), 19 ends were refused a bent plate (bent plates 585 to 527), the joints concerned were laid out again twice a tower (17 rounds in all), and 160 plates still fail one of the two rows as written (a row failing at 20 mm too, or one that does not change with the plate's thickness — not traced yet); no bend is left at yield. Joints whole 3 420 to 3 392 of 6 852 (28 lost, none gained: a thicker plate moves its members out, a refused bend leaves its end), ends laid out 12 752 to 12 710, plates 5 072 to 4 966, clashes left 182 as before. The review's rows on the written files, every member at its bolts' capacity, failing at 100 / 20 / 10 %: bends 585 / 392 / 272 of 585 to 525 / 301 / 196 of 527, plate buckling 2 208 / 408 / 117 of 2 246 to 2 150 / 296 / 66 of 2 225, holding bolts 3 127 / 289 / 24 of 4 509 to 3 069 / 248 / 25 of 4 467. Time: the run's CPU 44 % more (3 161 to 4 546 s on the eight towers; the step itself 286 s by the clock in all, about 36 s a tower). Without a load table the smallest tower's file is byte for byte the one before, with the note.
  - [x] (2026-11-29) **Small repairs.** A plate's provisional bolts go
    from the layout record with the plate: a run again that no longer
    made a plate at its joint, or made it under another number, left its
    row in the record, and the joint's panel said *provisional bolts* of
    a plate no longer there (on the eight private towers only the
    record's rows change: steel, bolts, plates and connections the
    same). **The joint's close-up draws a plate's own holding bolts**
    (head, shank and nut, where the clash check has them; red where one
    runs into a part); the user guide's pictures of the shared bolt made
    again from below the horizontal, and before and after pictures of
    the plates' holding bolts.
  - [ ] (2026-11-29) **An end whose own line runs out of the flange's
    face gets a plate, not a pull-in** (decision 19; **built
    in part, off by default**, in active development):
    `LayoutSettings::pull_flat_line` (by default as wide as the pull-in,
    5°: no limit of the line's own, the run as before; 2°, the flatness,
    is the value measured below and the one meant once the rule reaches
    every end — the program's value, a practice value),
    `ohl-structure-layout run --pull-flat-line`. A light end a few
    degrees off its flange is pulled in only where its own line runs at
    most that far out of the face (a twist); else onto a plate bent by
    as much, as before the pull-in, or left, the notes saying why.
    Counted before: of 512 ends pulled in, 270 have their line more than
    2° out. Measured on the eight private towers, run again on files
    laid out with the pull-in: ends pulled in 512 → 414, joints whole
    3 473 → 3 420 (6 gained, 59 lost), 33 joints better and 248 worse,
    ends laid out 12 941 → 12 752, plates 4 999 → 5 072 (bent 479 →
    585), the run 3 % shorter; with the limit as wide as the pull-in the
    files of before, byte for byte. **Open:** an end a file already
    marks as pulled in is planned so again whatever its line (171 of the
    270 stay on these files) — the limit has to reach those too (the
    marks taken out of the run's planning copy); then the practice
    value, measured again (question 33).
  - [x] (2026-11-29) **Decision 19 finished: an end whose own line runs
    out of the flange's face gets a plate — on by default, a value of
    the detailing practice** (this replaces the item above; in active
    development). **Decision (2026-11-29):** *"I feel like we should
    have a plate in such cases."* A light end a few degrees off its
    flange is pulled in only where its own line runs at most 2° out of
    the face (a twist) — the flatness, the program's value, the
    detailing practice's `limits.pull_in_line_deg` (0° to 5°, the
    editor's *Bolted flat: the end's own line out of the face, at
    most*; **structure file version 34** where a file's practice gives
    it, the practice's own version 3; `LayoutSettings::pull_flat_line`,
    `ohl-structure-layout run --pull-flat-line`) —; else onto a plate
    bent by as much, or left for a hand detail where none fits, said.
    **It reaches every end**: a run takes the marks of a file laid out
    before out of its planning copy and decides each end anew (tested);
    the "171 ends that stay pulled in" were a counting mistake (the
    notes of the ends refused counted as ends pulled in). Measured on
    the eight private towers (no limit of the line's own → 2°): ends
    pulled in 512 → 215, **none with its line more than 2° out** (270
    before); joints whole 3 473 → 3 420 (6 gained, 59 lost), 33 joints
    better and 248 worse, ends laid out 12 941 → 12 752, plates 4 999 →
    5 072 (bent 479 → 585), the run's time the same. **The ends no
    longer pulled in, traced**: 99 go onto a plate bent by as much; 176
    that were bolted flat are left for a hand detail, said — about 110
    because they bolt onto a built-up member (a plate on a built-up
    member's angle is not laid out: J6's rest, decision 31), 20 to 28
    with their back on the flange's inner face running towards the
    angle's other leg, 11 to 29 where no bent plate fits, 11 whose
    plate cannot get its holding bolts. Of the 59 joints no longer
    whole 41 have such an end, 18 are knock-ons (a neighbour's new bent
    plate, another turn). Tried and taken out again: such an end
    planned on the face its back is turned to (7 joints more whole, 47
    worse).
  - [x] (2026-11-29) **The half turn weighed again where a lap is
    refused after writing (question 24): traced, on by default**
    (`LayoutSettings::lap_turn_again`, `ohl-structure-layout run
    --no-lap-turn-again`). Without a limit of the line's own the case
    does not arise in the layout the run keeps (the member's end there
    is on a plate; the files the same on and off). With the line's
    limit at 2° it does: the two members of each tower concerned are
    turned and stay turned — **six joints more laid out whole, none
    worse** (in the numbers above).
  - [ ] (2026-11-29) **One end flat, plates at the other (decision
    20).** **Decision (2026-11-29):** *"it should make one end flat and
    use a construction with plates at the other. Mostly from the feet
    up to the arm's end."*; on the far end: *"For 20 ok for 2 to 5
    degrees to bolt it flat"*. Read and measured: the run makes no
    middle roll (one roll only where every end lies flat within 2°); at
    the far end a twist of 2° to 5° is bolted flat and anything else
    gets a plate — that is decision 19's rule, on. The flat end is the
    first bottom up, then out, where the member lies flat at none of
    its ends; where it lies flat at one it stays so. **Built and
    measured, off by default**: the first end also where another end
    lies flat (`LayoutSettings::first_end_flat`, `ohl-structure-layout
    run --first-end-flat`; each roll said and recorded) — on the eight
    private towers 535 members so turned, joints whole 3 414 → 3 399
    (13 gained, 28 lost), joints better / worse 113 / 134. Fewer joints whole, so not
    on: open question 34.
  - [x] (2026-11-29) **Decision 16: the earlier layout taken out at the
    joints the run leaves, on a tick**
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-earlier-layout-at-the-joints-a-run-leaves-decision-16);
    `LayoutSettings::take_out_left`, off; `LayoutRun::earlier`;
    `ohl-structure-layout run --take-out-left`; in active development).
    After every run the joints it leaves that an earlier run laid out
    are listed with the plates that run made and the member ends it set
    — in the run's notes, on the command line's result and in Lay out
    joints' preview (the counts and a list that scrolls), before Apply.
    Kept by default. With the tick **Take the earlier layout out at the
    joints this run leaves** (off each time the window opens) Apply takes
    those plates and values out in the run's own undo step; values given
    by hand, a splice changed by hand and the members' rolls stay; the
    joints stay listed for a hand detail with why; the clashes are
    counted again. Measured on the eight private towers run again:
    579 joints left with an earlier layout (999 plates,
    the layout's values at 1 052 member ends); off, the files of
    before byte for byte; on, those gone and nothing else changed
    (on the three towers run both ways: each joint's outcome the same, the files with 413 plates fewer — the earlier ones); the run's time the same within the measurement (three towers: 1 461 s against 1 517 s of CPU, the clashes counted once more).
  - [x] (2026-11-29) **Decision 28 in the windows and the command
    line**: Lay out joints' preview, Review the joints left and
    `ohl-structure-layout run` / `left` give the joints whole as a share
    of the joints the layout can lay out, the joints with nothing to lay
    out counted apart and said (`left_reasons::WholeShare`,
    `ReviewList::nothing`): on the eight private towers 3 420 of
    6 365 (53.7 %), 487 apart. A test now covers
    `first_end_flat` (decision 20's setting, off).
  - [x] (2026-11-29) **The count read again with decisions 19, 20 and
    28** (the eight private towers, 6 852 joints): **3 420 joints whole
    of the 6 365 the layout can lay out** (decision 28: the 487 with
    nothing to lay out — 329 where only built-up members end, 158 where
    every member runs on or nothing bolts — counted apart, neither
    whole nor left); before decision 19: 3 473 of 6 365. What decision
    19 moved: the family "a leg off the flange it bolts onto" grows by
    the ends no longer pulled in (176 ends, 41 joints; about 110 of the
    ends at built-up members: decision 31 reaches them); the ranking of
    the families is unchanged — a leg off the flange, built-up members,
    a plate that cannot be held, refused after writing, the inner face.
    (The windows and the command line show this share since 2026-11-29:
    the item above.)
  - [x] (2026-11-29) **Where the missing half is, counted** (no code;
    the eight private towers as the shared bolt left them: 6 852 joints,
    3 473 whole). Of the 3 379 not whole, 487 have nothing the layout
    lays out (329 where only built-up members end, 158 where every
    member runs on or nothing bolts) and are never in the list of joints
    left: **the list a person checks is 2 892 joints** (2 074 written
    with something left, 818 not written). The joints a cause is the
    only one for / shares with others: a leg off the flange it bolts
    onto that no turn lays flat at both ends 571 / 733 (2 504 ends:
    1 091 more than 20° off — 665 of them members of a horizontal plan
    arriving at a leg or a face member, the only cause at 233 joints —,
    744 between 5° and 10°); built-up members 576 / 141 (an end bolting
    onto one 247, only built-up members there 329); a plate that cannot
    get its holding bolts 261 / 443; flat, but on the flange's inner
    face towards the other leg 223 / 232; refused after writing (a
    clash, bolts off the steel, a partner losing a bolt) 174 / 300; its
    plate would run into another part 71 / 357; bolts drawn where the
    end bolts onto nothing 129 / 142; nothing to lay out 158; a clash
    left 83; more pull-back than the longest 26 / 78; too short 0 / 90;
    through a splice cover 20 / 15. What kept the light ends left from
    lapping: another light end in the **same face** at 1 820 ends (every
    reason of 430 joints: stacking, decision 25), the heel or a bolt or a
    plate in the plane 1 005 (220 joints, a third the heel: clipped
    corners), steel behind the face 631 (145), a light end on the
    **other** face 450 (85 joints: the shared bolt widened), a bolt
    already there 308 (64). **So the approved items not yet built
    (the shared bolt widened, clipped corners, one basis for the
    distances) reach at most 150 to 200 joints together; the large
    groups are answered and coming (stacking as a practice option: at
    most 430; the checks choosing a thickness) or are forms the layout
    does not make yet** — built-up members (J6's rest: 576), a level
    plate for a plan's members (233), the half turns weighed as a sum
    over a member's joints (about 300), ends where nothing runs through
    (129): decisions 28 to 31.

  - [x] (2026-12-03) **A plan's level end onto a horizontal a few
    degrees out of its plane (decision 29, first part)**
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plans-level-end-onto-a-horizontal-a-few-degrees-out-of-its-plane-decision-29-first-part)).
    Counted first on the eight private towers: 635 level ends are left
    more than 20° off the flange they would bolt onto, at 461 joints (the
    only cause at 214); a member with a level flange meets nearly all of
    them — at 242 ends two or more within 2° of the end's axis, at 175
    one within 2° and another within 10°, at 128 the nearest 2° to 5°
    out, at 88 5° to 10° out. Traced on two towers (99 ends): 44 never
    got a name by their plane (32 of them: a horizontal ending there 2°
    to 5° out — the slope of a tapered face), 55 were named and the plan
    with the name failed (a plate that would run into another part 29,
    the inner face 8, no welds 8, a clash after writing 5, others 5).
    Built: such an end is named onto a level single angle ending at the
    joint whose flange lies at most 10° out of its axis
    (`LayoutSettings::level_near`, `--level-near 10`; **off by
    default** for what was measured), its member's roll
    decided by its other ends; the plan lays it flat or onto a plate
    bent by as much, held by its own bolts, no weld; weighed joint by
    joint. Measured with 10°: joints whole 3 392 → 3 392 (none gained, none lost); 44 joints better (more ends at 24, as many ends on fewer plates at 20) and 38 worse (fewer ends at 19, as many on more plates at 19) — the weighing is joint by joint, and a member's roll decided anew moves its ends at its other joints; ends laid out 12 710 → 12 715, plates 4 966 → 4 996 (bent 527 → 554), clashes left after writing 182 → 190, the level ends left more than 20° off 635 → 616 (at 461 → 446 joints); the run's time unchanged (3 220 → 3 223 s of processor time). With 5°: the same files.
    No file format, check or plugin rule
    changed. Not built: the plate in the plan's plane itself for the
    ends whose plan with a name fails (open question 41); no picture
    yet (an invented corner the run lays out so is still to be found:
    on the simple corner of the tests the name is weighed and taken
    back).
  - [x] (2026-12-03) **A plate on a built-up member's angle held by
    its own bolts (decision 31, first part)**
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plate-on-a-built-up-members-angle-held-by-its-own-bolts-decision-31-first-part)).
    Counted first on the eight private towers: 485 ends are left
    because the member they bolt onto is built up, at 277 joints (the
    only cause at 138) — every such member's angles known, 306 ends
    onto two angles back to back, 179 onto a built-up leg —, and 329
    joints have only built-up members ending (584 ends, all two angles
    back to back; at 63 of them two built-up members only run on).
    Traced on two towers (143 ends, the plan with a plate on the angle
    against the plan without): 52 because that plate got no holding
    bolts (none were made onto a built-up member's angle, and a plate
    without them is not planned), 38 a plate into another part, 33
    laid out by the plan with the plate but that plan not kept, 12 a
    partner's bolt, 8 others. Built: such a plate — on the outer face
    of an angle of a built-up member whose angles are known — gets its
    own holding bolts through that angle's flange, as many as its
    members' bolts on the larger side, written as the plate's bolts
    onto the member and read on that angle
    (`LayoutSettings::built_up_holds`, on; `ohl-structure-layout run
    --no-built-up-holds`); the notes say NOT ON THE SAFE SIDE with its
    three parts (the force enters one angle; the stitch bolts and
    packing passing it on are not checked). Measured: joints whole 3 392 → 3 432 (64 gained, 24 lost); 224 joints better (more ends at 171, as many ends on fewer plates at 53; 75 written that were not) and 68 worse (fewer ends at 44, as many on more plates at 24; 7 no longer written); joints written 5 412 → 5 480; ends laid out 12 710 → 12 932 (282 gained, 60 lost); plates 4 966 → 5 124, of them with bolts of their own 4 472 → 4 697; clashes left after writing 182 → 202 (at 83 → 81 joints); the ends left because what they bolt onto is built up 485 → 263 (the only cause at 138 → 78 joints); the run's processor time 3 296 → 3 237 s (no more: within the scatter between two runs). **The 24 joints no longer whole**: at 16 an end laid out on such a plate runs into another part after writing and is taken back; at 7 a plate planned as a packing under bolts that pass through the flange is found held by nothing as written; at 1 a plate would run into another part.
    Off: the files of before byte for byte (two towers). No file
    format (version 35 stays), check or plugin rule changed. Not
    built: the rule weighed after writing (open question 43),
    built-up members arriving (open question 44), a plate joining
    ends where nothing runs through.
  - [x] (2026-12-03) **A plate on a built-up member's angle weighed
    by the run (decision 31; open question 43's recommendation, first
    half)**
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plate-on-a-built-up-members-angle-held-by-its-own-bolts-decision-31-first-part);
    `LayoutSettings::built_up_weighed`, on; `ohl-structure-layout run
    --built-up-unweighed`). The run's guard the plates between a
    built-up member's angles have — a joint written worse with such a
    plate than its plan without the rule lays out is planned again
    without it, and with it again where that lays out less — and, as
    for those plates, the members' turns chosen on plans without the
    rule. Traced first on two of the towers (the 40 joints laid out worse than before the rule, 13 of them no longer whole): 16 have no such plate in their plan at all — 12 of the 13 no longer whole among them: a member meeting them was turned otherwise, on plans that counted an end on such a plate as laid out —; 21 are laid out better than their own plan without the rule (what they lost against the step before lies in those turns too); 2 are laid out worse than their plan without the rule, at joints L1's guard had planned as today; 1 other. The guard alone changes nothing (the files
    the same byte for byte); the turns chosen without the rule do.
    Measured against the rule weighed in the plan only: joints whole 3 432 → 3 455 (23 gained, none lost); 69 joints better (more ends at 41, as many ends on fewer plates at 28) and 33 worse (fewer ends at 22, as many on more plates at 11); ends laid out 12 932 → 12 963, plates 5 124 → 5 112, clashes left after writing 202 → 210 (at 81 → 89 joints); the run's processor time 3 375 → 3 322 s (within the scatter between two runs). Against the step before the rule: joints whole 3 392 → 3 455 (64 gained, 1 lost, where it was 64 gained and 24 lost), 205 joints better and 5 worse (it was 224 and 68), ends laid out 12 710 → 12 963.
    No file format, check or plugin rule changed.
  - [x] (2026-12-03) **Built-up members arriving: counted before the
    form (decision 31, second part; open question 44)**
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#built-up-members-arriving-counted-before-the-form-decision-31-second-part-open-question-44)).
    Counted on the eight private towers by what lies in the plane of
    the gap of each built-up end (584 built-up ends at 258 joints, every one two angles back to back (at the other 71 of the 329 joints no built-up member ends at all: two of them run on through the joint at 63, four at 8)): the gap of another built-up member running on
    through the joint 118, of one ending there too 171, of one in line
    16; a flange's face in the gap's face 2; a flange parallel but
    beside the gap 157 (within 2° at 88); a flange in the gap itself 0;
    nothing parallel within 5° 120. The sections' gaps are 0 to 6.2 mm
    (0.4 to 0.8 of the angles' thickness: fitted to the section's
    properties on imported sections), so a gusset as thick as the gap
    would be thinner than the practice's least plate thickness (6 mm) at
    576 of the 584 ends — with the default practice the form as
    recommended reaches 4 ends and no joint (347 ends and 103 joints at
    best were any gap above 0 taken as it is). **The form is not built**:
    the gusset's thickness is a decision first (open question 44,
    rewritten), and the joint details draw no bolts of a built-up end
    yet. Built: an end left because it is no single angle says the gap
    between its two angles and whether a gusset in it would be thinner
    than the practice's least plate thickness
    (`joint_layout::no_single_angle`), and a member running on through a
    joint says so whatever its section (71 joints said "no single
    angle" before). Words only: the written files and the joints' counts
    of the eight towers the same byte for byte. No file format, check or
    plugin rule changed.
  - [x] (2026-12-03) **The joint's legs for the plates' hold rule: a
    steep bracing is none (open question 43, second half)**
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-joints-legs-for-the-plates-hold-rule-a-steep-bracing-is-none-open-question-43-second-half);
    `LayoutSettings::hold_class_legs`, on; `ohl-structure-layout run
    --hold-steep-as-legs`). Traced on two of the private towers, each
    plate the plan made that was then found held by nothing as written:
    329 such plates at 219 joints — and **every one** carried a member taken for a leg of the joint, none was a packing under bolts through the flange, none had the host's own end on it. The 331 "legs" on them: 255 bracing members, 70 redundants and 6 crossing members, each within 30° of vertical, with one bolt at 195 and two at 136; the plates lie on bracing members of an arm (291), the body (22) or the top (16), at joints none of the tower's legs reaches. The plan holds a plate
    without bolts of its own where a leg of the joint is on it, and the
    joint's legs are the members of class `leg`, else those within 30°
    of vertical: at an arm's joint a hanger or post. Built: for the hold
    rule a member whose own class is bracing, redundant or crossing is
    never the joint's leg — its plate gets its holding bolts like any
    other, or is not planned where it cannot. Measured on the eight
    private towers: joints whole 3 455 → 3 790 (335 gained, none lost; 59.5 % of the 6 365 joints the layout can lay out, 54.3 % before); 530 joints better (more ends at 485 — 92 of them written that were not —, as many ends on fewer plates at 45) and 28 worse (fewer ends at 17, as many on more plates at 11); joints written 5 483 → 5 570; ends laid out 12 963 → 13 633 (687 gained, 17 lost); plates 5 112 → 5 522, of them with bolts of their own 4 664 → 5 098; the ends taken back because their plate would be held by nothing as written 311 → 0 (at 291 joints, the only cause at 99); the ends whose plate cannot get its holding bolts 676 → 587; clashes left after writing 210 → 257 (at 89 → 116 joints: each of the 27 joints more lays out more ends than before and was not whole before); the run's processor time 3 353 → 3 302 s (within the scatter between two runs).
    Off: the files of before byte for byte (two towers). No file
    format, check or plugin rule changed.
  - [x] (2026-12-03) **A refused turn weighed once more as a sum over
    the member's joints (decision 30)**
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-refused-turn-weighed-once-more-as-a-sum-over-the-members-joints-decision-30);
    `LayoutSettings::flange_sum`, off; `ohl-structure-layout run
    --flange-sum`). A member left with an end whose outstanding leg
    points into the flange because no turn left each of its joints no
    worse is weighed once more member-wide: a turn is kept where the
    joints the member reaches lay out more member ends in all and no
    joint that was whole (counted honestly) is lost, no joint
    elsewhere is laid out worse where a member turned otherwise meets
    them, and the turns so kept still pass laid out together; only
    where the roll is the program's; each member once (its row says
    so). Measured: a turn was kept as a sum at 7 members on 2 of the 8 towers (of the roughly 600 members the weighing left without a turn: with most of them a turn lays out no more ends at all, so the sum has nothing to weigh); joints whole 3 455 → 3 457 (2 gained, none lost); 31 joints better (more ends at 19, as many ends on fewer plates at 12) and 9 worse (fewer ends at 9); ends laid out 12 963 → 12 981 (27 gained, 9 lost), plates 5 112 → 5 120, clashes left after writing 210 at 89 joints as before; the run's processor time 3 322 → 4 156 s (a quarter more: every member left is laid out once more). The gain is small against the time, so the setting stays off by default (open question 45).
    **The same weighing for decision 29's first part**
    (`LayoutSettings::level_near_weighed`, on with `--level-near`;
    `--level-near-unweighed`): the tower laid out without the rule and
    with it before the run, a member so named kept only where its
    joints pass the same guard. Measured with 10°: 117 members weighed on the eight private towers, the names kept at 8 of them (all on one tower) and refused at 109 (the member's joints together lay out no more ends, or one of them is laid out worse); 8 joints better (more ends), none worse, joints whole 3 455 as before, ends laid out 12 963 → 12 971, plates 5 112 → 5 128, clashes left after writing 210 at 89 joints as before; the run's processor time 3 322 → 4 078 s (the tower is laid out twice more for the weighing).
    No file format, check or plugin rule changed.

  - [x] (2026-12-03) **The largest causes left traced: ends at most 5°
    off their flange, bolts joining nothing, clashes after writing, and
    the checks' side of the legs' fallback**
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#an-end-left-a-few-degrees-off-its-flange-which-rule-of-the-pull-in-refused-it)).
    *Ends at most 5° off* (251 joints where it is the only cause): none
    is refused by a clearance, a slot or a pack — the pull-in's own
    rules refuse them, most of all the decided limit of the end's own
    line (2°, `limits.pull_in_line_deg`: 344 of 636 such ends; every end
    left at 157 of the 251 joints), then forms not made (a built-up
    member's inner face), another end bolting onto the end, more than
    two bolts. Built: the row says the rule
    (`LayoutSettings::pull_refused_said`, on; words only). A wider
    limit is a practice value: open question 46. *Bolts joining
    nothing* (116 joints): 48 ends were 18° off a member running
    through and taken as pieces in line with it; the rest are hangers
    and posts the joint details take for the joint's leg (the core's
    fallback), pieces in line not confirmed one part, and legs' ends
    with no splice given. Built: an end is in line with the member it
    would bolt onto within 10°, the program's own angle
    (`LayoutSettings::end_in_line`; `ohl-structure-layout run
    --end-in-line 20` gives the run of before). Measured on the eight
    private towers: joints whole 3 790 → 3 829 (48 gained, 9 lost — 6 of them had been counted whole with an end that nothing joined, 3 are laid out worse; 60.2 % of the 6 365 joints the layout can lay out); 128 joints better, 23 worse; ends laid out 13 633 → 13 748; plates 5 522 → 5 557; bolts joining nothing the only cause at 116 → 68 joints; clashes left after writing 257 at 116 joints → 245 at 104; processor time 3 248 → 2 937 s (within the scatter).
    *Clashes after writing* (157 joints): on two towers 37 of 61 rows
    run into a member the plan of the plane does not place at the
    joint (one running on, a leg's other piece, one left as it is) —
    open question 47, built in the item below. *The checks' side of the legs'
    fallback*: traced only, no check changed — at 1 945 joints the
    checks take a steep bracing for the joint's leg; 753 such members
    ending at the joint get no riders' forces on their end bolts (1 715
    ends bolted onto them), 120 plates count as held by such a member's
    end, 4 plates' free length stops at its bolt: not on the safe
    side, open question 48. No file format, check or plugin rule
    changed.
  - [x] (2026-12-03) **Bent plates and plates' holding bolts placed
    clear of the joint's steel in the plan (open question 47)** — in
    active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#bent-plates-and-holding-bolts-placed-clear-of-the-joints-steel-in-the-plan-open-question-47)).
    Traced on two towers: a bent plate was tested only against the
    holes in its leg and the ends on that leg's face, and a flat
    plate's holding bolts never looked at a member in line with the one
    they bolt the plate onto (a leg's other piece nested behind the
    flange). Built (`LayoutSettings::solids_clear`, on;
    `ohl-structure-layout run --no-solids-clear` gives the run of
    before, byte for byte): a bent plate's two flats and its holding
    bolts keep clear of the members the plan does not move, their
    bolts, the hand's plates and what was laid out before; its holding
    bolts slide clear; its ends are pulled back 10 mm at a time up to
    the longest pull-back until it is clear, else it is not planned and
    the row says what it would run into; a flat plate's holding bolts
    keep their heads and nuts off the steel of a member in line.
    Measured on the eight private towers: joints whole 3 829 → 3 883 (54 gained, none lost; 61.0 % of the 6 365 joints the layout can lay out, 60.2 % before); 125 joints better and 41 worse (fewer ends at 28, none of them whole before; as many ends on more plates at 13, the 6 of them whole before still whole); joints written 5 575 → 5 588; ends laid out 13 748 → 13 830; plates 5 557 → 5 647 (bent 661 → 709, with bolts of their own 5 093 → 5 128); a clash after writing the only cause at 171 → 111 joints, a cause at 428 → 322; the run's processor time 3 057 → 2 676 s (12 % less: fewer plans are written, found clashing and planned again). No joint whole before is
    lost; the 28 joints with fewer ends were not whole before (16 are
    four mirrored joints on four towers where the nuts of the
    bracings' own bolts run into a leg's nested piece — said now
    instead of the holding bolts' heads). Clashes left after writing
    245 at 104 joints → 289 at 115 (11 joints not written before are
    written in part, each with the clashes of the members left as they
    are). Tried and not kept: the ends' own bolts kept clear of a
    nested piece in the plan (two towers: 4 joints whole gained, 6
    lost, 93 joints worse). *Plate against plate, and a plate against
    another plate's holding bolt* (63 rows on the eight towers after
    this step), traced on two towers: 13 of 18 rows are two flat
    plates that each hold themselves by bolts of their own on the same
    stretch of one member; the plate known to the plan with its
    outline grown round its holding bolts was tried and not kept (two
    towers: 1 joint whole gained, 7 lost, the rows hardly fewer) —
    the two plates want the same steel: open question 49. *The three
    joints an end 10° to 20° off a run lays out worse*, traced: a
    plan's one-bolt member 16.7° off another end no longer goes with
    it onto the run's plate (pulled back 227 mm) but is planned onto a
    bracing 26° off its flange and left; neither is clearly right,
    nothing changed. No file format, check, core or plugin rule
    changed.
  - [x] (2026-12-03) **A bent plate's flat held by as many bolts as its
    members have; the ends left on an inner face counted** — in active
    development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-bent-plates-flat-held-by-as-many-bolts-as-its-members-have-the-ends-left-on-an-inner-face-counted)).
    Counted: 576 ends at 369 joints left on the inner face of the
    flange they bolt onto (the only cause at 207) — the member bolted
    onto built up, no bent plate tried, 270 ends at 156 joints (the
    only cause at 98); the plate's flat, held by two bolts, would
    carry more member bolts 155 at 81 (64); the other leg too narrow
    for the holding bolts 85 at 82 (29); a plate of other ends on the
    other leg's face 24 at 15 (4); the flat into another part 20; the
    member bolted onto on a welded plate 14 (12); no clear place for
    the holding bolts 6; the bend 2. Built for the second, the
    layout's own limit (`LayoutSettings::bent_holds`, on;
    `ohl-structure-layout run --no-bent-holds` gives the run of
    before, byte for byte): the flat gets as many holding bolts as its
    members have bolts (decision 7), in one row along the angle's
    other leg, slid clear together. Measured on the eight private
    towers: joints whole 3 883 → 3 930 (48 gained, 1 lost; 61.7 % of the 6 365 joints the layout can lay out, 61.0 % before); 81 joints better and 4 worse (none of the 4 whole before); joints written 5 588 → 5 608; ends laid out 13 830 → 13 980; plates 5 647 → 5 795 (bent 709 → 779: 3 of the 70 more with three holding bolts, 20 with four, 47 with six); an end on the inner face the only cause at 207 → 151 joints, a cause at 369 → 303; the run's processor time 2 733 → 2 815 s (3 % more).
    The one joint lost is a neighbour's effect (a member's half turn
    kept at the joint at its end, laid out there with one more end,
    puts its leg under a holding bolt's head at the joint in the
    middle of the same member); clashes left after writing 289 at 115
    joints → 320 at 126 (10 joints not written before are written in
    part, each with the clashes of the members left as they are).
    What is left on an inner face needs a decision or a hand detail:
    open question 50. No file format, check, core or plugin rule
    changed.
  - [x] (2026-12-04) **A plate that cannot get its holding bolts: the
    test that refuses, said and counted** — in active development, not
    approved yet ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plate-that-cannot-get-its-holding-bolts-the-test-that-refuses-said-and-counted)).
    The row of an end left because its plate cannot get its holding
    bolts now names what refuses them — of the plate's outline, the
    start of the member's steel, the holes and bolts there, the
    members' legs, the seams, the steel standing over the face, the
    steel behind the flange and what is laid out after it, the fewest
    that refuse a row of places — for the plate as planned or, where
    it was grown along the member, for the grown plate (words only:
    the files otherwise the same byte for byte; the run's processor
    time 2 773 → 2 800 s). Counted on the eight private towers (577 ends, the
    only cause at 86 joints): inside the plate as planned a place is
    there but for the plate's outline at 173 ends, with one more test
    at 143 (the steel behind the flange 56, the holes 26, the member's
    start 22, the steel standing over the face 21, the seams 18), the
    plate shorter than the row at 80, three or more tests at 113; the
    grown plate was not tried at 280 (a plate stopping short of the
    work point) and at 235 no gauge line keeps the bolts' distance
    from the plate's edge along the member — traced: the plate lies on
    the inner face of a flange 45 to 60 mm wide, or is bounded by the
    seam of a plate bent from it; no fault of the search (open
    question 50 (b)). Two rules built and measured, **both off by
    default** (`LayoutSettings::hold_grown_wide`, `short_grown`;
    `ohl-structure-layout run --hold-grown-wide --short-grown`): the
    grown plate wider than the plate as planned where its bolts are,
    and a plate stopping short of the work point grown too (open
    question 41 (b)) — together: joints whole 3 930 → 3 889 (60 gained, 101 lost); 358 joints better and 323 worse; joints written 5 608 → 5 649; ends laid out 13 980 → 14 197; plates 5 795 → 6 144 (with bolts of their own 5 198 → 5 580); the ends left because their plate cannot get its holding bolts 577 → 373; clashes left after writing 320 at 126 joints → 308 at 122; the run's processor time 2 773 → 3 150 s. The joints lost have a
    holding bolt in a second plate on the same stretch of the member
    (open question 49) or under the leg of the member's other piece
    turned differently (the next item). No file format, check, core
    or plugin rule changed.
  - [x] (2026-12-04) **The pieces of one part are not turned alone** —
    in active development, not approved yet ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-pieces-of-one-part-are-not-turned-alone)).
    Traced: a member given as two pieces that are one part through a
    joint (`kind = "continuous"`: one piece of steel) was turned by
    the run at one piece only — the run kept the pieces it joins
    itself from its turns, not the pieces given one part in the file.
    Counted in the files of the step before on the eight private
    towers: of the 6 043 pairs of pieces said one part through a joint, 120 were written with two rolls (61 a half turn apart, 30 more within a degree of a half turn, 26 less than 1° apart, 2 between 1° and 5°, 1 a quarter turn; 90 bracing members, 30 redundant members); of the joints between the two pieces 96 were counted whole, 10 written but not whole, 14 not written. Built (`LayoutSettings::one_part_kept`, on;
    `ohl-structure-layout run --no-one-part-kept` gives the run
    before): neither piece is turned, with a note where a turn would
    have laid one flat. Measured against the step before: joints whole 3 930 → 3 897 (6 gained, 39 lost); 122 joints better and 150 worse; joints written 5 608 → 5 595; ends laid out 13 980 → 13 853; plates 5 795 → 5 631 (bent 779 → 739, with bolts of their own 5 198 → 5 084); clashes left after writing 320 at 126 joints → 268 at 111; the run's processor time 2 800 → 2 471 s; no
    such pair is written with two rolls any more. An honest loss: 33
    joints fewer counted whole, where 96 were counted whole with one
    piece of steel turned two ways. Step 1's two rules on top: joints whole 3 897 → 3 892 (51 gained, 56 lost; without this rule 60 gained, 101 lost), 343 joints better and 234 worse, ends laid out 13 853 → 14 108, plates 5 631 → 5 934, the ends left because their plate cannot get its holding bolts 586 → 379, clashes left after writing 268 at 111 joints → 236 at 95 — nearly even now; they stay off, the joints still lost having a grown plate that runs into a plate on the next member (open question 49's kind).
    Turning both pieces together was not built then (question 51: built
    2026-12-05, off by default, an item below). No
    file format, check, core or plugin rule changed.
  - [x] (2026-12-04) **The checks take the joint's legs by class**
    (the decision on question 48, its first part) — in active
    development, not approved yet ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-checks-take-the-joints-legs-by-class-the-decision-on-question-48)).
    Where a joint has no member of class leg, the checks no longer
    take a steep member of class bracing, redundant or crossing for
    its leg (`welds::check_legs`): the ends bolted onto such a member
    are added to its own end bolts (riders), a plate only its end
    would hold reads NOT CHECKED, NOT ON THE SAFE SIDE: held by
    nothing, and plate buckling's free length runs on past its bolts.
    Each checked by hand on an invented joint. Measured — the structure checks of the eight private towers as laid out by the step before, each with its one-case load table (ASCE 10-97): no member row of 17 285 changes; joint rows 26 898 → 27 491 — 1 557 new (a member's end bolts with the ends laid onto it 419 and its own steel there 419, holding bolts 189, bolts onto a member 131, said not checked 399), 964 no longer made (holding bolts counted through the steep member 486 and the bearing under them 478); of the 1 154 new rows with a usage 232 are above 1.0 (the largest 16.2); of the rows in both 482 change (477 up; 5 down, each a bolt whose force rises and turns to another edge) and 95 go above 1.0 that were not (the largest increase 0.04 → 40.2, a plate's holding bolts); 155 plates read held by nothing (71 of them counted as held by a steep member's end before, nothing said) and no row said not checked is lost; the checks' processor time 11.91 → 11.89 s. With SIA 263 the same rows are made and lost, 461 change (456 up), 108 go above 1.0 that were not; 12.81 → 12.98 s; the layout run: joints whole 3 897 → 3 897 (none gained, none lost), 1 joint better and none worse (plates 5 631 → 5 630), ends laid out 13 853 and clashes left after writing 268 at 111 joints as before, the run's processor time 2 471 → 2 473 s.
    The code plugins read the same groups and needed no change. No
    file format, core, interface or plugin rule changed. The core's
    part is not built (open question 52).

  - [x] (2026-12-04) **A plate's outline notched round a member
    standing in its thickness** (the decision on question 41, its part
    (a)) — in active development, not approved yet, **off by default**
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plates-outline-notched-round-a-member-standing-in-it-question-41-a)).
    Counted first on the eight private towers, at every plate the plan refuses because it would run into a part (380 ends left for it by the rows' classes; an upper bound — the holding bolts, the ends' own steel on the other face and the checks not tried): a notch round the parts, never under an end's own leg, would clear the outline of 122 ends; the plate on the flange's other face 24 as it is and 144 with a notch there too; either form 162; neither 214. Of the 48 level or named ends among them a notch reaches 26 and the other face as it is 5. At the 51 joints where it is the only cause a notch reaches every such end at 4, either form at 6. So the notch is built and the other face is not
    (`LayoutSettings::notch_plates`, `ohl-structure-layout run
    --notch-plates`): the member's footprint grown by half the gap
    taken out of the short outline — never under an end's own leg, no
    hole, the plate in one piece and on the flange, at most three, not
    where an end can be bolted directly; the outline written as a
    polygon that is no longer convex (no file change), read as such by
    the plate's solid, its clash pieces, its area and the checks (the
    section symmetric about the member's line at a notch, the free
    length past it: both conservative). Measured on the eight private towers (6 852 joints, one-case load tables) against the step before: with the notch on, joints whole 3 897 → 3 893 (none gained, 4 lost); 35 joints better and 8 worse; ends laid out 13 853 → 13 877; plates 5 630 → 5 629; the ends left because their plate would run into a part 415 → 314 (the only cause at 51 → 32 joints, a cause at 256 → 219), those left because their plate cannot get its holding bolts 586 → 683 (the only cause at 82 → 105 joints, a cause at 288 → 324); clashes left after writing 268 → 272; the run's processor time 2 508 → 2 473 s. A notched plate clears its member but mostly cannot then get its holding bolts: the member standing in it takes their place on the flange. A first form let the notch pass under an end's own leg (clear of its bolts' distances only): 227 ends fewer left for the plate's outline, 241 more for its holding bolts, 12 ends fewer laid out in all, 4 whole joints lost for 2 gained, and its plates' sections read 0 where a member's line passes through the notch — not kept. Without the rule "not where an end can be bolted directly": 4 whole joints lost, none gained, 41 joints better and 17 worse. Four ends at four joints of two towers lie on plates whose outline already had a corner turning inwards: their bolts were measured to the *line* of an edge beyond its end and said too near it; measured to the edge itself they keep their place (4 joints better, none worse, none whole more or fewer; each keeps a clash that is said). The structure checks of the eight towers as laid out before (ASCE 10-97, one case each): the same rows at seven towers (the eighth's earlier rows were of another layout and are not compared); no row reads a notched section; their processor time 11.89 → 11.94 s. On the towers laid out with the notch on, 19 check rows read a notched section.
    Off by default: no joint more is whole; next for these ends are
    the notched plate's holding bolts (question 41 (b) after question
    49). No before/after picture yet (no joint of the invented tower
    asks for a notch). No file format, core, interface or plugin rule
    changed.
  - [x] (2026-12-04) **Two plates on the two faces of one flange share
    one row of holding bolts** (the decision on question 49, form (a))
    — in active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#two-plates-on-the-two-faces-of-one-flange-share-one-row-of-holding-bolts-question-49-a)).
    Counted first: where two plates hold themselves on one member or
    its piece in line and are parallel, they lie on the two faces of
    one flange (outer and inner); side by side on one face is the
    smaller part. Built (`LayoutSettings::hold_shared`, on;
    `ohl-structure-layout run --no-hold-shared` gives the run before):
    a plate that needs bolts of its own takes the holding bolts of the
    plate on the flange's other face — at least as many as it asks —
    where each passes this plate's own tests, before a row of its own;
    both plates written with the same `[plate.leg_bolts]`, said. The
    joint details find the pair (`shared_hold`): one row drawn and
    counted, its grip through the three plies; the clash check takes
    it through both plates. The checks: each plate's holding group
    with its own force on its own shear plane, the flange's bearing
    under both plates' forces as a vector sum — checked by hand on an
    invented joint. Measured on the eight private towers (6 852 joints, one-case load tables) against the step before: joints whole 3 897 → 3 927 (30 gained, none lost; 61.7 % of the 6 365 joints the layout can lay out, 61.2 % before); 35 joints better and 3 worse (none of the 3 whole before); joints written 5 595 as before; ends laid out 13 857 → 13 889; plates 5 634 → 5 711 (bent 739 → 766, with bolts of their own 5 087 → 5 137); 36 pairs of plates are written on one row (34 rows of two bolts, 2 of four); a clash after writing the only cause at 109 → 85 joints (a cause at 188 → 189), a plate that cannot get its holding bolts the only cause at 82 joints as before (a cause at 288 → 285); clashes left after writing 272 at 115 joints as before; the run's processor time 2 474 → 2 530 s (2.3 % more). The structure checks of the eight towers (ASCE 10-97, one case each): on the layout of the step before every row is the same (eight of eight towers, compared row by row: no check changed where no row is shared); on the new layout 34 bearing rows say that two plates share their holding bolts; the checks' processor time 11.9 s before and after. Not built: form (b) (one plate for two planes
    side by side — fewer, and across pieces that are not one part it
    would act as a splice) and the before/after picture (no invented
    joint takes a shared row yet); a first row made longer for a
    second plate that asks more: built since (the item after next). Found on the way: the own bolts
    of a plate on an inner face were drawn from the outer face
    (open question 53 then; corrected in the next item). No file
    format, core, plugin interface or plugin rule changed.
  - [x] (2026-12-04) **The own bolts of a plate on a flange's inner
    face are drawn where the plate lies** (open question 53 of the
    item before: a correction of the joint details' geometry, not a
    design choice) — in active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plate-on-a-flanges-inner-face-its-own-bolts-drawn-where-it-lies)).
    Before, such a bolt was drawn from the flange's outer face as if
    the plate lay there: its head inside the plate, its nut clear of
    the outer face by the plate's thickness, and the clash check after
    writing tested it there. Now (`joints::plate_leg_arrival`,
    `held_inner`) its place lies on the face between flange and plate
    and its axis points out through the flange: the head on the outer
    face, the nut over the plate — the slab the layout always kept
    clear for it. Held to what they read before: the holes of one
    flange compared on its outer face (`held_hole`: the checks'
    bearing group, the run's test for overlapping holes), the groups'
    planes, a plate with only its own bolts on it. The checks read the
    new place where they measure from the plate to a holding bolt (a
    bent plate's lever to its hold, the plate's free length). Checked
    by hand on an invented joint. On the eight private towers, against the run before (the same code with the bolts drawn as before): joints whole 3 927 → 3 927 (none gained, none lost); two joints better and one worse, none of them whole (the worse one: a holding bolt's head is now found in a plate where two shanks were found before); member ends laid out 13 889 → 13 890; plates 5 711 → 5 710 (bent 766 as before, with their own bolts 5 137 → 5 136); clashes left 272 at 115 joints as before; the families of the joints not whole as before (leg off the flange 896 as only cause and 707 shared); the layout run's processor time 3 210 → 3 130 s, both measured with other work on the machine (about 2 530 s alone): no change beyond the scatter. The structure checks (ASCE 10-97, one-case tables, on the same laid-out files with the old and the new reading): members' rows 17 285, the same; joint rows 27 621 and 27 621, none only in one; the bearing rows the same; the usage differs in 58 rows — 30 rows of a member's bolts in a plate (the plate's free length; 12 up by at most 0.4 %, 18 down), 2 rows of holding bolts down, 26 rows of a bent plate's bend down (about 7.5 %: the lever to the hold) — none crosses 1.0; the words differ in 94 rows and 31 free-length notes (the free length to the nearest holding bolt, a millimetre either way); processor time 15.6 s both.
    One invented joint read differently with it (a leg in two pieces,
    the upper nested 150 mm into the lower, a diagonal on a plate on
    the lower piece's inner face): a run without the rule that keeps
    holding bolts clear of the joint's steel (`solids_clear`) found a
    holding bolt's head in the nested piece — a head drawn on the
    wrong side of the flange; drawn where it is, that run lays the
    joint out too. Its "before" picture in the user guide is taken
    out, the "after" picture made again; the rule and its measurement
    stand as they are.
    Found with it (question 54, traced and corrected in an item
    below): in that invented joint the plate lay on the inner face of
    the lower piece over the stretch where the nested piece's flange
    lies on the same face, and the clash check said nothing between
    plate and nested piece.
    No file format, core, plugin interface or plugin rule changed.
  - [x] (2026-12-04) **The shared row made longer where the second
    plate asks more bolts** (the decision on question 49, form (a):
    "as many as the larger of the two asks") — in active development,
    not approved yet, on by default
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#two-plates-on-the-two-faces-of-one-flange-share-one-row-of-holding-bolts-question-49-a)).
    Where the second plate of two on the faces of one flange asks more
    bolts than the first plate's row has and finds no row of its own,
    the joint is planned once more with the first plate asked for as
    many as the second needs (`LayoutSettings::hold_shared_more`;
    `ohl-structure-layout run --no-hold-shared-more` gives the run before); the second then takes that row. The plan again is kept
    only where it lays out more member ends and leaves no more members
    for a hand detail. Checked on an invented joint (a row asked
    longer has as many bolts as asked, one line, the same spacing).
    On the eight private towers, against the step before: joints whole 3 927 as before (none gained, none lost); three joints better (as many member ends or more on fewer plates), none worse; member ends laid out 13 890 → 13 891; plates 5 710 → 5 705; clashes left 272 at 115 joints as before; the layout run's processor time 3 130 → 3 100 s (both with other work on the machine): no cost beyond the scatter. **No pair of plates more shares a row.** Traced on one tower: in about two thirds of the plans made again the first plate's row comes as long as asked (2 → 4 bolts), but the second plate is one stopping short of the work point, shorter along the member than that row, and such a plate is not grown for holding bolts (`short_grown`, off by default: question 41 (b)); in most of the others the first plate finds no place for the longer row (8 or 9 bolts asked) and the first plan stands. Tried and not kept: a short plate grown along the member for the other face's row only — six joints with as many ends on fewer plates, none whole, no pair more written, the effect not traced to the row itself.
    Still no before/after picture: no invented joint takes a shared
    row (tried again: two diagonals on the two faces of a 100 mm leg's
    flange go onto one plate with both faces used, or each finds its
    own row on its side of the work point). Form (b) (one plate for
    two planes side by side) stays not built. No file format, core,
    plugin interface or plugin rule changed.
  - [x] (2026-12-04) **Question 41 (b)'s two rules and the notch
    measured again on top of the shared row** — nothing new built;
    all three stay **off by default**
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#question-41-bs-two-rules-and-the-notch-measured-again-2026-12-04)).
    On the eight private towers (6 852 joints, one-case load tables), each against the defaults of the step before (joints whole 3 927, member ends 13 891, plates 5 705, clashes left 272 at 115 joints, processor time 3 100 s; all runs with other work on the machine): **the notch alone** — joints whole 3 923 (none gained, 4 lost), 31 joints better and 8 worse, ends 13 911, plates 5 700, clashes left as before, processor time 3 084 s (no cost); **question 41 (b)'s two rules alone** (`hold_grown_wide`, `short_grown`) — joints whole 3 914 (49 gained, 62 lost), 331 joints better and 239 worse, joints written 5 595 → 5 631, ends 14 138, plates 6 001, clashes left 240 at 99 joints, processor time 3 247 s (+5 %); **all three together** — joints whole 3 913 (71 gained, 85 lost), 463 joints better and 278 worse, joints written 5 657, ends 14 198, plates 5 978, clashes left 272 at 115 joints, processor time 3 946 s (+27 %, above the speed rule's 10 %). When measured before the shared row and the bolts' corrected place, the two rules together gave 60 gained and 101 lost: the balance is better (−14 in place of −41) and still a loss of whole joints, and together with the notch the run is too slow.
    The rule to turn them on (a gain together without losing a whole
    joint, or each loss honest and said, within the speed rule) is not
    met. Next for question 41: the lost joints read one by one (which
    grown plate's bolts or outline clash after writing), before the
    rules are measured again. No before/after picture of a notch: no
    joint of the invented tower asks for one (tried again with a face
    diagonal passing a horizontal's level leg).

  - [x] (2026-12-04) **The gusset between a built-up member's angles
    at the practice's thickness; a built-up end astride it (question
    44, first form)** — in active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-gusset-between-a-built-up-members-angles-at-the-practices-thickness-a-built-up-end-astride-it-question-44-first-form);
    `LayoutSettings::gusset_practice`, on; `ohl-structure-layout run
    --no-gusset-practice` gives the run of before, byte for byte on two
    towers). A member of two angles back to back running on through a
    joint is planned with its angles as far apart as the plate the
    practice gives its legs where its section's gap is thinner: the
    plate between its angles (L15) is that thick, no longer refused
    for a thin gap. A built-up member ending across such a gap, its
    backs in the planes of that member's backs, is laid out as one of
    its angles astride the gusset — the other its mirror image on the
    other face, the bolts through angle, gusset and angle (the grip
    through all three, two shear planes worked out, bearing on one leg
    with the whole force: conservative), onto a plate only. The joint
    details read both from the file as written (a plate `between`
    thicker than the gap; a built-up end `onto` a plate) and say at
    each member that its angles are taken that far apart at the joint,
    proposing the section's real gap; the section, the member's check
    and the analysis are not touched. Measured on the eight private
    towers against the step before: joints whole 3 927 → 4 053 (126 gained, none lost; 63.7 % of the 6 365 joints the layout can lay out, 61.7 % before); 223 joints better and 17 worse (as many ends on more plates at 14, fewer ends at 3; none of the 17 was whole; at 12 of them a member of the joint is turned otherwise by the run's weighing — a neighbour's effect); joints written 5 595 → 5 778; ends laid out 13 891 → 14 244; plates 5 705 → 5 908 (bent 763 → 751, with bolts of their own 5 134 → 5 223); plates between a built-up member's angles 278 → 431, of them thicker than their member's section gap 0 → 299, at 291 joints (by thickness now: 6 mm 139, 7 mm 34, 8 mm 84, 9 mm 28, 10 mm 54, 14 to 14.6 mm 92); built-up ends astride a gusset 0 → 26, at 22 joints; clashes left after writing 272 at 115 joints → 290 at 124 (183 joints more are written, each with the clashes of the members left as they are); the run's processor time 3 236 → 3 126 s (no more: within the scatter between two runs, both with other work on the machine); the structure checks of the eight towers as laid out 15.6 → 15.5 s (their rows 44 960 → 45 184; the rows of the files of before are the same with this code, 8 of 8 files).
    Most of the gain is single angles across a thin gap, which the plate between now takes: an end on a flange's inner face is the only cause at 166 → 84 joints (a cause at 325 → 195; 495 → 270 ends), built-up members at 316 → 267 (a cause at 389 → 331; 504 → 407 ends). Of the 118 built-up ends counted for the first form, 18 were on a plate after that step; why the others were not is traced in a later item, "Question 44, first form: traced" (a member of two angles in a cross running on). A plate running into a part is the only cause at 51 → 83 joints and a plate not held at 82 → 94: joints that had other causes before. In the run before, 130 of the 278 plates between were thinner than 6 mm (2.9 to 5.8 mm) although the practice's least thickness holds there. **Traced (2026-12-04):** none of them was made by that run — all 130 stand at joints the run did not write, the layout of an earlier run kept as it was (each exactly as thick as its section's gap, on members of two angles back to back with legs 5 to 8 mm thick; the same plates with the same thickness are in the run's input files). With the rule those joints are laid out again and none is left.
    No file format (version 35 stays), check, core, interface or plugin
    rule changed: the code plugins get the end's bolt group as plies
    and shear planes from the joint checks, no field of theirs names
    an angle. **Still to build of questions 44 and 50 (a):** the
    second form (the gusset on a flange beside the gap, 88 ends), the
    third (built-up ends meeting where nothing runs on, 171), the
    bent plate round a built-up member's angle with `[plate.leg_bolts]`
    naming the angle (structure file version 36, not taken yet); open
    question 55.

  - [x] (2026-12-04) **A plate against a member lapping the one it
    lies on (question 54)** — in active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plate-against-a-member-lapping-the-one-it-lies-on-question-54)).
    Traced by hand on the invented nested leg joint: plate and nested
    piece's flange share 44 mm across the flange, the 150 mm of the lap
    and the plate's whole thickness; the clash check's pieces are these
    solids, but the pair was never tested — a plate was excused against
    every member in line with the one it lies on. **A real gap, closed:**
    the excuse holds only where the two members meet end to end, not
    where they lap (`clash::laps`); the plan keeps a plate's outline
    clear of a member lapping its own (`LayoutSettings::lapped_clear`,
    on; `ohl-structure-layout run --no-lapped-clear` plans as before).
    The invented joint is laid out with the plate on the outer face,
    whole; its picture in the user guide is made again. Measured on the
    eight private towers: in the files of the step before 16 plates lay
    in a lapped piece, at 10 joints of five towers (1.9 to 8.0 mm deep),
    none of the joints counted whole; with the check alone the run takes
    the leg's lapped end back at those 10 joints, every total as before;
    with the plan's rule, against the step before: joints whole 4 053 → 4 053 (none gained, none lost); 9 joints better and 14 worse, none of them whole (13 with fewer ends, 1 with as many ends on more plates); joints written 5 778 → 5 785; ends laid out 14 244 → 14 235; plates 5 908 → 5 912 (bent 751 → 749, with bolts of their own 5 223 → 5 228); clashes left after writing 290 at 124 joints, as before; the run's processor time 3 177 → 3 293 s (3 216 s with the check's correction alone): within the scatter of runs beside other work.
    No file format, structure check, core, interface or plugin rule
    changed; the structure checks were not run again.

  - [x] (2026-12-04) **Question 44, first form: traced; a built-up
    end astride the gusset in the gap of a member of two angles in a
    cross** — in active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-gusset-between-a-built-up-members-angles-at-the-practices-thickness-a-built-up-end-astride-it-question-44-first-form)).
    Traced: of the 118 built-up ends counted for the first form, 18
    were on a plate, 12 astride in the plan's view but left, and 88 lie
    across the gap of a member of two angles in a cross running on —
    the plan took a gusset's host only from two angles back to back.
    It now takes any built-up member running on (`astride::planner_view`;
    part of `gusset_practice`, no new setting). And the 130 plates
    between thinner than 6 mm of the run before: none made by that run,
    all at joints it did not write (an earlier run's layout kept).
    Measured on the eight private towers against the step before: joints whole 4 022 → 4 046 (24 gained, none lost); 52 joints better, none worse; joints written 5 806 → 5 852; ends laid out 14 254 → 14 342; plates 5 929 → 6 007 (bent 754 as before, with bolts of their own 5 235 → 5 311); clashes left after writing 324 at 145 joints → 316 at 137; the run's processor time 3 465 → 3 494 s (within the scatter); of the 118 ends, 50 are on a plate now, 40 left with a row for a hand detail, 24 as they are, 4 planned at a joint not written.
    No file format (version 35 stays), check, core, interface or
    plugin rule changed. **Not built** of question 44: the second form
    (the gusset on a flange beside the gap, 88 ends), the third
    (built-up ends meeting where nothing runs on, 171) and the bent
    plate round a built-up member's angle with `[plate.leg_bolts]`
    naming the angle (structure file version 36, not taken).

  - [x] (2026-12-05) **A part of several pieces turned as a whole
    (question 51)** — in active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-part-of-several-pieces-turned-as-a-whole-question-51);
    `LayoutSettings::one_part_together`, **off by default**;
    `ohl-structure-layout run --one-part-together` turns it on). The
    pieces of a member that are one part through a joint are turned
    together by one angle: the turn that lays an end flat worked out
    over every end of every piece, the half turn kept only where more
    of the pieces' ends are laid out; a part's turn refused where a
    joint of its pieces is planned with fewer ends and taken back where
    one is written with fewer, each said in the notes. A part with a
    piece drawn in the other sense is not turned (the core reads pieces
    as one part only with the same roll), said. Measured on the eight
    private towers, on against off: joints whole 4 077 → 4 090 (32 gained, 19 lost); 172 joints better and 135 worse; joints written 5 831 → 5 856; ends laid out 14 323 → 14 427; plates 5 990 → 6 082 (bent 749 → 779, with bolts of their own 5 304 → 5 362); clashes left after writing 282 at 116 joints → 308 at 131; the run's processor time 3 094 → 3 714 s (20 % more). Measured in three steps: with no test of the joints, the parts' turns lost more whole joints than they gained (39 gained, 70 lost — 32 of the lost: an end that had been on a bent plate now on a flat one whose holding bolt's head is found in another plate after writing); with the turn refused where a joint of the part is planned with fewer ends, and taken back where one is written with fewer ends than its plan without the turn and without bent plates, 35 gained and 53 lost; with that plan made with the bent plates, 32 gained and 19 lost.
    Off by default for the run's time and the 19 joints still lost
    (17 of them joints of a turned part's own pieces, where the run
    without the rule ends with more ends than the plan the test
    compares with; not traced yet): open question 56. A
    layout rule only: no file format, check, core, interface or plugin
    rule changed.

  - [x] (2026-12-05) **A built-up end astride a gusset: the member's
    own shear planes (question 55)** — in active development, not
    approved yet ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-built-up-end-astride-a-gusset-the-members-own-shear-planes-question-55)).
    A **core change**, decided 2026-12-05: the core's member ends
    (`member_ends::fills_gap`, read by `worked_planes`) take a plate an
    end of two angles back to back is bolted onto by one leg as filling
    its gap where it is no more than 2 mm thinner than the gap **or
    thicker** — the end astride it, its angles as far apart as the plate
    at the joint, as the joint details draw it: two shear planes worked
    out and proved, over the member's design data (said). A plate
    thinner by more than 2 mm stays one plane (packings, not counted —
    the recommendation's "whatever the section's gap" narrowed on the
    safe side). Read by the member's own check at level 4 (joint details
    taken), the member's capacity in Joint details and the plugins'
    `end_bolts` (no plugin rule or interface changed); the joint checks
    counted two already. Measured on the eight private towers as written
    with the defaults: 177 such ends at 140 joints, all onto a plate
    thicker than their gap (4 with one plane in their design data, 173
    with two); the structure checks as laid out (ASCE 10-97 and SIA 263,
    one-case load tables) the same rows, 8 of 8 files each — the members
    are checked in the simple form at level 3; the layout's written
    files the same byte for byte (24 of 24); the run's processor time
    3 218 → 3 221 s, the checks' 15.9 → 15.7 s. No file format change.
  - [x] (2026-12-05) **A part's pieces turned together as a last round
    (question 56)** — in active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-parts-pieces-turned-together-as-a-last-round-question-56);
    `LayoutSettings::one_part_together`, still **off by default**;
    `ohl-structure-layout run --one-part-together` turns it on). The
    rule of question 51 made right, as decided: the run without the
    parts' turns first, all of it; what it writes at each joint (ends
    laid out, clashes left, whole or not) is the floor; then one last
    round with the parts' turns on, only the joints of the parts a turn
    may help planned again (a piece said to lie off and not turned
    alone, or left where half a turn may clear it); a joint written
    below its floor takes back the turn of every part turned with a
    piece there (`LayoutSettings::parts_not_turned`) and the round is
    made again on the turned parts' joints, at most three rounds, else
    the run without the turns. Measured on the eight private towers, on
    against off, in one sitting: joints whole 4 093 → 4 114 (21 gained,
    **none lost**); 82 joints better and 20 worse (as many ends on more
    plates); joints written 5 876 → 5 895; ends laid out 14 361 →
    14 451; plates 6 080 → 6 139 (bent 775 → 774, with bolts of their
    own 5 374 → 5 430); clashes left after writing 335 at 145 joints,
    the same; a round kept on seven towers (76 parts, 191 joints
    planned again); the run's processor time 3 336 → 4 988 s (**50 %
    more**). A first form, every part with a piece left as a candidate,
    gained 16 whole joints with none lost at 106 % more time. Off by
    default: no whole joint lost, but the time far above a tenth — open
    question 62. With the rule off the files are the same byte for
    byte. A layout rule only: no file format, check, core, interface or
    plugin rule changed.
  - [x] (2026-12-06) **The parts' turns found first (question 62)** —
    in active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-parts-turns-found-first-question-62);
    `LayoutSettings::parts_turn_first`, **off by default**). Each
    candidate part's turn worked out first by the run's own turn choice,
    nothing written, and only the joints of the parts found laid out
    again in the last round: the same 21 joints gained (none lost) at
    20 % more processor time than the defaults (50 % before) — off, a
    setting for a last look. No file format, check, core, interface or
    plugin rule changed.
  - [x] (2026-12-06) **The turns weighed on plans without the growth
    (question 41 (b), second step)** — in active development, not
    approved yet ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-turns-weighed-on-plans-without-the-growth-question-41-b-second-step);
    `LayoutSettings::turns_without_growth`, on, acting only with
    `hold_grown_wide` / `short_grown`, both off by default — the
    defaults' files the same byte for byte). With the two rules:
    joints whole 4 093 → 4 120 (29 gained, 2 lost; as before 49 gained,
    62 lost), 277 joints better and 43 worse, ends laid out 14 361 →
    14 654, plates 6 080 → 6 268, clashes left after writing 335 at 145
    joints → 397 at 167, processor time 7.5 % more. A whole joint is
    still lost: the two rules stay off (open question 63). No file
    format, check, core, interface or plugin rule changed.
  - [x] (2026-12-07) **A plate bent by an end's few degrees on a
    built-up member's angle (question 60)** — in active development, not
    approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plate-bent-by-an-ends-few-degrees-on-a-built-up-members-angle-question-60);
    `LayoutSettings::tilted_built_up_holds`, **on**). Its flat, carrying
    only the bent plate, held by bolts of its own through the angle the
    end faces: joints whole 4 093 → 4 122 (29 gained, none lost) at
    2.6 % more processor time. Questions 59 and 58 not built yet.
  - [x] (2026-12-07) **The test that keeps a turn, read without the
    growth (question 63)** — built and measured, **not kept**
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-test-that-keeps-a-turn-read-without-the-growth-question-63)):
    with the two rules, joints whole 4 093 → 4 083 (29 gained, 39 lost)
    at 5.1 % more processor time — the turns it keeps are written with
    the growth all the same. The code as before; the two rules stay off
    (open question 64: a guard for the growth).
  - [x] (2026-12-08) **The guard for the growth (question 64)** — in
    active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-guard-for-the-growth-question-64);
    `LayoutSettings::grown_weighed`, on, acting only with
    `hold_grown_wide` / `short_grown`, both off by default — the
    defaults' files the same byte for byte). A joint written with a
    grown plate laying out fewer ends than its plan without the growth,
    or as many on more plates, planned again without it. With the two
    rules against the defaults: joints whole 4 122 → 4 149 (29 gained, 2
    lost — as without the guard), 286 joints better and 35 worse (51
    without it), processor time 19.6 % more (9.0 % without it). Question
    63's reading with the guard: 29 gained, 39 lost, not kept. A whole
    joint is still lost and the time above a tenth: the two rules stay
    off. No file format, check, core, interface or plugin rule changed.
  - [x] (2026-12-08) **An end whose leg's back faces away, on the
    flange's inner face (question 58)** — in active development, not
    approved yet ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#an-end-whose-legs-back-faces-away-from-the-face-it-is-planned-on-question-58);
    `LayoutSettings::back_to_inner_face`, **off by default** — the
    defaults' files the same byte for byte). With it, against the
    defaults: joints whole 4 122 → 4 123 (13 gained, 12 lost), 57 joints
    better and 22 worse, processor time 1.3 % less; each seated end NOT
    ON THE SAFE SIDE for its framing eccentricity. A whole joint is lost:
    off (open question 65). Question 59 counted (1 196 ends at 766
    joints), not built yet. No file format, check, core, interface or
    plugin rule changed. **On by default since question 65** (below).
  - [x] (2026-12-08) **The seat on the inner face kept through the plan,
    and the run's guard for it (question 65)** — in active development,
    not approved yet ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-seat-on-the-inner-face-traced-and-its-guard-question-65);
    `LayoutSettings::back_in_weighed`, on; `back_to_inner_face` **on by
    default** now, `--no-back-to-inner-face` gives the run before). Traced
    first: the plan itself left the end — two steps after question 58's
    comparison within the plan planned with the seat again and brought it
    back; they now plan without it where the plan without was kept. With
    the guard, against the defaults: joints whole 4 122 → 4 135 (13
    gained, **none lost**), 53 joints better and 6 worse, processor time
    0.7 % less — on by default. No file format, check, core, interface or
    plugin rule changed.
  - [x] (2026-12-08) **The joints lost with the turned flat traced
    (question 66, first step)** — in active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-six-joints-lost-with-the-turned-flat-traced-question-66);
    `LayoutSettings::tilted_over_heel`, **off by default** — the defaults'
    files the same byte for byte). Question 59's first form took an end
    on the inner face before the other flange, where a plate bent by its
    few degrees on a built-up member's angle lays it out; the turned flat
    is now tried last. With it on, against the defaults: joints whole
    4 135 → 4 135 (none lost), 30 joints better and 6 worse, processor
    time 3.2 % less. No file format, check, core, interface or plugin
    rule changed.
  - [x] (2026-12-08) **The far flat turned about the bent plate's own
    bend line (question 66)** — in active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-far-flat-turned-about-the-bent-plates-own-bend-line-question-66);
    `LayoutSettings::tilted_over_heel`, **off by default** — the defaults'
    files the same byte for byte). The end moved square onto the flat,
    its bolts by their distances along it; each such end NOT ON THE SAFE
    SIDE (the twist, the move). With it on, against the defaults: joints
    whole 4 135 → 4 175 (45 gained, 5 lost), 187 joints better and 25
    worse, 234 ends on a turned flat, processor time 3.5 % more. A whole
    joint is lost: off (open question 67). No file format, check, core,
    interface or plugin rule changed.
  - [x] (2026-12-09) **The run's guard for the turned flat, and its ends
    read where they are moved (question 67)** — in active development,
    not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-runs-guard-for-the-turned-flat-and-the-ends-read-where-they-are-moved-question-67);
    `LayoutSettings::turned_weighed` and `turned_solids`, on, acting only
    with `tilted_over_heel`, off by default — the defaults' files the same
    byte for byte). A joint written with an end on a turned flat that lays
    out fewer ends than its plan without it, or as many on more plates, is
    planned again without it (the guard's flags 8 → 9); the plan builds an
    end on a turned flat where it is moved square onto it and pulls it back
    until clear. Found: question 66's 44 more clashes are between members
    running through as one part, said once every end of their joint is
    laid out, not moved ends. With the turned flat on, against the
    defaults: joints whole 4 135 → 4 183 (53 gained, 5 lost — the same
    five), 184 joints better and 15 worse, processor time 6.3 % more. A
    whole joint is still lost: `tilted_over_heel` stays off. No file
    format, check, core, interface or plugin rule changed.
  - [x] (2026-12-09) **The move square onto the turned flat bounded
    (question 67)** — in active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-move-square-onto-the-turned-flat-bounded-question-67);
    `LayoutSettings::turned_move_max`, 10 mm, `turned_move_by_plate`,
    off; acting only with `tilted_over_heel`, off by default — the
    defaults' files the same byte for byte). An end needing a larger move
    is left, said. Measured with the turned flat on: 10 mm alone 4 186
    joints whole (53 gained, 2 lost), 166 better and 12 worse, 3.3 % more
    processor time than the defaults; the smaller of 10 mm and the plate's
    thickness 4 176 (43 gained, 2 lost) — 10 mm alone kept (the decision's
    rule). No file format, check, core, interface or plugin rule changed.
  - [x] (2026-12-09) **`tilted_over_heel` measured again (question 67)**:
    with the guard, the ends read where moved and the move's bound,
    against the defaults 4 186 joints whole (53 gained, 2 lost), 166
    better and 12 worse, processor time 3.3 % more; a whole joint is lost,
    so it stays off (question 63's rule); the run's turn weighing looked
    at, not built (open question 68).
  - [x] (2026-12-09) **A turn by a turned flat weighed by whole joints
    first (question 68)** — in active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-turn-by-a-turned-flat-weighed-by-whole-joints-first-question-68);
    `LayoutSettings::turned_whole_first`, on, acting only with
    `tilted_over_heel` — the defaults' files the same byte for byte). A
    turn the run keeps for a member with an end on a turned flat at one of
    its joints, a joint of it not whole, is weighed by whole joints first:
    the run made again without such turns, and a turn whose member's
    joints are then whole more often taken back, said. With the turned
    flat on, against the defaults: joints whole 4 135 → 4 188 (53 gained,
    **none lost**), 166 joints better and 10 worse, 60 turns weighed and 4
    taken back, processor time 8.1 % more (3.6 % more than without the
    rule). No file format, check, core, interface or plugin rule changed.
  - [x] (2026-12-09) **The turned flat on by default (question 68)** —
    in active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-turned-flat-on-by-default-question-68);
    `LayoutSettings::tilted_over_heel`, **on**; `ohl-structure-layout run
    --no-tilted-over-heel` gives the run before). Question 63's rule met:
    against the earlier defaults no joint whole lost (4 135 → 4 188, 53
    gained), processor time 7.1 % more (a second sitting; 8.1 % in the
    first). The new defaults' files are the measured run's byte for byte.
  - [x] (2026-12-09) **An end with its back away, leaving over the heel,
    onto the turned flat (question 69)** — in active development, not
    approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#an-end-with-its-back-away-leaving-over-the-heel-onto-the-turned-flat-question-69);
    `LayoutSettings::back_over_heel`, **off by default**;
    `ohl-structure-layout run --back-over-heel` turns it on — the
    defaults' files the same byte for byte). Against the defaults: joints
    whole 4 188 → 4 228 (40 gained, none lost), processor time 5.6 % more;
    kept off until open question 70's fix. Measured again with that fix
    (2026-12-09): 40 gained, none lost, 5.1 % more time, no edge or end
    distance failing anew — still off (33 rows failing anew asked by the
    forces or at ends left for a hand detail; open question 71). By
    question 71's rule (2026-12-10): 40 gained, none lost, 5.5 % more
    time, but 8 rows the geometry decides fail anew (a plate's end
    distance at a holding bolt, 20.9 mm against 21 mm) — still off; open
    question 73. No file format, check, core, interface or plugin rule
    changed.
  - [x] (2026-12-09) **The turned flat's plate keeps the checks'
    distances (question 70)** — in active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-turned-flats-plate-keeps-the-checks-distances-question-70);
    `LayoutSettings::turned_plate_distances`, **on**;
    `ohl-structure-layout run --no-turned-plate-distances` gives the run
    before — the defaults' files the same byte for byte but for question
    67's message, its runs of spaces mended). Joints whole 4 188 → 4 188
    (none lost), processor time 1.9 % more; the structure checks' edge and
    end distances failing anew in turned flats' plates 78 → 0, the
    members' rows unchanged. No file format, check, core, interface or
    plugin rule changed.
  - [x] (2026-12-09) **The checks' rows at ends left for a hand detail
    (question 72)** — in active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-groups.md#a-row-at-an-end-left-for-a-hand-detail-question-72);
    `ohl_structure_link::hand_rows`). A joint check's row at a member end
    the layout left for a hand detail (its default drawing read) says
    "left for a hand detail", keeps its result and is counted apart in
    the results, Joint details, the report and `ohl-structure-report`.
    On the eight private towers: 4 724 of 29 523 plate rows at such ends, 1
    984 of the 4 263 failing (1 744 of them not fitting as assumed); the rows
    otherwise the same byte for byte. No file format, layout, core or plugin
    rule changed.
  - [x] (2026-12-05) **Question 41 (b), first step: a grown plate kept
    to the side that is clear** — in active development, not approved
    yet ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-grown-plate-kept-to-the-side-that-is-clear-question-41-b-first-step);
    `LayoutSettings::grown_clear`, **off by default**;
    `ohl-structure-layout run --hold-grown-wide --short-grown
    --grown-clear` turns it on with the two rules). A plate grown by
    the two rules of (b) grows along its member each way only as far
    as the outline its holding bolts could be drawn with stays clear
    of the joint's members and the plates laid out before it (found
    to 2 mm), not at all where neither way is clear; the plates
    planned after it keep clear of its grown outline. Measured on the
    eight private towers against the defaults (4 093 whole): the two
    rules alone 4 080 (49 gained, 62 lost); with `grown_clear` 4 041
    (41 gained, 93 lost; against the two rules alone 8 gained, 47
    lost — at 22 a plate refused in the plan for running into a part,
    at 22 two plates or a plate and a holding bolt's head still
    running into each other after writing); 410 joints better and 274
    worse; joints written 5 876 → 5 940; ends laid out 14 361 →
    14 613; plates 6 080 → 6 313; clashes left after writing 335 at
    145 joints → 395 at 169; the run's processor time 4 050 → 4 203 s
    (4 % more, side by side with the defaults). Off: it loses more
    whole joints than the two rules alone. At 60 of the 62 joints the
    two rules lose, an end is turned otherwise than without them: the
    growth is not where they lose, the turns are (question 41 (b)'s
    second step). A layout rule only: no file format, check, core,
    interface or plugin rule changed.
  - [x] (2026-12-05) **Question 39, the decided part: the words of the
    plates still failing, and a flat plate no listed thickness makes
    pass left for a hand detail** — in active development, not
    approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-plate-buckling-rows-that-seemed-not-to-change-with-the-thickness-question-39)).
    No check changed. Where a thicker plate's rows carry no plate
    buckling entry, the step says which check governs them there
    instead of "its rows do not change with its thickness"; a flat
    plate whose plate buckling row fails at the thickest listed
    thickness is no longer kept: its ends are left for a hand detail
    with the reason (`PlanCtx::by_hand`), as a bent plate's bend is.
    Measured on the eight private towers against the step before: joints whole 4 095 → 4 093 (none gained, 2 lost); no joint better and 30 worse — at every one of the 30 an end is left for a hand detail by this rule; joints written 5 898 → 5 876; ends laid out 14 438 → 14 361; plates 6 111 → 6 080; clashes left after writing 338 at 150 joints → 335 at 145; 106 ends left for a hand detail by the rule; plates still failing as written 207 → 171; the run's processor time 3 982 → 4 002 s (0.5 % more, the two runs side by side tower by tower: within the scatter); of the plates still failing that the notes list (at most 12 a tower; 84 listed), none says any more that its rows do not change: at 20 mm the end distance in the plate governs 47 (ASCE 10-97 4.5.1, Eq. 4.5-3), the plate's net section 37; 28 of them pass there, 56 fail.
  - [x] (2026-12-05) **A built-up end astride a gusset on a flange's
    face (question 44's second form)** — in active development, not
    approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-built-up-end-astride-a-gusset-on-a-flanges-face-question-44-second-form);
    `LayoutSettings::astride_face`, on; `ohl-structure-layout run
    --no-astride-face` gives the run before, byte for byte). A member
    of two angles back to back ending with its backs parallel to a
    flange of what it bolts onto (no gap of a built-up member in their
    plane) goes astride a plate on that flange's outer face held by
    bolts of its own: one angle on the plate's far face, the other in
    the flange's plane, the end pulled back until that angle lies past
    the flange's toe by half the gap; it must leave the joint over the
    toe. No file format, check, interface or plugin rule changed (the
    connection record's fields carry it, the joint details read an end
    onto any plate astride it). Measured on the eight private towers
    against the step before: joints whole 4 087 → 4 095 (8 gained, none lost); 83 joints better and 2 worse; joints written 5 843 → 5 898; ends laid out 14 347 → 14 438; plates 6 043 → 6 111 (with bolts of their own 5 313 → 5 387); clashes left after writing 292 at 118 joints → 338 at 150 — the 32 joints more are joints now written with every end laid out where two other parts of the joint, which the run does not lay out, run 4 to 7 mm into each other (not counted whole, as before when they were not written); the run's processor time 3 596 → 3 635 s (1 % more, the two runs side by side tower by tower: within the scatter).
    Not tried at 318 ends because the angle the plan reads lies on the
    flange's inner face — open question 57.
  - [x] (2026-12-05) **A plate bent round an angle of a built-up
    member (question 50 (a)); question 44's second and third forms
    traced** — in active development, not approved yet
    ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plate-bent-round-an-angle-of-a-built-up-member-question-50-a);
    `LayoutSettings::bent_built_up`, on; `ohl-structure-layout run
    --no-bent-built-up` gives the run before). `[plate.leg_bolts]` may
    name the angle of a built-up member its bolts pass through
    (`angle`, counted from 1; **structure file version 36**, written
    only where a plate's bolts name one — a core change, approved with
    the decision: additive, older files read unchanged, tested); the
    joint details draw the bolts through that angle whatever the plate
    carries. An end on the inner face of the leg of the angle facing it,
    running towards that angle's other leg, goes onto a plate bent round
    that leg as on a single angle, its flat held by bolts naming the
    angle — NOT ON THE SAFE SIDE, said for each plate (the stitch bolts
    and packing not checked). Measured on the eight private towers
    against the step before: joints whole 4 077 → 4 087 (10 gained, none lost); 14 joints better and 8 worse; joints written 5 831 → 5 843; ends laid out 14 323 → 14 347; plates 5 990 → 6 043 (bent 749 → 780, with bolts of their own 5 304 → 5 326); clashes left after writing 282 at 116 joints → 292 at 118; the run's processor time 4 730 → 5 171 s (9 % more, both runs beside other work on the machine); timed again on a quiet machine (2026-12-05: both runs in one sitting, tower by tower side by side, nothing else running): 3 972 → 3 960 s of processor time on the eight towers (0.3 % less; each tower within ±5 %, the scatter between two runs) — no time added, the rule stays on.
    31 plates' bolts name an angle; of the 117 ends left on a built-up
    member's inner face before, 22 are laid out — most of the others
    lie a few degrees off the flange, which the bent plate does not
    follow. **Question 44's second and third forms traced** (nothing
    built): 199 joints are not whole only because of built-up ends
    (417 ends); something runs on at every one (a single angle at 140,
    a built-up member at 59), so the third form as decided reaches none
    of them; the second form (the gusset on a flange's face beside the
    gap) needs an end whose inner angle lies in the flange's own plane
    to stop short of the flange's edge — a new form of the plan and of
    the joint details, no new file field. No check, interface or
    plugin rule changed; no plugin reads `[plate.leg_bolts]`.

  **Decisions.** The review's ten points (approved 2026-11-28, see
  above): (1) lap first — a light end slid along its own line onto the
  flange (first half, built), the gauge-line move with the shared bolt
  (second half, built with 2); (2) one bolt through two light ends and
  the flange between them (built); (3) a least plate thickness of 6 mm
  (built); (4) the code's force-free minimum distances plus a fabrication
  tolerance, one basis everywhere (not built); (5) ends up to 5° off their
  flange bolted flat (built; narrowed by decision 19); (6) no plates
  welded in a member's own plane (built); (7) holding bolts as many as the
  members' bolts on the larger side (built); (8) an end's first bolt on a
  plate within 28.9 plate thicknesses of the work point (built);
  (9) clipped corners (not built); (10) honest counts (built).

  The questions asked as the work was measured — 1 to 12 on 2026-11-28,
  13 to 36 on 2026-11-29 — were decided in four lines:

  **Decision (2026-11-29)**, on questions 13 to 27: *"25 ok 23 ok 21 ok
  and write it in the theory it will need to be adapted based on the
  codes plugins 22 ok 19 how is it in practice? I feel like we should
  have a plate in such cases. 20 it should make one end flat and use a
  construction with plates at the other. Mostly from the feet up to
  the arm's end. If I'm understanding the point correctly. 16 can be
  removed if approved. Rest as recommended"*
  ([decision log](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-29-decisions-the-joint-layouts-questions-13-to-27-l34)).
  "Rest as recommended" is read as covering the earlier questions 1 to
  12 too. Where what follows is a reading of the words, it says so.

  **Decision (2026-11-29)**, on question 20's open point: *"For 20 ok for
  2 to 5 degrees to bolt it flat"*.

  **Decision (2026-11-29)**, on questions 28 to 31: *"28 to 31 ok as
  recommended"*.

  **Decision (2026-11-29)**, on questions 34 to 36: *"34 to 36 ok as
  recommended"*.

  1. **Honest counts lower the share whole.** On files with many plates
     the share of joints whole falls a great deal (the plates were never
     held; nothing got worse). Recommended: keep on; judge the layout by
     the new count only. **Decision (2026-11-29):** accepted as built.
  2. **One holding bolt counts as held.** A plate with at least one
     holding bolt counts as held (whether the bolts are enough is the
     joint checks' question until step 3 gives as many as the members'
     bolts). Recommended: accept until step 3. Step 3 is built and on by
     default since 2026-11-29.
  3. **A plate carrying every end is the joint.** Where every member end
     of a joint is on one plate the plate counts as the joint itself
     (held). Recommended: accept (nothing else to be held to); such
     joints could still be listed for review. **Decision (2026-11-29):**
     accepted as recommended.
  4. **Where a lapped end's bolts go.** Lapping slides the end along its
     own line and puts the middle of its bolts on the middle of the
     flange's usable band (about the usual back mark), not at the least
     distances. Recommended: keep; give the shop's gauge table in the
     detailing practice later (the review's C5). **Decision
     (2026-11-29):** accepted as recommended.
  5. **At most two bolts, never a leg.** An end may be lapped with at
     most two bolts, never a leg (the program's default). Recommended:
     keep 2 until the shared bolt and the clip are built, then measure 3.
     **Decision (2026-11-29):** accepted as recommended.
  6. **No overhang past the heel.** A lapped end's steel stops at the
     heel on the outer face. Recommended: keep until clipped corners are
     built; an overhang of the heel on the outer face then as a practice
     setting. **Decision (2026-11-29):** accepted as recommended.
  7. **The bending of the member bolted onto.** The bending from bolts
     lying off its centroid line is not in the analysis (true of every
     end bolted directly, before L34 too; said in the theory and the
     safe-side page with its three parts). Recommended: accept as the
     codes' usual framing condition for light ends; a hand check where
     one end's force is large. **Decision (2026-11-29):** accepted as
     recommended.
  8. **The order of the rest.** Recommended: the plates' rules (7, 3, 8,
     6: they decide which plates are left at all), then the gauge-line
     move with the shared bolt (1b, 2), clips (9), ends bolted flat (5),
     the one basis for distances (4). Followed: the plates' rules, the
     shared bolt and the ends bolted flat are built; clips and the one
     basis are still to build.
  9. **"The larger side" for the holding bolts** (asked 2026-11-28):
     taken as the side of the line of the member the plate lies on, a
     K's two diagonals together, the count a floor also where loads
     exist. Recommended: accept; the joint checks decide on top with the
     forces. **Decision (2026-11-29):** accepted as recommended.
  10. **Step 3's rules on.** Built but off until measured, although
      approved on. Recommended: measure on the eight towers next and turn
      them on with the detailing practice's defaults in the same step.
      Done 2026-11-29: the rules are on.
  11. **Flat plates beside welded or bent plates.** A flat plate with
      nothing on it but welded or bent plates rarely finds room for its
      holding bolts beside their seams: with the rule on such plates are
      not planned. Recommended: accept; build the ends bolted flat up to
      5° (review point 5) next for the small bends this takes away.
      **Decision (2026-11-29):** accepted as recommended (the ends bolted
      flat are built).
  12. **The bound measured from the work point.** The bound of review
      point 8 is measured from the work point (the check itself measures
      to the plate's edge or a leg's bolt). Recommended: accept as the
      layout's bound; the check decides with the forces. **Decision
      (2026-11-29):** accepted as recommended.
  13. **A thicker plate where the bound leaves the end.** The bound alone
      leaves 141 joints no longer whole (ends "by hand" whose plate would
      be longer than 28.9 thicknesses). Recommended: keep the bound; let
      the layout take a thicker plate from the practice's list where that
      brings the first bolt within the bound (a 10 mm plate reaches
      289 mm), said and marked as every plate thicker than its legs.
      **Decision (2026-11-29):** taken as recommended, then confirmed
      ("Rest as recommended"). Built (above).
  14. **The least thickness between a built-up member's angles.** A gap
      under 6 mm gets no plate (195 such plates on the eight towers, 96
      joints no longer whole). Recommended: keep (a stressed plate under
      6 mm is what review point 3 refuses; the gap is the member's own
      steel — a wider gap or a practice with a smaller least thickness
      lays them out), and say the real reason at the end. **Decision
      (2026-11-29):** accepted as recommended; the words stay with the
      end (built).
  15. **The rules as the floor before forces are known.** With every
      member at its bolts' capacity at once 70 % of the holding-bolt rows
      and nearly every plate with a Whitmore width still fail (at a tenth
      of it: 28 and 410). Recommended: accept the rules as the layout's
      floor; where load cases exist let the layout size holding bolts and
      plate thickness from the checks (as L33 does for the second plate)
      — after the bent plates' rule. **Decision (2026-11-29):** taken as
      recommended, then confirmed. The checks' choice is not built.
  16. **The earlier layout at the joints the run now leaves.** On a file
      laid out before, such a joint keeps the old layout's plates (listed
      as left, with reasons). Recommended: keep (nothing of the user's
      file is deleted silently); offer "take the earlier layout out at
      the joints left" as a tick in Lay out joints. **Decision
      (2026-11-29):** *"16 can be removed if approved"* — the earlier
      layout may be taken out when the user approves it: a tick in Lay
      out joints, off by default, the window saying how many plates and
      ends it takes out before Apply, one undo step, a flag on the command
      line; never silently. Built 2026-11-29 (above).
  17. **A refused lap planned again.** The reaction "a lap refused after
      writing is planned again not lapped" measured useless (5 joints, 4
      worse, none of the 11) and is off. Recommended: build the
      joint-level comparison instead, then remove the setting.
      **Decision (2026-11-29):** taken as recommended, then confirmed:
      built, the setting removed.
  18. **The detailing practice's new defaults.** With no welds and 6 mm,
      a file's own practice listing only plates under 6 mm without a
      least thickness is now refused, said with what to give.
      Recommended: accept. **Decision (2026-11-29):** accepted.
  19. **An end whose own line runs out of the flange's face.** Of the 514
      ends pulled in, 304 have their own line more than 2° out of the
      flange's face (56 more than 3.5°) — not a twist the bolts take up
      but an end bent in over the lap, in practice cranked in the shop.
      Recommended was: keep the rule as approved, add the line's own
      limit to the detailing practice (a practice that does not crank
      ends gives 1° or 2°) and list the ends whose line is more than 2°
      out in the review of the joints.
      **Earlier decision (2026-11-28):** *"Go ahead with
      recommendations"* — review point 5: a light end up to 5° off its
      flange (at most 5° in all) bolted flat, pulled in by its bolts,
      each said with its line's angle and NOT ON THE SAFE SIDE.
      **Decision (2026-11-29), in force:** *"19 how is it in practice? I
      feel like we should have a plate in such cases"* — read as: an end
      whose **own line** runs out of the flange's face is not pulled in;
      the pull-in stays for a twist only. The line's own angle gets its
      own limit, a practice value, default the practice's flatness (2°);
      above it the end goes onto a plate bent by as much, as before the
      pull-in, or is left for a hand detail, said. Built in part, off by
      default (above); the ends a file already marks as pulled in are
      question 33.
  20. **A member no one roll lays flat at both ends.** It is turned flat
      at one end and lies off by the whole difference at the other.
      Recommended was a middle roll for a light member (halving what each
      end is pulled in by), built after the plates' thickness, measured.
      **Decision (2026-11-29):** *"20 it should make one end flat and use
      a construction with plates at the other. Mostly from the feet up to
      the arm's end. If I'm understanding the point correctly"* — read
      as: no middle roll; the member lies flat at one end and gets a
      construction with plates at the other; the flat end is, as a
      preference ("mostly"), the end met first going from the feet up the
      body and out along an arm. **Decision (2026-11-29)** on the open
      point whether a pure twist at the far end is still bolted flat:
      *"For 20 ok for 2 to 5 degrees to bolt it flat"* — at the far end a
      pure twist of 2° to 5° is bolted flat, pulled in by review point
      5's rule; anything else gets a plate. An "always a plate at the far
      end" value is not built. Not built yet.
  21. **The bend row's eccentricity.** The bend row puts the whole
      eccentricity of the lapped angle (P·e, 40 to 85 % of the moment at
      small bends) on the plate's elastic section at the bend, though the
      plate is the softest part and the codes take the eccentric
      connection in the member's own capacity. Recommended: keep the
      equilibrium parts (the force across the bend held by the flat on
      the flange, the in-plane moment, the force and the shear) and bound
      P·e by the plate's plastic moment at the bend (beyond it the plate
      yields and the member takes the rest, as its own check assumes); a
      plate folded 90° under a force across the fold fails either way,
      rightly. **Decision (2026-11-29):** *"21 ok and write it in the
      theory it will need to be adapted based on the codes plugins"* — a
      change of the bundled code plugins' bend check, written in the
      theory, each code plugin adapting it by its own code. Built
      2026-11-29 (above; its reading: open question 37).
  22. **The plate buckling row's free length.** It is measured to the
      plate's far edge or a leg's bolt, not to the plate's own holding
      bolts nor to the edge of the flange it lies on, and the strut is
      capped at the member's leg width (every row measured).
      Recommended: take the plate's own holding bolts within the spread
      as holding it, as a leg's bolts are (the median free length falls
      from 169 to about 70 mm); keep the width's cap and K = 2 as the
      conservative assumptions they are said to be. **Decision
      (2026-11-29):** as recommended. Built 2026-11-29 (above).
  23. **The measure for the checks without load cases.** "Every member at
      its bolts' capacity" would make most plates with a member of two or
      more bolts 12 to 20 mm thick (a 45 × 6 mm strip carries less than
      two bolts' capacity even at yield) and refuse every bent plate.
      Recommended: without load cases the checks do not choose — the
      least thickness and the bound do, said in the run's notes —; with
      load cases they choose from the stock list and a bent plate no
      listed thickness makes pass is not planned; a measure without loads,
      if wanted, the member's own capacity (not its bolts') or a share of
      the bolts' capacity as a practice value. **Decision (2026-11-29):**
      as recommended. Not built yet.
  24. **A turn never made because a lap was counted.** Six joints (one
      joint and its mirror image on three towers) are still laid out
      worse with lap first than without: the run decides a member's turn
      with plans, a plan counts a lapped end as laid out, the lap is
      refused after writing and the turn that would have bolted the end
      directly was never made. Recommended: where a lap is refused after
      writing at a joint of a member the run could turn, weigh that
      member's turn once more with the joint planned without the lap (as
      L17 tries a refused turn again without the plates between); small,
      after the shared bolt, measured. **Decision (2026-11-29):** as
      recommended. Built 2026-11-29, measured without effect, off by
      default (above; question 32).
  25. **Two light ends on the same face stacked on one bolt.** Not built:
      before the shared bolt 4 598 light ends had a light end of the
      joint in the same face in their way, the only blocker for 1 747
      (stacking means the second end on the first, with a pack or a
      joggle; the plane next to the flange then carries both forces — a
      changed bolt-shear input). Recommended: do not stack; first measure
      what the other face gives (built), then, if wanted, stacking as a
      practice option off by default, with a pack plate (never a joggle by
      default) and the plane next to the flange checked for the sum of
      both forces' magnitudes. **Decision (2026-11-29):** as recommended —
      not stacked by default; stacking a practice option, off by default,
      with a pack plate (no joggle), the plane next to the flange checked
      for the sum of the two forces' magnitudes. **Built 2026-12-02**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#two-light-ends-stacked-on-one-face-decision-25);
      the detailing practice's `faces.stack_light_ends`, practice format
      version 4, **structure file version 35** with the upper end's
      `stacked_on`): the upper end on the lower end's leg (that leg is
      its packing; no separate pack plate, no joggle), one bolt through
      both legs and the flange, both lines moved to it within the shift
      limit; the upper end's leg clear of the lower end's outstanding leg
      and root fillet; the lower end's bolt and the flange's hole checked
      under the sum of both forces' sizes (the joint checks' ends laid
      onto an end; no plugin rule changed); the upper end's offset out of
      the face NOT ON THE SAFE SIDE with its three parts in the notes.
      Measured on the eight private towers: with the option on no pair is stacked on any of the eight towers (6 852 joints, 9 794 one-bolt ends) — the written files are those without it byte for byte: joints whole 3 392, plates 4 966, ends laid out 12 710, no joint better or worse, the run's time the same (3 227 and 3 158 s of CPU, within the noise); on invented joints a 45 × 5 end stacks on a 100 × 10 end, two 45 × 5 ends do not. Why it is rare: about the common bolt the upper leg needs its end and edge distances of steel (20 mm and more for an M16 bolt), while the lower angle's root fillet starts only its gauge less its thickness and root radius from the bolt (13 mm for a 45 × 5 angle with its bolt 25 mm from the heel) — two angles of the same small size cannot lie leg on leg about one bolt; it fits where the lower leg is much wider than the upper one, or the two run nearly parallel — so the
      430 joints counted as "another light end of the same face in the
      way" were an upper bound that this form does not reach (open
      question 40).
  26. **Which end the common bolt moves.** It moves both ends sideways
      (the larger shift made least); the alternatives were only the second
      end moved, or a smaller limit for shared bolts than the shift limit.
      Recommended: as built (the smaller eccentricities), the limit a
      practice value with the others. **Decision (2026-11-29):** as
      recommended.
  27. **The flange's bearing at the shared hole.** Checked by the joint
      checks' group as it stands — the two forces summed as vectors, case
      by case (the load on the hole); the order named an extra row with
      the sum of the two magnitudes (more severe, not the mechanics).
      Recommended: no extra row; if the margin is wanted, a practice
      option adding it. **Decision (2026-11-29):** as recommended, no
      extra row.
  28. **The joints with nothing to lay out.** 487 joints have nothing the
      layout lays out and count as "not whole" among the 6 852 asked.
      **Decision (2026-11-29):** as recommended — counted apart ("nothing
      to lay out"), the share of joints whole then 3 473 of 6 365; a count
      only. Built 2026-11-29 (the windows and the command line too).
  29. **A level plate for a horizontal plan's members.** Members of a
      horizontal plan arriving more than 20° off at a leg or a face member
      are the only cause at 233 joints. **Decision (2026-11-29):** as
      recommended — a level plate next after the approved items: a plate
      in the plan's plane bolted onto the horizontal flanges of the
      members meeting there, held as review point 7 asks, no weld; where
      only a leg is there, by hand. First part built 2026-12-03 (the
      item above: an end onto a horizontal a few degrees out of the
      plan's plane); the plate itself: open question 41.
  30. **A refused half turn weighed over the member's joints.** A half
      turn is kept only where no joint of the member gets worse; 631 ends
      are left with their outstanding leg towards the flange because the
      turn would make another joint worse. **Decision (2026-11-29):** as
      recommended — a refused turn weighed once more as a sum over the
      member's joints (more ends laid out in all, no joint that was whole
      lost), measured. Built 2026-12-03 (the item above), off by
      default: open question 45.
  31. **Built-up members.** Ends bolting onto a built-up member (247
      joints) and joints of only built-up members (329). **Decision
      (2026-11-29):** as recommended — J6's rest after decision 29: first
      the end lapped or bolted onto the flange of the nearer angle, then
      built-up members arriving; a plate joining ends where nothing runs
      through (129 joints) after that. First part built 2026-12-03
      (the item above: a plate on a built-up member's angle held by
      its own bolts — the end on the nearer angle's flange was tried
      already, the plate there had no holding bolts); the rest: open
      questions 43 and 44.
  32. **The half turn weighed again changes nothing.** Built (decision
      24) but without effect on the eight towers. Recommended: keep it
      off; trace on the six joints why the run takes the turn back before
      spending more on it. **Done 2026-11-29**: traced — without decision
      19's limit the case does not arise in the layout the run keeps;
      with it the turn is made and stays, six joints more whole, none
      worse: on by default.
  33. **Decision 19 on files laid out with the pull-in.** It holds so far
      for ends decided anew; the ends already marked stay pulled in.
      Recommended: make the limit reach them (next), then judge the 59
      joints no longer whole — their ends now ask for a plate bent by 2°
      to 5° that often does not fit. **Done 2026-11-29**: the limit
      reaches every end (it did: the first count was mistaken), on by
      default, a value of the detailing practice; the joints lost traced
      — mostly ends bolting onto a built-up member (decision 31).
  34. **Decision 20's "mostly from the feet up".** Turning a member that
      lies flat at one end to its first end bottom up, then out, lays
      out fewer joints whole (3 414 → 3 399: 13 gained, 28 lost; 535
      members turned; 113 joints better, 134 worse). Recommended was:
      keep it off — the first end where the member lies flat at none,
      else the end that lies flat —; if the first end is wanted more
      often, weigh it member by member with decision 30's weighing.
      **Decision (2026-11-29):** *"34 to 36 ok as recommended"* — the
      setting (`first_end_flat`) stays off, as built.
  35. **The line's limit of the ends bolted flat costs 53 joints whole
      net**, nearly all at built-up members where no plate is laid out
      yet. Recommended was: keep the limit at 2° (decision 19); decision
      31 brings those ends back; a practice that cranks ends may give up
      to 5°. **Decision (2026-11-29):** *"34 to 36 ok as recommended"* —
      the limit for an end's own line stays 2°, a value of the detailing
      practice.
  36. **An end at most 5° off planned on the face its back is turned
      to** instead of the face its line leaves from was measured and
      taken out (7 joints more whole, 47 worse). Recommended was: leave
      it out; look at it again with decision 31. **Decision
      (2026-11-29):** *"34 to 36 ok as recommended"* — left out.

  **Still to build** (decided, in this order where one is given):
  - (Done 2026-11-29: decisions 32 and 33 and decision 19's practice
    value, measured again — the items above.)
  - The approved review points not built: the shared bolt widened (a
    light end on the other face, 85 joints); clipped corners (9: the heel
    rule of the lap is what a clip relaxes; the clip drawn, its net
    section checked); the code's force-free minimum distances plus a
    fabrication tolerance, one basis everywhere (4); a list after writing
    of nuts on a fillet, toe edges below the minimum, bolts off the flange
    and member bolts too near a plate's outline; the new values into the
    detailing practice (holding bolts, the free length's ratio, lap on/off
    and its bolt limit are settings of the run only). Together these
    reach at most 150 to 200 joints.
  - (The plate's thickness by the checks and the bent plates' rule,
    decisions 15 and 23: built 2026-11-30, the item above.)
  - **The joints not whole, counted again (2026-12-04, after the
    pieces of one part are no longer turned alone)** on the eight
    private towers as written with the defaults of that day (6 852
    joints; 3 897 whole; 2 955 not whole, of them 1 698 written in
    part and 1 257 not written), by what keeps them from whole —
    joints where it is the only cause / joints where it is one of
    several: a bolted leg off its flange 901 / 708 (3 095 ends; where
    it is the only cause, the largest angle among the ends left is at
    most 5° at 274 joints — most of them refused by the line's limit
    of 2° alone, open question 46 —, 5° to 10° at 130, 10° to 20° at
    61, more than 20° at 436 — 329 of those a member of a horizontal
    plan: decision 29's plate); built-up members 320 / 73 (open
    question 44); an end on the inner face 166 / 160 (open question
    50); a clash after writing 109 / 188; a plate that cannot get its
    holding bolts 82 / 288 (which test refuses them is said in the
    rows and counted, the item above); a plate running into a part
    51 / 256; bolts joining nothing 74 / 133; nothing to lay out 228;
    a clash left 111; the pull-back 34 / 78; an end too short 0 / 90;
    a splice cover 20 / 14. Taken away one after the other — a leg off
    its flange, built-up members, the inner face, nothing to lay out,
    a plate not held, a clash after writing, a plate into a part,
    bolts joining nothing, a clash left, the pull-back, too short, a
    splice cover — they would make 901, 389, 231, 228, 217, 230, 278,
    158, 111, 88, 90 and 34 joints whole. Against the count before
    (2026-12-03, then 3 930 whole: a leg off its flange 860 / 701, an
    end on the inner face 151 / 152, a clash left 126): 33 joints
    fewer are whole, 41 more have a leg off its flange as their only
    cause and 15 more the inner face — the ends that a turn of one
    piece of a part alone had laid flat (open question 51) —, and 15
    joints fewer have a clash left. What a person checks is led by
    the ends a few degrees off their flange (274 joints at most 5°
    off, most of them refused by one practice value), the plans'
    members more than 20° off (329), the built-up members (320) and
    the clashes after writing (109). Read again after the checks
    take the joint's legs by class (2026-12-04, the item above): the
    same counts, family by family. Read again after the plates' notch
    (2026-12-04, off by default): the families read as before but for four joints of two towers whose ends on a plate with a corner turning inwards keep their place: built-up the only cause at 320 → 316 joints, a clash left that is said at 111 → 115.
  - **The joints not whole, counted again in full (2026-12-04, after
    the shared row of holding bolts, its longer form and the corrected
    place of a plate's own bolts on an inner face)** on the eight
    private towers as written with the defaults of that day (6 852
    joints; 3 927 whole; 2 925 not whole, of them 1 668 written in
    part and 1 257 not written), by what keeps them from whole —
    joints where it is the only cause / joints where it is one of
    several: a bolted leg off its flange 896 / 707 (3 083 ends; where
    it is the only cause, the largest angle among the ends left is at
    most 5° at 274 joints, 5° to 10° at 130, 10° to 20° at 54, more
    than 20° at 438 — 329 of those a member of a horizontal plan);
    built-up members 316 / 73; an end on the inner face 166 / 159; a
    plate that cannot get its holding bolts 82 / 285; a clash after
    writing 85 / 189; a plate running into a part 51 / 257; bolts
    joining nothing 74 / 133; nothing to lay out 228; a clash left
    115; the pull-back 34 / 78; an end too short 0 / 90; a splice
    cover 20 / 14. Taken away one after the other — a leg off its
    flange, built-up members, the inner face, nothing to lay out, a
    plate not held, a plate into a part, a clash after writing, bolts
    joining nothing, a clash left, the pull-back, too short, a splice
    cover — they would make 896, 385, 231, 228, 214, 229, 257, 158,
    115, 88, 90 and 34 joints whole. Against the count before (then
    3 897 whole): 30 joints more are whole — the shared row —, a clash
    after writing is the only cause at 24 joints fewer (109 → 85), a
    leg off its flange at 5 fewer, built-up members at 4 fewer; the
    order of the families is the same. What a person checks is still
    led by the ends a few degrees off their flange (274 joints at most
    5° off), the plans' members more than 20° off (329), the built-up
    members (316) and the clashes (85 after writing, 115 left and
    said).
  - **The joints not whole, counted again (2026-12-04, after the
    gusset between a built-up member's angles at the practice's
    thickness)** on the eight private towers as written with the
    defaults (6 852 joints; 4 053 whole; 2 799 not whole), only
    cause / one of several: a bolted leg off its flange 906 / 676
    (3 043 ends); built-up members 267 / 64 (407 ends); nothing to
    lay out 228; a clash left and said 124; a plate not held 94 /
    285; an end on the inner face 84 / 111 (270 ends); a plate into
    a part 83 / 226; a clash after writing 82 / 189; bolts joining
    nothing 74 / 133; the pull-back 34 / 83; a splice cover 20 / 14;
    too short 0 / 90. Against the count before (3 927 whole): 126
    joints more are whole; the inner face is the only cause at 82
    joints fewer (166 → 84) and built-up members at 49 fewer (316 →
    267) — the plate between at the practice's thickness and the
    ends astride it —; a plate into a part is the only cause at 32
    more (51 → 83), a plate not held at 12 more, a leg off its flange
    at 10 more, a clash left at 9 more: joints that had a second
    cause before. What a person checks is led as before by the ends
    off their flange; the built-up family is now mostly the second
    and third forms of question 44 (still to build).
  - **The joints not whole, counted again (2026-12-05, after the
    built-up end astride a gusset on a flange's face, question 44's
    second form, and the flat plates no listed thickness makes pass
    left for a hand detail, question 39)** on the eight private towers
    as written with the defaults (6 852 joints; 4 093 whole; 2 759 not
    whole), only cause / one of several: a bolted leg off its flange
    872 / 707 (3 041 ends); nothing to lay out 228; built-up members
    145 / 57 (281 ends); a clash left and said 145; a plate not held
    126 / 309; a plate running into a part 94 / 233; a clash after
    writing 89 / 212; bolts joining nothing 73 / 136; an end on the
    inner face 68 / 103 (236 ends); the pull-back 32 / 111; a splice
    cover 20 / 14; too short 0 / 89; other 12 / 26 (106 ends: the
    ends on a flat plate no listed thickness makes pass, question 39).
    Taken away one after the other — a leg off its flange, a plate not
    held, nothing to lay out, a plate into a part, a clash after
    writing, built-up members, the inner face, bolts joining nothing, a
    clash left, the pull-back, too short, other, a splice cover — they
    would make 872, 243, 228, 225, 245, 200, 169, 160, 145, 111, 89, 38
    and 34 joints whole. Against the count before these two steps
    (4 087 whole): built-up members the only cause at 219 → 145 joints
    — of the ends now tried astride a plate on a flange's face, those
    whose plate finds no place for its own bolts are said "a plate not
    held" (94 → 126) and those written with every end laid out but a
    clash between two other parts left are said so (118 → 145) —, a leg
    off its flange 902 → 872 (joints made whole or now sharing another
    cause); the rest within a few joints. What a person checks is led
    as before by the ends off their flange (872 joints), then the
    joints with nothing to lay out (228), the built-up members (145;
    at 318 ends the angle the plan reads lies on the inner face, open
    question 57) and the clashes (89 after writing, 145 left and said).
  - **The leg off its flange read by what keeps each end (2026-12-05)**
    — the largest family (872 joints where it is the only cause, 707
    where it is one of several, 3 041 ends), on the eight private
    towers as written with the defaults (4 093 whole; the same files as
    the count above). Each end left *"its bolted leg lies N° off the
    flange of M"* sorted by why no plate took it, its angle, plan or
    face member, its class and bolts, and what it bolts onto; per group
    the ends / joints with such an end / **joints where it is the only
    cause** (they become whole if only that group went):
    its outstanding leg points towards the flange — its leg's back
    faces away from the face it is planned on — 1 183 / 843 / **282**
    (894 one-bolt ends; redundants 644, bracing 414, crossing members
    125; onto a bracing 835, a leg 217; at most 5° off 312, 5° to 10°
    259, 10° to 20° 165, more than 20° 447); on a flange's inner face
    running towards the angle's other leg, at most 10° off 459 / 287 /
    **77**, more than 10° off 298 / 235 / 26; the plate bent by its few
    degrees would lie on a built-up member (a plate there is drawn
    through the work point, not on its angle) 186 / 125 / **59** (151
    at most 5° off, 101 of them refused the pull-in by their line; 151
    one-bolt redundants on a bracing); a member of a horizontal plan
    more than 20° off (a welded plate in its own plane, the practice
    makes no welds) 298 / 246 / 50 (questions 41 and 42); a face member
    more than 20° off, the same, 178 / 145 / 6; 5° to 20° off, the
    plate bent by as much not fitting 384 / 314 / 42 (at 111 its flat
    would not reach the flange over half a square of its width); at
    most 5° off, neither pulled in nor bent 55 / 53 / 30. Taken away one
    after the other within the family: the leg towards the flange 282,
    the inner face at most 10° 105, the plans' members 99, the inner
    face beyond 10° 97, the bent plate 5° to 20° 104, the face members
    beyond 20° 89, the bent plate onto a built-up member 65, at most 5°
    31 — 872 joints. Read with a diagnostic run (the end's slope across
    the flange, not written in the files): of the ends whose leg points
    towards the flange, 560 leave the joint over the flange's toe (134
    at most 5° off, 101 at 5° to 10°, 37 at 10° to 20°, 288 beyond),
    553 over its heel and 70 along it; at 124 of the 282 joints every
    such end leaves over the toe — 77 with every end at most 20° off,
    55 at most 5°. The first three groups are open questions 58, 59
    and 60.
  - **The joints not whole after questions 55 and 56 (2026-12-05)** —
    the core's two shear planes for a built-up end astride a gusset
    (question 55) leave the layout's written files the same byte for
    byte, and the parts' last round (question 56) is off by default, so
    the eight private towers as written with the defaults are the files
    counted above (6 852 joints; 4 093 whole; 2 759 not whole) and the
    families the same, only cause / one of several: a bolted leg off its
    flange 872 / 707 (3 041 ends; its groups as read in the item above,
    open questions 58 to 60); nothing to lay out 228; built-up members
    145 / 57 (281 ends); a clash left and said 145; a plate not held
    126 / 309; a plate running into a part 94 / 233; a clash after
    writing 89 / 212; bolts joining nothing 73 / 136; an end on the
    inner face 68 / 103; the pull-back 32 / 111; a splice cover 20 /
    14; too short 0 / 89; other 12 / 26 (the flat plates left for a
    hand detail, question 39). With the parts' last round on, 21 joints
    more are whole (4 114) and none is lost, at half as much run time
    again (open question 62). What a person checks is led as before by
    the ends off their flange (872 joints), then the joints with nothing
    to lay out (228), the built-up members (145) and the clashes (89
    after writing, 145 left and said).
  - **The joints not whole, counted again (2026-12-05, after the
    plate bent round a built-up member's angle, question 50 (a))** on
    the eight private towers as written with the defaults (6 852
    joints; 4 087 whole; 2 765 not whole), only cause / one of
    several: a bolted leg off its flange 902 / 680 (3 052 ends);
    built-up members 219 / 60 (355 ends); nothing to lay out 228; a
    clash left and said 118; a plate running into a part 95 / 232; a
    plate not held 94 / 286; a clash after writing 94 / 205; bolts
    joining nothing 74 / 133; an end on the inner face 70 / 101 (236
    ends); the pull-back 38 / 99; a splice cover 20 / 14; too short
    0 / 90. Taken away one after the other — a leg off its flange,
    built-up members, nothing to lay out, a plate not held, a plate
    into a part, a clash after writing, the inner face, bolts joining
    nothing, a clash left, the pull-back, too short, a splice cover —
    they would make 902, 275, 228, 210, 228, 240, 169, 158, 118, 113,
    90 and 34 joints whole. Against the count of the step before (the
    same code without the rule: 4 077 whole, a leg off its flange
    902 / 682, built-up members 219 / 60, the inner face 84 / 105 with
    264 ends, a plate into a part 91 / 234, a clash left 116): the
    inner face is the only cause at 14 joints fewer — the bent plate
    on a built-up member's angle —, a plate into a part at 4 more and
    a clash left at 2 more; the rest as before. What a person checks
    is led as before by the ends off their flange (902 joints), then
    the built-up members (219; question 44's second and third forms,
    traced, not built), the joints with nothing to lay out (228) and
    the clashes (94 after writing, 118 left and said).
  - (Stacking as a practice option, 25: built 2026-12-02, above.) The shared
    bolt's limit a practice value (26). (The earlier layout taken out on
    a tick, 16: built 2026-11-29.) (One end flat, plates at the other, 20: read and
    measured 2026-11-29, the item above — open question 34.)
  - (The joints with nothing to lay out counted apart, 28: built
    2026-11-29, the windows and the command line too.) A level plate
    for a plan's members (29, 233 joints: its first part built
    2026-12-03, the item above; the reasons said and counted and two
    first rules of the plate built 2026-12-03, off by default — the
    plate itself still to build, open question 41); (a refused half turn weighed
    over the member's joints, 30: built 2026-12-03, the item above —
    the "about 300" was an upper bound it does not reach, open
    question 45); built-up members (31, J6's
    rest: 576 — its first part built 2026-12-03, the item above: 42
    joints more whole; weighed by the run since 2026-12-03, the item
    above; built-up members arriving at 258 joints counted 2026-12-03,
    the item above — the form awaits open question 44; the plates found held by nothing as written:
    built 2026-12-03, the item above — 335 joints more whole), then a plate joining ends where nothing runs through
    (129).
  - **The joints not whole, counted again in full (2026-12-05, after
    the plate kept clear of a lapping member and the built-up ends
    across a cross's gap; a part's turn off)** on the eight private
    towers as written with the defaults of that day (6 852 joints;
    4 077 whole; 2 775 not whole, of them 1 754 written in part and
    1 021 not written), by what keeps them from whole — joints where
    it is the only cause / joints where it is one of several: a bolted
    leg off its flange 902 / 682 (3 054 ends); built-up members
    219 / 60 (355 ends); nothing to lay out 228; a clash left 116; a
    plate that cannot get its holding bolts 94 / 286; a clash after
    writing 94 / 205; a plate running into a part 91 / 234; an end on
    the inner face 84 / 105; bolts joining nothing 74 / 133; the
    pull-back 38 / 95; a splice cover 20 / 14; an end too short
    0 / 90. Taken away one after the other — a leg off its flange,
    built-up members, nothing to lay out, a plate not held, a plate
    into a part, a clash after writing, the inner face, bolts joining
    nothing, a clash left, the pull-back, too short, a splice cover —
    they would make 902, 275, 228, 210, 226, 240, 187, 158, 116, 109,
    90 and 34 joints whole. Against the count before (then 3 927
    whole): 150 joints more are whole — the gusset at the practice's
    thickness (126) and the built-up ends across a cross's gap (24) —,
    built-up members are the only cause at 316 → 219 joints and the
    inner face at 166 → 84; a plate running into a part (51 → 91) and
    a plate not held (82 → 94) are the only cause at more joints, which
    had other causes before. The leg off its flange leads as before.
  - **Decided 2026-12-04 (questions 37 to 50, each as recommended),
    still to build**, each measured with the run's and the checks'
    processor time — a rule that adds more than about a tenth is made
    faster first or built off by default, never by coarser results:
    (the checks' joint legs by class in the link crate: built
    2026-12-04, the item above; the core's second fallback measured
    on a copy and not built: open question 52); one row of holding
    bolts through two plates on one flange, one plate for two planes'
    ends side by side (49), then the grown plate on (41 (b)); (a
    plate's outline passing a member that stands in its thickness,
    41 (a): built 2026-12-04, the item above — a notch, off by
    default); the half turn weighed with the plate (41 (c)), the names
    a few degrees out after them (41 (d), 42); the gusset of a
    built-up end at the practice's thickness (44: its first form
    built 2026-12-04, the item above), its second and third forms,
    and the bent plate round a built-up member's angle (50 (a): a new
    file version, 36, not taken yet);
    (the plate buckling row that does not change with the thickness
    traced, then a flat plate no listed thickness makes pass left for
    a hand detail, 39: built 2026-12-05, the item above); the copes
    counted (40).

  **Open questions** (2026-11-29, each with its recommendation;
  37 to 54 decided 2026-12-04, 55 to 61, the open part of 39 and the
  next step of 41 (b) decided 2026-12-05, 62 decided 2026-12-06, each
  as recommended — the line under each says what follows; none is open
  now):
  37. **Decision 21's reading: a bend that yields under the lap's
      eccentricity shows 100 % and passes.** Bounding P·e by the plate's
      plastic moment and adding it to the other stresses would still fail
      every row where the bound is reached (the plastic moment alone is
      1.5 times the elastic limit), so nothing would change. Built
      instead as the decision's own words say — "beyond it the plate
      yields and the member takes the rest": such a row passes where its
      equilibrium parts pass, shows 100 % (at yield) and is marked NOT ON
      THE SAFE SIDE with its three parts (repeated yielding under
      recurring loads is not checked). Recommended: keep; when the checks
      choose a plate's thickness (decision 23), prefer the thinnest
      listed thickness whose bend stays below yield with the whole
      eccentricity, and take a plate at yield only where none does, said.
      **Taken as recommended (2026-11-29)** until decided: decision 23 is
      built so (2026-11-30).
      > **Decision (2026-12-04):** *"Go ahead with recommendations but
      > keep in mind the speed of the calculations"* — as recommended:
      > kept as built (a bend at yield shows 100 %, passes and is marked
      > NOT ON THE SAFE SIDE; the thinnest listed thickness whose bend
      > stays below yield is preferred).
  38. **Decision 23 costs joints whole where the checks ask for thicker
      plates.** With one load case a tower, 28 of 3 420 whole joints are
      no longer whole (a thicker plate moves its members out; an end
      refused a bent plate is left), for 458 ends on plates the checks
      pass and 58 bent plates fewer. Recommended: keep it on by default —
      a joint counted whole with a plate that fails its check is not a
      joint a person can pass quickly; the tick and the command line's
      flag turn it off.
      > **Decision (2026-12-04):** *"Go ahead with recommendations but
      > keep in mind the speed of the calculations"* — as recommended:
      > the plate's thickness by the checks stays on by default.
  39. **Plates still failing as written (160 of 2 285 with such a row).**
      Some fail at 20 mm too; at others the plate buckling row does not
      change with the plate's thickness, which is not traced yet.
      Recommended: trace the second kind first (the row's strut may be
      another ply); then, for a flat plate no listed thickness makes
      pass, leave the end for a hand detail as a bent plate's is, said —
      today it is only said.
      > **Decision (2026-12-04):** *"Go ahead with recommendations but
      > keep in mind the speed of the calculations"* — as recommended:
      > the plate buckling row that does not change with the thickness
      > is traced first; then a flat plate no listed thickness makes
      > pass is left for a hand detail, said (still to build).
      **Traced 2026-12-05** (no check changed;
      [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-plate-buckling-rows-that-seemed-not-to-change-with-the-thickness-question-39)):
      on the eight towers as laid out that day 84 plates are listed
      still failing, 67 of them "its rows do not change with its
      thickness". Each of the 67 set to 20 mm in a copy and checked:
      none is governed by plate buckling any more — the end distance in
      the plate governs at 34 (32 failing; ASCE 10-97 Eq. 4.5-3, e ≥ t +
      d/2, with the bolts where the thinner plate's layout put them),
      the plate's net section at 30 (22 passing, 8 failing), a bolt at
      3. The words are wrong: the rows reach the step with their
      governing check only, and a row without a plate buckling entry is
      read as not weighed at that thickness. **Open — Recommended:** the
      step weighs a thicker candidate by its plate buckling and bend
      entries whatever governs (whether the joint checks' answer carries
      every check is read first; if a plugin gives the governing check
      only, that is an additive interface question), and says which rule
      a thicker plate then fails; meanwhile the words say that another
      check governs at the thicker thicknesses; then the hand detail for
      a flat plate as decided.
      **Built 2026-12-05 (the decided part; the item above):** the words
      say which check governs where a thicker plate's rows carry no
      plate buckling entry; a flat plate failing its plate buckling row
      at the thickest listed thickness leaves its ends for a hand
      detail — 106 ends, 2 joints whole lost (honest), no more time.
      The recommendation above (a thickness weighed by every entry)
      stays open.
      > **Decision (2026-12-05):** *"Ok with recommendations"* — for the
      > open part: the decided rule is kept — a passing governing usage
      > bounds the plate buckling usage (the governing check is the
      > largest usage of a thicker plate's rows), so a thickness is not
      > weighed by every entry; nothing more to build here.
  40. **Stacking reaches no joint of the eight towers as built (decision
      25).** Two angles of the same small size cannot lie leg on leg
      about one bolt: the lower end's outstanding leg and root fillet
      stand within the upper leg's edge distance. What would reach those
      joints is another fabrication form: (a) the lower end's outstanding
      leg **coped** (cut away) over the lap, so that the upper leg lies
      flat — the coped end's net section and its capacity as an angle
      bolted by one leg then change, which the code plugins' rules do not
      cover today (an additive, versioned plugin question); or (b) the
      upper end bolted **beside** the lower leg on a pack plate of that
      leg's thickness, crossing only its flat — which gains a few
      millimetres at most, the bolt's head and the fillet being in the
      way. The pack plate "where the legs differ in thickness" is not a
      separate part as built: with one bolt through both legs the lower
      leg is the packing. Recommended: keep the option as built (off by
      default, sound where it applies); do not build (b); decide (a)
      together with the clipped corners (review point 9), as one "cut
      ends" form with its own net-section rule asked of the plugins —
      and count first, from the towers' sizes, how many of the 430
      joints a cope would reach.
      > **Decision (2026-12-04):** *"Go ahead with recommendations but
      > keep in mind the speed of the calculations"* — as recommended:
      > stacking is kept as built (off by default); (b) is not built; a
      > cope (a) is counted only, and decided with the clipped corners.
  41. **Decision 29's plate itself.** The first part (2026-12-03) names
      a plan's level end onto a horizontal a few degrees out of its
      plane. **Built 2026-12-03** ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#why-a-plan-with-a-name-failed-said-and-counted-the-plates-first-two-rules-decision-29-question-41)):
      the run's notes say why the plan with a name failed, and the 635
      level ends left more than 20° off (461 joints, the only cause at
      231) are counted by it on the eight private towers — never named
      280 ends (240 joints), named and the plate would run into another
      part 158 (115), the outstanding leg towards the flange 53, no
      roll and no weld 35, the plate cannot get its holding bolts 34, a
      clash after writing 27, the inner face 19, the joint not written
      15, bolts off the steel after writing 13. Traced: one plate takes
      every end named onto a horizontal, also one leaving on the far
      side of the work point (36 ends); and a face diagonal or the
      leg's flange passes through the plate's thickness under the end's
      own leg, where no straight cut clears it. Two rules built for
      those and measured, **both off by default**: a level end named
      only onto a horizontal on its own side of the work point
      (`level_side`), and the ends on a plate pulled back until its
      outline is clear, a thicker stock thickness where the free length
      asks (`plate_back`: level plates, or every flat plate). Measured
      on the eight towers: the naming rule alone makes no joint whole (3 joints better, 2 worse); with the pull-back on level plates none either (9 better, 3 worse); with it on every flat plate 2 joints of 6 852 become whole and none is lost (28 better, 9 worse; 12 963 → 12 979 ends laid out), 218 clashes left after writing instead of 210, the run's time unchanged. Of the 158 ends whose plate ran into another part 16 get clear, and 20 more ends then stop at a plate that cannot get its holding bolts. So the plate
      as recommended is **not reached** by cutting it clear alone.
      Recommended next, in this order: (a) the plate's outline passing
      a face diagonal that stands in its thickness — a notch, or the
      plate on the other face of the level leg (the outline is convex
      today: a core change, small but in the plate's drawing and its
      checks' outline); (b) the plate allowed to grow along the
      horizontal for its holding bolts when it stops short of the work
      point (34 ends); (c) the end's half turn weighed together with
      the plate (53 ends with the outstanding leg towards the flange);
      (d) for the 280 ends never named, the name a few degrees out
      (question 42) after (a) to (c), since its plans fail as the named
      ones do. **Counted again for every plate (2026-12-03, the eight
      private towers as written, by the rows' own words):** 422 ends
      are left because their plate would run into a part (the only
      cause at 53 joints, a cause at 310). At 368 of them the part is
      a **member of the joint standing in the plate's outline** — (a)'s
      kind: a built-up member at 233, a single angle at 135 (a bracing
      123, a leg 9, a crossing member 3); at 81 of the 368 the plate
      cut short of the work point would be clear but would then lie on
      less than half a square of the flange's width. The others: a
      splice's cover or a part not of the joint 29, another plate 24
      (question 49), a bolt 1. A
      plate that cannot get its holding bolts leaves 577 ends (the
      only cause at 86 joints, a cause at 369): no place for the bolts
      asked inside the plate as planned or grown, clear of the holes,
      the members' legs and the steel in the way, 480 ends at 319
      joints; no place for two 80 at 48; a plate on a built-up member
      with no member flat on it 14; the flange too narrow for a bolt
      3. **Which test refuses, said and counted (2026-12-04, the
      item above):** a member standing over the face ((a)'s kind) is
      what refuses the bolts, with the plate's outline, at 21 ends at
      13 joints (and in 10 more ends' pairs); (b) is built and
      measured with a wider grown plate — more ends laid out, 101
      joints lost for 60 gained — and is off by default until question
      49 and the pieces of one part turned differently are settled.
      With the pieces of one part no longer turned alone (the item
      after it), measured again: 56 joints lost for 51 gained, 343
      joints better and 234 worse — nearly even; still off until
      question 49 is settled.
      > **Decision (2026-12-04):** *"Go ahead with recommendations but
      > keep in mind the speed of the calculations"* — as recommended,
      > in the order (a), (b), (c), then (d): (a) the plate's outline
      > passing a member that stands in its thickness (a notch, or the
      > plate on the level leg's other face — the small core change in
      > the plate's drawing and its checks' outline is decided with it);
      > (b) the grown plate, built, stays off until question 49's form
      > is built; (c) the end's half turn weighed together with the
      > plate (still to build).
      > **Built 2026-12-04 (the item above):** (a) as a notch, off by
      > default — it clears the outline of about a hundred ends, most
      > of which then stop at the plate's holding bolts; the other
      > face counted (24 ends as it is) and not built.
      > **Decision (2026-12-04):** *"Go ahead with recommendations"* — on (b), the
      > notch and `short_grown` as measured again (2026-12-04): all
      > three stay off by default; the 62 joints the two rules of (b)
      > lose are read one by one before they are measured again; a
      > short plate growing for a shared row of holding bolts is
      > decided together with `short_grown`. On the notch: it stays
      > off until the holding bolts of a notched plate find a place;
      > no plate on the other face of the level leg is built; a
      > bolt's edge distance stays measured to the edge itself; a
      > notched section a member's line runs through stays counted
      > with zero width (on the safe side).

      **Read 2026-12-05 (the joints the two rules of (b) lose, by
      class;
      [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#question-41-bs-two-rules-and-the-notch-measured-again-2026-12-04)).**
      With both rules on, on the state of that day: joints whole 4 057 → 4 033 (60 gained, 84 lost); 350 joints better and 272 worse; joints written 5 855 → 5 878; ends laid out 14 366 → 14 580; plates 6 037 → 6 305 (bent 753 → 743, with bolts of their own 5 341 → 5 638); clashes left after writing 322 at 140 joints → 279 at 123; the run's processor time 3 522 → 3 859 s (10 % more). By the rows of the ends left at the 84 joints (a joint can have more than one): at 32 a plate would run into a member of the joint, and stopped short of the work point it would lie on its flange over less than half a square of its width; at 20 a plate would run into a plate on another member, the same said; at 6 the shank of a plate's holding bolt is found in another plate after writing; at 6 a plate's own bolts would lie beyond the end of their member's steel; at 6 a bent plate does not fit (no room for its own bolts, or the place of a welded plate not followed); at 6 other rows (holes overlapping, a bolt nearer the plate's edge than its distances, a leg off its flange). At 66 of the 84 joints an end is turned otherwise than without the rules — the run's weighing of the turns counts the ends on grown plates —, at 18 none is.
      **Open — Recommended:** the two rules stay off. Next, in this order: (1) a plate is grown only as far as its outline stays clear of the joint's members and of the plates laid out before it, towards the side that is clear, and not grown at all where neither side is — the joint then planned as without the rule (52 of the rows); (2) the turns weighed on plans without the growth, as they are weighed without the plates between a built-up member's angles (the 66 joints with an end turned otherwise); then both measured again, the notch after them.
      **Step (1) built 2026-12-05, off by default (`grown_clear`; the
      item above):** on the state of that day the two rules alone give
      joints whole 4 093 → 4 080 (49 gained, 62 lost — 60 of the 62
      with an end turned otherwise), with step (1) 4 041 (41 gained,
      93 lost), 4 % more processor time. Kept to the clear side, the
      grown plates leave more joints refused or clashing than the two
      rules alone; the losses lie in the turns. **Open — Recommended:**
      the two rules and step (1) stay off; step (2) next — the turns
      weighed on plans without the growth —, measured with and without
      step (1).
      > **Decision (2026-12-05):** *"Ok with recommendations, speed part after part 30"* — as recommended: step (2), the
      > turns weighed on plans without the growth, is built and measured
      > with and without step (1); the two rules and step (1) stay off
      > until then. For the part after the speed part (L35).
      **Step (2) built 2026-12-06** (`LayoutSettings::turns_without_growth`,
      on; it acts only with the two rules, off by default;
      `--turns-with-growth` weighs as before; [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-turns-weighed-on-plans-without-the-growth-question-41-b-second-step)): the
      half turns, quarter turns and other faces are chosen on plans
      without the two rules' growth. Measured on the eight private towers
      against the defaults (4 093 whole): the two rules with it 4 120 (29
      gained, **2 lost**), 7.5 % more processor time; the two rules as
      before 4 080 (49 gained, 62 lost); with `grown_clear` too 4 090 (23
      gained, 26 lost). The two joints lost (one joint and its mirror
      image) lose a member's turn of decision 20 that the test keeping a
      turn only where it helps reads on the plans with the growth — open
      question 63. The two rules and `grown_clear` stay off.
  42. **The first part's default.** Measured with 10° on eight private towers the rule made no joint whole, 44 joints better and 38 worse, 5 ends more on 30 plates more, 8 clashes more left; with 5° the files were the same. It is therefore off by default (`--level-near 10` turns it on). Recommended: keep it off
      until the plate itself (question 41) is built, then measure both
      together; a practice value later with the other new values.
      **Measured together with question 41's two rules (2026-12-03):**
      with 10° weighed member-wide on top of them no joint more whole (3 457 as without it), 8 joints better and none worse, 8 ends more on 16 plates more, the run about a quarter longer; 12 of the 280 ends never named are laid out. It stays off.
      > **Decision (2026-12-04):** *"Go ahead with recommendations but
      > keep in mind the speed of the calculations"* — as recommended:
      > off by default until the plate itself (question 41) is built,
      > then measured together.
  43. **The joints a plate on a built-up member's angle loses after
      writing (decision 31, first part).** The rule makes 64 joints
      whole and loses 24 that were whole (16: an end on such a plate
      runs into another part after writing and is taken back; 7: a
      plate planned as a packing under bolts through the flange is
      found held by nothing as written; 1: a plate into another part),
      and leaves 68 joints worse beside 224 better. It was weighed in
      the plan only. Recommended was: keep it on; next give it the
      run's guard the plates between a built-up member's angles have,
      then trace the packing plates found unheld as written (the same
      happens at single angles: the only cause at 100 joints before
      that step). **The first half is built (2026-12-03, the item
      above)**: the guard alone brings nothing back (the joints lost
      have no such plate, or are laid out better than their own plan
      without the rule); the members' turns chosen on plans without
      the rule do — against the rule weighed in the plan only: joints whole 3 432 → 3 455 (23 gained, none lost); 69 joints better (more ends at 41, as many ends on fewer plates at 28) and 33 worse (fewer ends at 22, as many on more plates at 11); ends laid out 12 932 → 12 963, plates 5 124 → 5 112, clashes left after writing 202 → 210 (at 81 → 89 joints); the run's processor time 3 375 → 3 322 s (within the scatter between two runs). Against the step before the rule: joints whole 3 392 → 3 455 (64 gained, 1 lost, where it was 64 gained and 24 lost), 205 joints better and 5 worse (it was 224 and 68), ends laid out 12 710 → 12 963.
      **The second half is built too (2026-12-03, the item above)**:
      the plates found held by nothing as written were no packings —
      every one traced carried a steep bracing, redundant or crossing
      member taken for a leg of the joint, so it was planned without
      holding bolts; such a member is no leg for the hold rule now
      (`hold_class_legs`): joints whole 3 455 → 3 790 (335 gained, none lost; 59.5 % of the 6 365 joints the layout can lay out, 54.3 % before); 530 joints better (more ends at 485 — 92 of them written that were not —, as many ends on fewer plates at 45) and 28 worse (fewer ends at 17, as many on more plates at 11); joints written 5 483 → 5 570; ends laid out 12 963 → 13 633 (687 gained, 17 lost); plates 5 112 → 5 522, of them with bolts of their own 4 664 → 5 098; the ends taken back because their plate would be held by nothing as written 311 → 0 (at 291 joints, the only cause at 99); the ends whose plate cannot get its holding bolts 676 → 587; clashes left after writing 210 → 257 (at 89 → 116 joints: each of the 27 joints more lays out more ends than before and was not whole before); the run's processor time 3 353 → 3 302 s (within the scatter between two runs).
      **Open — Recommended:** keep the three rules on by default (the
      plate on a built-up member's angle, its weighing by the run, the
      hold rule's legs by class); the 28 joints the last one lays out
      worse are neighbours' effects and none was whole — a guard of the
      run for them (a joint written worse planned again as before) only
      if they matter on other towers.
      > **Decision (2026-12-04):** *"Go ahead with recommendations but
      > keep in mind the speed of the calculations"* — as recommended:
      > the three rules stay on by default; a guard of the run only if
      > the joints laid out worse matter on other towers.
  44. **Built-up members arriving (decision 31, second part): the
      gusset's thickness where the section's gap is not one.** 329
      joints have only built-up members ending or running on: 584 ends
      at 258 of them, every one two angles back to back (bracing 440,
      redundants 144; one bolt 152, two 252, three 128, more 52; naming
      nothing 332, a built-up member 180, a single angle 72; two shear
      planes given at 516), and 71 where built-up members only run on
      (said so since 2026-12-03). Recommended was the end astride a
      gusset as thick as its gap; counted first (2026-12-03, the item
      above): another built-up member's gap lies in the plane of the
      end's gap at 305 ends (that member running on at 118, ending
      there too at 171, in line at 16), a flange parallel beside it at
      157 (within 2° at 88), a flange's face in the gap's face at 2, a
      flange in the gap at none, nothing parallel at 120 — but the
      sections' gaps are 0 to 6.2 mm (fitted to the section's
      properties on imported sections, 0.4 to 0.8 of the angles'
      thickness), so a gusset as thick as the gap would be thinner than
      the practice's least plate thickness (6 mm, decision 3) at 576 of
      the 584 ends: the form as recommended reaches no joint. **Open —
      Recommended:** (a) the gusset takes the practice's thickness as
      every other plate does (the least, the stock list, the checks),
      and the end's two angles are drawn astride it *at the joint* as
      far apart as the gusset is thick, whatever the section's gap —
      said in the notes, with a proposal to give the section its real
      gap; the section's properties and the analysis are not touched
      (the gap is the file's steel); (b) built in this order: the ends
      whose gap lies in the plane of the gap of a built-up member
      running on (118: one plate between that member's angles, L15,
      carries both), then the ends with a flange parallel within 2° (88:
      the gusset on that flange's face, held as review point 7 asks,
      the end moved sideways onto it as a single angle is seated), then
      the ends meeting other built-up ends (171: decision 31's third
      part); (c) the form is new through the joint details (a built-up
      end's bolts drawn on both angles, two shear planes, the grip
      through both legs and the gusset), the clash check's solids and
      the joint checks' input — the connection record's fields (`leg`,
      `bolt_points`, the bolts' `shear_planes`) are expected to be
      enough, no file format change; whether the code plugins' joint
      checks need an additive field for a two-angle end is looked at
      before building.
      > **Decision (2026-12-04):** *"Go ahead with recommendations but
      > keep in mind the speed of the calculations"* — as recommended,
      > with question 50 (a): (a) the gusset takes the practice's
      > thickness and the end's two angles are drawn astride it at the
      > joint, said, the section untouched; (b) in the order given; (c)
      > through the connection record's fields, the plugins' need of an
      > additive field looked at before building.
      > **Built 2026-12-04 (the item above):** (a) and the first form
      > of (b) — 126 joints more whole on the eight towers, none lost,
      > no more time; the code plugins need no new field (they get
      > plies and shear planes). The second and third forms still to
      > build.
      > **Built 2026-12-05 (the item above):** the bent plate round a
      > built-up member's angle with question 50 (a). The second and
      > third forms traced, not built: the third reaches no joint (a
      > member runs on at all 199), the second is a new form of the
      > plan and the joint details.
      > **Built 2026-12-05 (the item above):** the second form — 8
      > joints more whole, none lost, no more time; at 318 ends the
      > angle the plan reads lies on the flange's inner face (open
      > question 57).
  45. **A refused turn weighed as a sum (decision 30), and the level
      names weighed the same way: on by default?** Measured on the
      eight private towers, the sum keeps a turn at 7 members (2 joints
      more whole, none lost, 31 joints better and 9 worse, 18 ends
      more) for a quarter more processor time; the level names within
      10° weighed so are kept at 8 of 117 members (8 joints better,
      none worse, none more whole) for about as much time again.
      Recommended: both stay off by default — the gain is small
      against the time, and the 9 joints laid out worse are each one
      more for a person to detail; the sum stays as a setting
      (`flange_sum`) for a tower where the time does not matter, and
      the level names wait for decision 29's plate, which reaches the
      ends more than a few degrees off that no name can. **Measured
      again with question 41's two rules (2026-12-03):** With 10° weighed member-wide on top of them no joint more whole (3 457 as without it), 8 joints better and none worse, 8 ends more on 16 plates more, the run about a quarter longer; 12 of the 280 ends never named are laid out. The level names stay off.
      > **Decision (2026-12-04):** *"Go ahead with recommendations but
      > keep in mind the speed of the calculations"* — as recommended:
      > the sum and the level names stay off by default; the sum stays a
      > setting.
  46. **Ends at most 5° off their flange refused for their own line:
      a wider practice value?** At 157 of the 251 joints whose only
      cause is a leg at most 5° off its flange, every end left is
      refused by one rule: its own line runs more than 2° out of the
      flange's face (decision 19; the detailing practice's
      `limits.pull_in_line_deg`, which a practice may set from 0° to
      5°). By the largest line among a joint's ends, a limit of 2.5°
      could reach at most 55 of these joints, 3° at most 141, 4° 145,
      5° 157 (344 ends in all name the limit: 146 up to 2.5°, 283 up
      to 3°). **Measured as a whole run with 3°** against
      the default: joints whole 3 829 → 3 942 (118 gained, 5 lost;
      61.9 % of the 6 365 the layout can lay out), 216 joints better
      and 25 worse, 149 bent plates fewer, no clash more left, no more
      time. Recommended: the default stays 2° until decided — decision
      19 says only a twist is pulled in, and how far an end's line may
      be pulled into the face by its bolts (at 3° about 5 mm in 100 mm
      of its length) is fabrication practice, not something the
      program can settle. A practice that accepts it sets
      `limits.pull_in_line_deg` to 3 today, with the result measured
      above. If 3° is wanted as the default, it is one value: 118
      joints gained and 5 lost on the eight towers; beyond 3° almost
      nothing more is reached (16 joints at most up to 5°).
      > **Decision (2026-12-04):** *"Go ahead with recommendations but
      > keep in mind the speed of the calculations"* — as recommended:
      > the default stays 2°; a practice that accepts more sets
      > `limits.pull_in_line_deg`.
  47. **Clashes after writing: the holding bolts and the outline of a
      plate placed clear of every member's solid from the start?**
      **Built 2026-12-03 for the bent plates and the holding bolts**
      (the item above; on by default: no joint whole before is lost
      and the run is 12 % faster): joints whole 3 829 → 3 883, a clash
      after writing the only cause at 171 → 111 joints. **Still open —
      an end's own bolts in a leg's nested piece:** where a leg's
      upper piece is nested in the lower one over the joint, the nuts
      of the bolts of ends bolted onto the lower piece (directly or
      through a plate) lie in the nested piece's steel: 79 rows at 31
      joints of the eight towers. Keeping them clear in the plan was
      tried and not kept (on two towers 4 joints whole gained, 6 lost,
      93 worse: the plan moves ends onto plates that fit no better).
      Recommended: leave it to the person — the row names the bolt
      and the piece; what solves it is the splice's own detail (the
      lap ended above the bracings' bolts, or the bracings moved),
      which the layout must not choose by itself. A flat plate's
      outline is already kept clear of the joint's steel (`plate_hits`);
      a notch round a member is a new outline form, open question 41
      (a).
      > **Decision (2026-12-04):** *"Go ahead with recommendations but
      > keep in mind the speed of the calculations"* — as recommended:
      > the nuts in a leg's nested piece are left to the person; the row
      > names the bolt and the piece.
  48. **The checks take a steep bracing for the joint's leg (the same
      fallback the hold rule left): by class there too?** Where a
      joint has no member of class leg, the checks take every member
      within 30° of vertical for the joint's leg. At 1 945 joints of
      the eight towers that is a member of class bracing, redundant or
      crossing, and in three places the answer is **not on the safe
      side**: (a) no riders' forces are added to the end bolts of such
      a member although it ends at the joint (753 members at 734
      joints, 1 715 ends bolted onto them; the riders together have
      more bolts than the member's own end at 495); (b) a plate
      carrying such a member's end counts as held by it (120 plates
      with no bolts of their own; nothing is said for them); (c) plate
      buckling's free length stops at its bolt (4 plates, length over
      thickness 38 → 43). No check was changed. Recommended: the checks
      take the joint's legs as the hold rule does — never a member of
      class bracing, redundant or crossing — so that (a) the riders
      are added (the end bolts' rows of those 753 members rise; the
      code plugins read the same groups and adapt, no plugin rule
      changes), (b) the 120 plates get the note of a plate held by
      nothing, (c) the free length runs on; all three stricter. The
      **core** has the same fallback where it works out what an end
      bolts onto (`member_ends::joint_leg`: 2 320 ends bolt onto such
      a member by it alone; 138 of the ends whose bolts join nothing
      are hangers or posts other ends are laid onto): changing it
      changes what the layout plans at those joints — a core change,
      asked here, recommended only after it is measured on a copy.
      **Measured on a copy (2026-12-03; nothing of it is in the
      program):** the structure checks of the eight private towers as
      laid out, with the one-case load tables — 17 285 member rows and
      26 927 joint rows (the plates' parts and the bolts onto a
      member). *The link crate's legs by class alone:* no member row
      changes; 1 524 joint rows are new (854 a member's end bolts, and
      its plate's steel there, with the ends laid onto it — the
      riders; 201 holding bolts; 141 bolts onto a member; 328 said not
      checked) and 1 061 are no longer made (496 holding bolts and 488
      bolts onto a member that were counted through the fallback's
      leg, 77 not checked); of the 1 192 new rows with a usage 238 are
      above 1.0 (the largest 16.2). Of the rows in both, 488 change
      (481 up, 7 down) and 96 go above 1.0 that were not (53 bolts
      onto a member, 36 holding bolts, 7 a member's bolts in a plate);
      the largest increase is 0.04 → 40.2 (a plate's holding
      bolts). *The core's `joint_leg` by class
      alone:* no member row changes; 1 548 joint rows are no longer
      made — 1 480 of them the bearing rows of the bolts onto a
      member: an end that names nothing then bolts onto nothing at a
      joint without a leg and is checked onto nothing —, 38 are new
      (not checked); 525 rows change (325 up, 200 down), 142 go above
      1.0 that were not and 5 no longer are. *Both together:* 2 602
      rows no longer made, 421 new, 570 changed (354 up, 216 down),
      113 above 1.0 that were not. **Recommended after the
      measurement:** the link crate's part as above — stricter almost
      everywhere, and it shows where riders overload a hanger's end
      bolts; the core's part **not as it stands**: it takes 1 480
      checks away. There an end naming nothing at a joint without a
      leg first needs a second fallback (the largest member running on
      through the joint, as the layout plans it), then the measurement
      again.
      > **Decision (2026-12-04):** *"Go ahead with recommendations but
      > keep in mind the speed of the calculations"* — as recommended,
      > in this order and on this condition: first the link crate's
      > checks take the joint's legs by class (never a member of class
      > bracing, redundant or crossing); the core's
      > `member_ends::joint_leg` only after a second fallback — the
      > largest member running on through the joint, as the layout plans
      > it — is built and measured on a copy, and only if it keeps the
      > bearing rows.

      **Built 2026-12-04 (the link crate's part, the item above):**
      the checks take the joint's legs by class; measured as above.
      **The core's part measured on a copy with the second fallback
      (2026-12-04; nothing of it is in the program):** no member row changes; the joints with a bearing row of the bolts onto a member 5 928 → 6 209 and those rows 10 444 → 10 765, but 33 joints lose every bearing row (79 rows) and 441 have fewer; of the rows in both 1 502 change (545 up, 957 down), 491 lose their usage, 186 are no longer above 1.0 and 116 are that were not; the layout run with it: joints whole 3 897 → 3 936 (119 gained, 80 lost), 788 joints better and 499 worse, joints written 5 595 → 5 467, ends laid out 13 853 → 13 854, plates 5 630 → 5 237, clashes left after writing 268 at 111 joints → 186 at 71, the run's processor time 2 473 → 2 214 s.
      The condition is not met, so the core is unchanged: open
      question 52.
  49. **Two plates holding themselves on the same stretch of one
      member: one row of bolts through both?** After bent plates and
      holding bolts are placed clear of the joint's steel, 63 rows of
      the eight towers are a plate against a plate or against another
      plate's holding bolt. Traced on two towers, 13 of 18 are two
      flat plates on one member, or on the two pieces of a member in
      line, each asking as many holding bolts of its own as its members have
      bolts (decision 7), on a flange too short for both rows.
      Telling the plan the first plate's outline as grown round its
      holding bolts was tried: 1 joint whole gained, 7 lost on two
      towers — the second plate is then refused, no place is found.
      Recommended: (a) where the two plates lie on the two faces of
      one flange, one row of holding bolts through plate, flange and
      plate, counted for both (as many as the larger of the two asks;
      each bolt checked in double shear with both plates' forces, as
      the shared bolt of two light ends, decision 2); (b) where they
      lie side by side on one face, one plate for both planes' ends.
      Counted in the plan too (2026-12-03): 24 ends are left because
      their plate would run into another plate already planned.
      > **Decision (2026-12-04):** *"Go ahead with recommendations but
      > keep in mind the speed of the calculations"* — as recommended:
      > (a) one row of holding bolts through plate, flange and plate
      > where the two plates lie on the two faces of one flange; (b) one
      > plate for both planes' ends where they lie side by side.
      > **Built 2026-12-04 (the item above):** (a), on by default —
      > 30 joints more whole on the eight towers, none lost, 2.3 % more
      > time. (b) still to build: counted the smaller part, and only
      > where the two pieces in line are one part.
      > **Decision (2026-12-04):** *"Go ahead with recommendations"* — (b) is left
      > as it is unless one diagnostic run on all eight towers shows
      > clearly more than 12 joints it would reach.
  50. **The ends left on a flange's inner face: a bent plate round a
      built-up member's angle; smaller holding bolts on a narrow
      leg?** With a bent plate's flat held by as many bolts as its
      members have, 447 ends at 303 joints of the eight towers are
      still left on an inner face (the only cause at 151 joints).
      (a) 270 ends at 156 joints (the only cause at 98) bolt onto a
      **built-up member**: traced on two towers (48 ends), each is two
      angles back to back, the end on the inner face of the
      back-to-back leg of the angle facing it, running towards that
      angle's outstanding leg, whose outer face is free — where a bent
      plate's flat lies at a single angle. It is not tried: the flat
      carries no member, and the joint details read the angle a
      plate's own bolts pass through from the first member on the
      plate. Recommended: `[plate.leg_bolts]` may name the angle of a
      built-up member (an additive field of the structure file — a new
      file version —, read by the joint details and the clash check: a
      core change, asked here), then the bent plate there, with the
      note a plate on a built-up member's angle already carries (the
      stitch bolts not checked); decided together with question 44.
      (b) 91 ends at 88 joints (the only cause at 29): the other leg
      is too narrow for holding bolts of the ends' own size.
      Recommended: left to the person — a smaller holding bolt would
      mix bolt sizes within the joint (the joint keeps one size, O49
      stage 1c); if a size smaller is wanted there, count first how
      many of the 88 joints it reaches. (c) 14 ends at 14 joints (the
      only cause at 12): the member bolted onto is itself laid out on
      a welded plate in its own plane, whose place the bent plate does
      not follow; and the flat into another part (34 ends), a plate of
      other ends on the other leg's face (25), no clear place for the
      holding bolts (10), the bend (3). Recommended: by hand.
      Both are new forms the joint checks and the code plugins would
      read (the plugins adapt; no plugin rule changes): a decision
      first. Until then the rows stay, each naming the two plates.
      > **Decision (2026-12-04):** *"Go ahead with recommendations but
      > keep in mind the speed of the calculations"* — as recommended:
      > (a) `[plate.leg_bolts]` may name the angle of a built-up member
      > (an additive field, a new file version), then the bent plate
      > there, built together with question 44; (b) left to the person;
      > (c) by hand.
      > **Built 2026-12-05 (the item above):** (a), structure file
      > version 36 — 10 joints more whole on the eight towers, none
      > lost; 22 of the 117 ends on a built-up member's inner face laid
      > out (most of the rest lie a few degrees off the flange).
      > **Timed again on a quiet machine (2026-12-05):** both runs in
      > one sitting, tower by tower side by side, nothing else running —
      > 3 972 s without the rule, 3 960 s with it (0.3 % less, each
      > tower within ±5 %): it adds no time and stays on (the 9 % first
      > measured was the machine's other work).
  51. **A part of several pieces turned as a whole?** The pieces of
      a member given one part through a joint are no longer turned
      alone (2026-12-04): 39 joints of the eight private towers that
      a turn of one piece had laid flat are no longer whole (6 are
      gained), and 975 notes say where a turn was not made.
      Recommended: build next — the run turns a part as a whole (all
      its pieces by the same angle), the turn weighed at every joint
      of every piece as a member's turn is weighed at its two ends
      now, and made only where no joint is laid out worse; measured
      against this step. A layout rule only: no check, core, plugin
      or file format change.
      > **Decision (2026-12-04):** *"Go ahead with recommendations"* — as
      > recommended: the run turns a part's pieces together by one
      > angle, weighed at every joint of every piece, made only where
      > no joint is laid out worse.

      **Built 2026-12-05** (the item "A part of several pieces turned
      as a whole"), **off by default**: on against off, 32 joints
      gained and 19 lost, the run a fifth longer — open question 56.
  52. **The core's joint leg where a joint has no leg (question
      48's second part): judged by which condition?** Decided
      2026-12-04: the core's `member_ends::joint_leg` changes only
      after a second fallback — the largest member running on
      through the joint — is measured on a copy, and only if no
      bearing row is lost and the answers are stricter or equal.
      Measured (2026-12-04, the numbers under question 48): more
      joints get a bearing row (5 928 → 6 209) and the layout lays
      out 39 joints more whole in less time, but 33 joints lose
      every bearing row (no member runs on through them), 957 rows
      fall where 545 rise, and the layout loses 80 joints that were
      whole. The condition is not met and, as written, no change of
      what an end bolts onto can meet it: the riders' forces move
      from the hanger's end bolts to the chord's flange, so rows
      fall on one member where they rise on the other.
      **Recommended:** (a) keep the core as it is until decided —
      the link crate's checks already take the legs by class, which
      was the unsafe part; (b) if the core is to follow, judge it
      by another condition: no end that bolts onto a member today
      bolts onto nothing afterwards (a third fallback — the steep
      member as today where no member runs on through the joint —
      keeps the 33 joints' rows), and every force is still followed
      to a member running on; (c) trace the 80 joints the layout
      loses first, and build it with its own entry in the data
      model, since the member ends' conditions, the rigid offsets
      and the layout all read it.
      > **Decision (2026-12-04):** *"Go ahead with recommendations"* — as
      > recommended: (a) the core's `member_ends::joint_leg` stays as
      > it is; (b) if it is ever to follow, it is judged by "no end
      > that bolts onto a member today bolts onto nothing afterwards",
      > with the third fallback; (c) the 80 joints the layout loses
      > are traced first.
  53. **The own bolts of a plate on a flange's inner face are drawn
      from the outer face.** Found 2026-12-04 while the shared row was
      built: the joint details place a plate's own bolts onto a member
      (`[plate.leg_bolts]`) on the flange's outer face with the plate's
      thickness beyond it, whichever face the plate lies on. For a
      plate on the inner face the bolt's length and its place across
      its axis are right, but it is drawn shifted along its axis by
      the plate's thickness — the head inside the plate, the nut clear
      of the outer face — and the clash check after writing tests it
      there (the plan places such a bolt with its head behind the
      flange and its nut over the plate). The checks' rows do not read
      that offset. Recommended was: draw it where it is (the
      head on the flange's outer face, the nut over the inner plate),
      then measure the layout and the checks' rows on the eight towers
      before and after: the clashes found after writing at the plates
      on an inner face change with it. **Built 2026-12-04** (the item
      above: a correction of the joint details' geometry; no joint
      whole gained or lost, no check row across 1.0).
      > **Decision (2026-12-04):** *"Go ahead with recommendations"* — accepted as
      > built: the geometry correction it is.
  54. **A plate on a face a leg's nested piece covers: does the clash
      check miss it?** Found 2026-12-04 on an invented joint (the item
      above that draws a plate's own bolts where the plate lies): the
      plate lies on the inner face of a leg's lower piece over the
      stretch where the nested upper piece's flange lies on the same
      face, and the clash check says nothing between the two.
      Recommended: trace it on that joint first (a hand count of the
      two solids against the clash check's pieces), then count on the
      eight towers how many plates lie on a face a nested piece
      covers; nothing changed until then.
      > **Decision (2026-12-04):** *"Go ahead with recommendations"* — as
      > recommended: traced first, nothing changed until traced; if
      > the clash check has a real gap, it is closed next, before any
      > new rule.

      **Built 2026-12-04** (the item "A plate against a member lapping
      the one it lies on"): the pair was never tested — a real gap,
      closed in the check and in the plan; 16 plates at 10 joints of
      the eight private towers lay in a lapped piece, none of those
      joints counted whole; no joint whole gained or lost.
  55. **The member's own check and a gusset thicker than the
      section's gap.** A built-up end astride a gusset the layout made
      thicker than its section's gap (question 44) has two shear
      planes by its plies, and the joint checks take them. The core's
      member ends (`member_ends::worked_planes`) count two planes only
      where the plate *fills* the section's gap (`fills_gap`: no more
      than the gap, at most 2 mm less): for such an end they work out
      one, which is not proved, so the member's design data count —
      two planes where the data give them, else one. On the safe side
      today (never more planes than before). **Open — Recommended:**
      the core takes a plate the end's two angles are astride as
      filling the gap whatever the section's gap (the same rule as the
      joint details: the angles are as far apart as the gusset at the
      joint) — a core change, so asked first; measured on the eight
      towers before and after (the members' rows of the ends astride),
      no interface or plugin change.
      > **Decision (2026-12-05):** *"Ok with recommendations"* — as
      > recommended: the core (`member_ends::worked_planes` /
      > `fills_gap`) takes a gusset a built-up end is astride as filling
      > the end's gap; the core change is approved, the checks and the
      > plugins adapt, said.

      **Built 2026-12-05** (the item "A built-up end astride a gusset:
      the member's own shear planes"): two planes where the plate is no
      more than 2 mm thinner than the gap or thicker; 177 ends at 140
      joints of the eight private towers; their structure checks at
      level 3 and the layout unchanged (byte for byte), no time added.
  56. **A part's pieces turned together: on by default?** Built
      2026-12-05 as decided (question 51), a layout rule only, and
      measured on the eight private towers with the rule on against
      off: joints whole 4 077 → 4 090 (32 gained, 19 lost); 172 joints better and 135 worse; joints written 5 831 → 5 856; ends laid out 14 323 → 14 427; plates 5 990 → 6 082 (bent 749 → 779, with bolts of their own 5 304 → 5 362); clashes left after writing 282 at 116 joints → 308 at 131; the run's processor time 3 094 → 3 714 s (20 % more). 171 parts are turned to lay an end flat and 148 half a turn; 17 of the 19 joints lost are joints of a turned part's own pieces (2 are not): the test compares with the first plan made without the parts' turns, and the run without the rule ends with more ends laid out at those joints than that plan has (why — the other members' turns made after it, or the plates the turns are weighed without — is not traced yet).
      It is **off by default**: the run's time rises by a fifth, above
      the tenth a new rule may add, and whole joints are still lost.
      **Open — Recommended:** keep it off; next (a) the 19 lost
      joints traced and the test's floor taken from what the run
      without the parts' turns writes there, (b) a turn taken back
      planned again at the touched joints only (the time: each
      taking-back writes a round again); turned on when it loses no
      whole joint and adds less than a tenth, measured again.
      **Traced 2026-12-05** (`one_part_together` stays off;
      [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-parts-pieces-turned-together-the-joints-lost-traced-question-56)):
      at 17 of the 19 a piece of a turned part ends or runs through (10
      turned by an angle, 7 half a turn). At 11 fewer ends are laid out
      — at 9 of them an end the run without the rule had on a plate bent
      by a few degrees lies 5° to 6° off the part's flange after the
      part's turn, beyond what such a plate takes; it had come to that
      plate through the members' own turns weighed after the first plan,
      so the test's floor (that plan) had fewer ends there than the run
      writes. At 8 as many ends are laid out but 1 to 4 clashes are left
      after writing: the test counts ends only. **Open — Recommended:**
      the floor from what the run without the parts' turns writes at
      each joint (ends and clashes), the parts' turns as one last round
      after it, a turn taken back where a joint of its pieces is then
      written worse, the touched joints planned again only; measured,
      and turned on only with no whole joint lost and less than a tenth
      more time.
      > **Decision (2026-12-05):** *"Ok with recommendations"* — as
      > recommended: `one_part_together` stays off and is made right —
      > the floor taken from the run without the parts' turns (ends and
      > clashes), a last round that takes a turn back where a joint of
      > its pieces ends below that floor, only the touched joints planned
      > again; turned on only if it loses no whole joint and adds less
      > than about a tenth of the time. Still to build.

      **Built 2026-12-05** (the item "A part's pieces turned together as
      a last round"): no whole joint lost (4 093 → 4 114 whole), but the
      run's time 50 % more — it stays off; the next step is open
      question 62.
  57. **A built-up end astride a gusset on a flange's face: the
      other angle read where the first lies on the inner face?** The
      second form of question 44 (built 2026-12-05) reads an end of two
      angles back to back as one of its angles — the one whose legs run
      along the section's own axes — and seats it on the flange as a
      single angle; at 318 built-up ends of the eight private towers (in
      the rows of every plan of the run) that angle lies on the flange's
      **inner** face, where no plate is laid out, though its other angle
      would lie on the outer face and could take the plate there. Reading
      the other angle needs the end's section read with its axes turned
      (the angle's legs then run along the section's negative axes) in
      the plan and in the joint details alike — a change of how an end's
      section is read, not of a file field. **Open — Recommended:** count
      first how many of the 318 lie flat, leave over the toe and are the
      only end left at their joint (the joints it could make whole); build
      it only if that is more than a few dozen joints, behind its own
      setting, measured as every step.
      **Counted 2026-12-05** (the rows of the final plans: 311 ends; a
      diagnostic run for the slope): every one lies flat (that is
      tested before the face), 222 leave the joint over the toe, 89 do
      not. They stand at 253 joints; built-up members are the only cause
      at 38 of them, and only at **2** is every built-up end left such an
      end, leaving over the toe — the joints the other angle's reading
      could make whole. Far fewer than a few dozen: by the
      recommendation it is not built.
      > **Decision (2026-12-05):** *"Ok with recommendations"* — as
      > recommended: built only if the count shows more than a few dozen
      > joints; the count found 2, so it is not built.
  58. **An end whose leg's back faces away from the face it is planned
      on.** 1 183 ends left with *"its outstanding leg points towards the
      flange (it would stand on the plate)"*, the only cause at 282
      joints — the largest group of the leg off its flange (the item
      above): the end lies on the right flange but the wrong way round,
      its back away from the flange's outer face, so neither a turn that
      keeps its other end flat, a plate bent by its few degrees nor a
      plate in its own plane takes it. Seated on the same flange's
      **inner** face its back faces the flange; where it leaves the joint
      over the toe it stays clear of the angle's other leg. **Open —
      Recommended:** try such an end on the flange's inner face (its
      line moved across the flange by the face it now lies on — framing
      eccentricity, said in the notes, NOT ON THE SAFE SIDE with its
      three parts where the code's rules for angles bolted by one leg do
      not cover it), at most 20° off, leaving over the toe, then by the
      rules of an end on that face (bolted flat within the pull-in, a
      plate bent by its few degrees); behind its own setting, measured.
      Expected: at most 77 joints whole (every such end at most 20° off
      and over the toe; 55 at most 5°), fewer where the inner face's
      rules refuse the end; time: one more strip for each end now
      refused — a few per cent at most.
      > **Decision (2026-12-05):** *"Ok with recommendations, speed part after part 30"* — as recommended: built behind
      > its own setting, off by default, and measured; turned on only
      > with no whole joint lost and within the speed rule (less than
      > about a tenth more time). For the part after the speed part
      > (L35).

      **Built and measured 2026-12-08**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#an-end-whose-legs-back-faces-away-from-the-face-it-is-planned-on-question-58);
      `LayoutSettings::back_to_inner_face`, off here, on since question
      65; `--no-back-to-inner-face`): counted first, 745 such ends at 589 joints
      at most 20° off and leaving over the toe; tried on the inner face
      only where both flanges refuse the end, the seat kept in a plan
      only where it lays out more ends (or as many on fewer plates), each
      seated end said NOT ON THE SAFE SIDE with its three parts. Measured
      on the eight private towers against the defaults in one sitting:
      joints whole 4 122 → 4 123 (13 gained, **12 lost** — one joint, its
      mirror images and the same joint on two more towers), 57 joints
      better and 22 worse, processor time 1.3 % less. A whole joint is
      lost: off by default (open question 65). **On by default since
      2026-12-08** (question 65: the plan's leak fixed and the run's
      guard built; no whole joint lost).
  59. **An end a few degrees off on a flange's inner face, running
      towards the other leg.** 459 ends at most 10° off (175 at most 5°),
      the only cause at 77 joints: on the inner face an end running
      towards the angle's other leg goes onto a plate bent round that
      leg ([J2b](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#measured-j2b-the-bent-plate-2026-11-19)) only where it lies flat; a few degrees
      off, it is left ("turn it, or lay it out by hand"). **Open —
      Recommended:** the plate bent round the other leg with its bend
      made by 90° less the end's few degrees, so that its far flat lies
      in the end's own plane (the bend checked as every bent plate's,
      the end bolted flat on it), for ends at most 10° off; behind its
      own setting, measured. Expected: at most 77 joints whole; time:
      none to speak of (one more bend angle where the plate is already
      tried).
      > **Decision (2026-12-05):** *"Ok with recommendations, speed part after part 30"* — as recommended: built behind
      > its own setting, off by default, and measured; turned on only
      > with no whole joint lost and within the speed rule. For the part
      > after the speed part (L35).

      **Counted 2026-12-08, not built yet** (question 58 built first:
      this one needs a new plate shape). On the eight private towers with
      the defaults, 1 196 ends at most 10° off run towards the other leg,
      over the heel, on a flange's inner face (at 766 joints); at 802 of them (583
      joints) the end's bolted leg holds the flange's direction within 1°,
      so the far flat can be turned about the bend line into the end's
      own plane; at the others the flat would need a twist as well. To
      build: the bent plate's far flat turned about its bend line by the
      end's few degrees (the bend made by 90° less them), the bend's angle
      written and drawn as the plate's, the end bolted flat on it.

      **Built (first form) and measured 2026-12-08, off**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-bent-plates-far-flat-turned-into-the-ends-own-plane-question-59-first-form);
      `LayoutSettings::tilted_over_heel`, **off by default**;
      `--tilted-over-heel`): an end at most 10° off, its bolted leg holding
      the direction of what it bolts onto within 1°, onto the plate bent
      round the other leg with its far flat in the end's own plane as drawn,
      the bend line where the two flats' middle planes meet; no file
      format change (`[plate.bend]` holds any angle, each flat its own
      outline). Measured on the eight private towers against the defaults
      in one sitting: joints whole 4 135 → 4 129 (none gained, **6 lost**),
      34 joints better and 49 worse, processor time 5.0 % less; **no end**
      laid out on a turned flat — refused because the end's plane as drawn
      passes above the corner of the angle (60 ends), the other leg's face
      holds a plate already (121), no room for the holding bolts (45). Off
      (open question 66).
  66. **The turned flat about the bent plate's own bend line?** (asked
      2026-12-08.) Question 59's first form lays the far flat in the end's
      own plane as drawn; that plane often passes above the angle's corner
      or far from the flange's inner face, and no end is laid out.
      **Open — Recommended:** the far flat turned about the bend line of
      the plate as it is bent today (its flat in the flange's inner face's
      plane, J2b), the end moved square onto it as every end on a bent
      plate is drawn, its bolts placed on the flat by their own distances
      along it (read across the bend from the end as drawn, the pull-back
      checked there); the flat on the other leg merged into a plate the
      ends there lie on, as the bent plate's flat is today; behind the same
      setting, measured. Expected: up to 77 joints whole (the count of
      2026-12-05); the 6 lost joints traced first.
      > **Decision (2026-12-08):** *"go ahead with recommendations"* — as
      > recommended: the 6 lost joints traced first; then the far flat
      > turned about the bent plate's own bend line (depth t_a − tp/2), the
      > end moved square onto it as the joint details already do within
      > 10°, its bolts by their distances along the flat (s = (Q − B)·w,
      > s ≥ 0), the flat on the other leg merged into a plate already on
      > that face, the turn words kept in the refusals; behind the same
      > setting, off by default, measured; on by default only if no whole
      > joint is lost and the time stays within a tenth (question 63's
      > rule).

      **Traced and fixed 2026-12-08**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-six-joints-lost-with-the-turned-flat-traced-question-66)):
      at the 6 joints the member the end bolts onto is built up; without
      the setting the end goes onto the other flange, on a plate bent by
      its few degrees on the angle facing it (question 60), and the joint
      is whole; with it the inner face took the end first and the turned
      flat then asked more than the longest pull-back. Not the words: the
      refusals still carry those the run turns for. The turned flat is now
      tried last (after both flanges and the inner-face seat). Measured
      with the setting on against the defaults: joints whole 4 135 →
      4 135 (none gained, none lost), 30 joints better and 6 worse,
      processor time 3.2 % less; still no end laid out on a turned flat
      (the flat as the first form draws it).

      **Built and measured 2026-12-08, off**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-far-flat-turned-about-the-bent-plates-own-bend-line-question-66);
      `LayoutSettings::tilted_over_heel`, **off by default**;
      `--tilted-over-heel`): the far flat turned about J2b's bend line by
      the end's few degrees, the end moved square onto it (each point by
      its distance along the flat, s = (Q − B)·w), its pull-back read
      across the flat past the bend's run (tp/2 + r)·tan(φ/2), the holding
      bolts' gauge kept clear of a bend turned towards their nut, the flat
      on the other leg merged into a plate there held by bolts of its own;
      each such end NOT ON THE SAFE SIDE in two parts (the twist, the move
      as a framing eccentricity); no file format change. Found on the way:
      the first form took the flat's normal from the other leg's face (a
      name used twice), so it never turned the flat. Measured on the eight
      private towers against the defaults in one sitting: joints whole
      4 135 → 4 175 (45 gained, **5 lost**), 187 joints better and 25
      worse, 234 ends on a turned flat at 177 joints (moved 1 mm median,
      57 mm at most), clashes left 351 → 395 (all the new ones at 11
      joints with such an end), processor time 3.5 % more. The 5 lost are
      knock-ons of the run's turns (a member turned for one end more at
      its other joint, or moved there onto a turned flat, is then left or
      runs 1 mm into a nut here). Off (open question 67).
  67. **A run guard for the turned flat?** (asked 2026-12-08.) With
      question 66 the run loses 5 whole joints, each a knock-on of a
      member turned or moved for an end on a turned flat at its other
      joint (the run weighs a turn by the ends laid out, not by whole
      joints), and 11 joints not whole before get 44 more clashes where
      two ends moved square onto their flats run into each other (the plan
      reads the ends where they are drawn). **Open — Recommended:** a run
      guard for the turned flat as questions 64's and 65's (its own sets,
      the joint planned without the turned flat where a whole joint is
      lost, the guard's flags 8 → 9), and the plan reading each end on a
      turned flat where it is moved to; behind the same setting, measured;
      on by default only with no whole joint lost and within the tenth.
      Expected: up to 45 joints whole more, none lost; time: a few per
      cent.
      > **Decision (2026-12-09):** *"Unless it's very critical go ahead
      > with recommendations"* — as recommended: the run guard for the
      > turned flat (its own guard sets, the joint planned without the
      > turned flat, the guard's flags 8 → 9), the plan reading each end on
      > a turned flat where it is moved to; the move square onto the flat
      > bounded by a layout setting, by default the smaller of 10 mm and the
      > plate's thickness (an end needing more left, said), measured with
      > 10 mm alone too; the run's turn weighing looked at (a turn counted by
      > ends laid out, not by whole joints), whole joints weighed first where
      > that helps, behind its own setting if it changes the defaults'
      > outputs; then `tilted_over_heel` measured again, on by default only
      > with no whole joint lost and within the tenth.

      **Guard and ends read where moved, built 2026-12-09**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-runs-guard-for-the-turned-flat-and-the-ends-read-where-they-are-moved-question-67);
      `LayoutSettings::turned_weighed`, `turned_solids`, on;
      `--turned-unweighed`, `--turned-read-drawn`): measured with the
      turned flat on against the defaults in one sitting: joints whole
      4 135 → 4 183 (53 gained, 5 lost), 184 joints better and 15 worse
      (without the guard 25), processor time 6.3 % more (without the guard
      4.9 %); 8 joints whole more than question 66's run where an end ran
      into a moved one. The 44 more clashes were not moved ends: members
      running through as one part where they cross, said once every end of
      their joint is laid out. The 5 lost joints are the same: knock-ons
      of a member's turn or roll at its other joint, which a guard weighing
      one joint at a time does not reach.

      **The move's bound, built 2026-12-09**
      (`LayoutSettings::turned_move_max`, 10 mm; `turned_move_by_plate`,
      off): 10 mm alone 4 186 joints whole (53 gained, 2 lost), the
      smaller of 10 mm and the plate's thickness 4 176 (43 gained, 2
      lost) — the decided default measured worse in whole joints, so
      10 mm alone is the default. Three of the five lost joints come back;
      2 are still lost (one joint and its mirror image on one tower).

      **The run's turn weighing, looked at 2026-12-09, not built:** the 2
      joints still lost are a member's roll changed by the run's turn
      stage by less than a degree for a turned flat at its other joint;
      its nut then runs 1 mm into a member at the joint lost. The turn is
      weighed by the ends laid out over the member's joints and by whole
      joints only after writing (L25's flange turns); a guard weighing one
      joint at a time does not reach it. Not built in this part (open
      question 68). **`tilted_over_heel` measured again:** with the guard,
      the ends read where moved and the bound, against the defaults:
      4 186 joints whole (53 gained, **2 lost**), processor time 3.3 %
      more — a whole joint is lost, so it stays **off** (question 63's
      rule).
  68. **The turned flat's last 2 lost joints** (asked 2026-12-09). With
      question 67 built the turned flat gains 53 whole joints and loses 2
      (one joint and its mirror image on one tower): a member's roll
      changed by the run's turn stage by less than a degree for an end on
      a turned flat at its other joint, its nut then 1 mm into a member at
      the joint lost. **Open — Recommended:** a turn the run takes where
      one of the member's joints counts an end on a turned flat weighed by
      whole joints over the member's joints first (taken back where it
      loses one), behind its own setting, acting only with
      `tilted_over_heel`; measured, then `tilted_over_heel` on by default
      only with no whole joint lost and within the tenth. Expected: the 2
      kept, a few of the 53 lost at most; time: a few per cent. (Or: the
      turned flat on as it is, 53 gained and 2 lost.)
      > **Decision (2026-12-09):** *"Unless it's very critical go ahead
      > with recommendations"* — as recommended: where one of a member's
      > joints counts an end on a turned flat, the run weighs that member's
      > turn by whole joints first over its joints and takes the turn back
      > where it loses one; behind its own setting, acting only with
      > `tilted_over_heel`; measured. Then `tilted_over_heel` on by default
      > only if no whole joint is lost against the defaults and the
      > processor time stays within a tenth (question 63's rule); else it
      > stays off, with what is still lost said.

      **Built 2026-12-09**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-turn-by-a-turned-flat-weighed-by-whole-joints-first-question-68);
      `LayoutSettings::turned_whole_first`, on, acting only with the
      turned flat; `--turned-turns-by-ends` leaves it out): once the run
      has written, it is made again with such turns taken back (each
      member once), and a member whose joints are then whole more often
      keeps its roll as before; where none does, the run as first written
      is kept. Measured with the turned flat on against the defaults, the
      three sets in one sitting: joints whole 4 135 → 4 188 (53 gained,
      **none lost**), 166 joints better and 10 worse, processor time 8.1 %
      more (the turned flat without the rule: 4 186, 53 gained and 2 lost,
      4.3 % more). 60 turns weighed on seven towers, 4 taken back on one
      (the member that lost the 2 joints, a member meeting it there, and
      their mirror images); the 2 joints are whole again, nothing else
      changed.

      **`tilted_over_heel` on by default, 2026-12-09**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-turned-flat-on-by-default-question-68);
      `--no-tilted-over-heel` gives the run before): no joint whole lost
      against the earlier defaults and the processor time within a tenth
      (8.1 % more in the first sitting, 7.1 % in a second with the new
      default's binary, its files the measured run's byte for byte) —
      question 63's rule met.
  69. **Ends a few degrees off with their outstanding leg towards the
      flange: what is tried for them?** (asked 2026-12-09.) With the
      turned flat on by default (4 188 of the 6 852 joints of the eight
      private towers whole), the joints not whole counted by their only
      cause: an end lying off its flange with its outstanding leg towards
      the flange 213; an end lying off with no weld in the practice 204; a
      clash left between two parts the layout leaves as drawn (members
      running through as one part, built-up ends it does not lay out; at
      most 10 mm) 164; a plate running into a part 145; a plate nothing
      would hold 111; and 228 joints with nothing for the layout. Of the
      213, 103 are at most 10° off: at 58 of them the end's pull-in is
      refused too (question 46's line, 38; another end bolting onto it,
      20); at the other 45 (50 ends, nearly all single angles planned on
      the flange's outer face, redundants and bracing) no form is said to
      be tried — the welded plate in its own plane is refused (the
      outstanding leg would stand on it), and neither question 58's seat
      on the inner face nor question 66's turned flat is said. **Open —
      Recommended:** trace these 50 ends first (which forms each is tried
      with, and why each is refused: where it leaves the joint, which way
      its back faces), then propose the form with its measured count;
      nothing built before. Expected: at most 45 joints whole (the 58
      others wait on question 46's practice value); time: the trace only.
      > **Decision (2026-12-09):** *"Unless it's very critical go ahead
      > with recommendations"* — as recommended: trace the 50 ends first
      > (which forms each is tried with, why each is refused), then build
      > the form the trace points to, behind its own setting, measured; on
      > by default only by question 63's rule (no whole joint lost against
      > the defaults, within a tenth of the processor time).

      **Built 2026-12-09**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#an-end-with-its-back-away-leaving-over-the-heel-onto-the-turned-flat-question-69);
      `LayoutSettings::back_over_heel`, **off by default**, acting only
      with the turned flat; `--back-over-heel` turns it on). Traced: 31 of
      the 50 ends have their leg's back away from the outer face and
      leave the joint over the heel — the inner face's seat takes only
      ends over the toe, the turned flat only ends read on the inner
      face's side. Such an end is now read on the inner face's side onto
      the turned flat, with that form's bounds. Measured against the
      defaults, in one sitting: joints whole 4 188 → 4 228 (40 gained,
      **none lost**), 64 joints better and 15 worse, 67 more ends on a
      turned flat, processor time 5.6 % more. Question 63's rule is met,
      but it stays off until question 70's fix (the turned flat's plates
      fall a few millimetres short of the checks' distances).
  70. **The turned flat's plates a few millimetres short of the checks'
      distances** (asked 2026-12-09). The structure checks (ASCE 10-97)
      run with no error on the eight private towers with the turned flat
      on; of the 183 plate rows failing anew against the turned flat off,
      nearly all are at ends on a turned flat: 46 edge or end distances
      short by less than 0.1 mm, 22 short by 1–4 mm, 5 asked by the force,
      about 35 end distances of an end laid onto another end, 16 bolts not
      within the flange of the end they bolt onto
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-structure-checks-with-the-turned-flat-on-question-70)).
      Traced: the flat's outline is drawn with the end's own edge and end
      distances, not the plate's; the plan reads an end's bolts up to
      about 3 mm short of where the joint details draw them where its axis
      runs a few degrees out of the flange's plane and its leg lies off
      the work point; the outline touches its distance and is written to
      0.1 mm. The checks find each of them. **Open — Recommended:** fix
      all three — the outline round each bolt with the larger of the
      end's and the plate's distances, the bolts read where the joint
      details draw them (the heel's offset along the end too), the
      outline rounded outwards — and measure (joints whole, the checks'
      rows) against the defaults; then count the ends onto other ends.
      Expected: the 68 rows short of their distances pass; a few joints
      may be lost (a larger flat runs into more); time: one part. Then
      question 69's form (`back_over_heel`, 40 joints whole more, none
      lost, 5.6 % more time, off) measured again with the fix and turned
      on by question 63's rule.
      > **Decision (2026-12-09):** *"Unless it's very critical go ahead
      > with recommendations"* — as recommended: fix all three, measured
      > (joints whole, the checks' rows) against the defaults; then count
      > the ends onto other ends; then question 69's form measured again.

      **Built 2026-12-09**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-turned-flats-plate-keeps-the-checks-distances-question-70);
      `LayoutSettings::turned_plate_distances`, **on by default**, acting
      only with the turned flat; `--no-turned-plate-distances` gives the
      run before). The flat's outline round each bolt with the larger of
      the end's and the plate's distances (the plate of no member's class,
      the weakest steel at the joint: on the safe side), round the bolt
      where the joint details draw it (read in 3D: the end's gauge line
      through the work point, its leg seated along its own normal), grown
      by 0.2 mm for writing (on the safe side). Against it off, in one
      sitting: joints whole 4 188 → 4 188 (none lost), processor time
      1.9 % more; the members' rows unchanged; edge and end distances
      failing anew in turned flats' plates 78 → **0**; rows failing anew
      against the turned flat off 151 → 49. The ends laid onto other ends
      and the bolts not within a flange left (6 and 16) are all at ends
      left for a hand detail (their default drawing; the joints not whole).
  71. **Question 69's form on: which new failing rows count?** (asked
      2026-12-09). Measured again with question 70's fix against the new
      defaults: `back_over_heel` gives joints whole 4 188 → 4 228 (40
      gained, **none lost**), processor time 5.1 % more, no edge or end
      distance failing anew, the members' rows unchanged; but 33 plate
      rows fail anew at joints with an end on a turned flat — 24 net
      sections of the plate (asked by the forces; the layout sizes no
      plate by them; 9 % of the 271 new plate rows, against 14 % of all)
      and 9 at ends left for a hand detail (their default drawing)
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#an-end-with-its-back-away-leaving-over-the-heel-onto-the-turned-flat-question-69)).
      By this step's rule (no new failing row at its ends) it stays off.
      **Open — Recommended:** count only rows the layout's geometry
      decides (distances, fits, clashes) at ends it lays out — not rows
      asked by the forces nor rows at ends left for a hand detail — and
      turn it on (the rule then met). Expected: 40 joints whole more;
      time: a commit.
      > **Decision (2026-12-09):** *"Unless it's very critical go ahead
      > with recommendations"* — as recommended: a form is turned on by
      > default only if no row the layout's geometry decides (distances,
      > fits, clashes) fails anew at the ends it lays out; rows asked by
      > the forces and rows at ends left for a hand detail do not count
      > and stay reported.

      **Rule written 2026-12-10**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#which-new-failing-rows-count-for-a-form-on-by-default-question-71));
      nothing in the program. Measured by it, one sitting against the
      defaults (the checks run on the written files, every joint
      counted): `back_over_heel` gives joints whole 4 188 → 4 228 (40
      gained, none lost), processor time 2 740 → 2 892 s (5.5 % more);
      57 plate rows fail anew — 40 asked by the forces, 9 at ends left
      for a hand detail, and **8 the geometry decides**: a plate's end
      distance at a provisional holding bolt along the bolt's force, 20.9
      mm against 21 mm, at two joint designs (four faces each). The rule
      not met, it **stays off**; open question 73.
  72. **The checks' rows at ends left for a hand detail** (asked
      2026-12-09). Of the rows failing anew with the turned flat, every
      "end laid onto another end" (6) and "bolt not within the flange"
      (16) is at an end the layout left for a hand detail: the checks
      read that end's default drawing, which nobody made, and count it
      failing like a detailed joint. **Open — Recommended:** the plate
      checks say such a row "at an end left for a hand detail (not
      detailed)" in its words and keep it apart in the counts, as the
      not-detailed joints are (a change to the checks' words in the
      structure app, no plugin rule); nothing built before. Expected: the
      rows said for what they are; time: a part.
      > **Decision (2026-12-09):** *"Unless it's very critical go ahead
      > with recommendations"* — as recommended: the plate checks say a
      > row is at an end left for a hand detail and count such rows apart,
      > the way the joints not detailed are counted; the row keeps its
      > result (never hidden), its status says "left for a hand detail";
      > the results, the joint checks, the report and the command line's
      > summary show the count.

      **Built 2026-12-09**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-groups.md#a-row-at-an-end-left-for-a-hand-detail-question-72);
      `ohl_structure_link::hand_rows`, `PlateUsage::hand`; no file format,
      layout, plugin or core change). A row is at such an end where its
      own member is one, the ends laid onto its member's end name one,
      every misfit it names lies at one, or its governing bolt carries
      one; its usage, misfit and colour unchanged, its *Part* ending
      "— left for a hand detail (P1)"; counted apart in the results (the
      case's summary, a row under the joints' usage per check), Joint
      details' joint checks, the structure report and
      `ohl-structure-report`'s summary.
      Measured on the eight private towers as laid out with the defaults (one
      case each, the checks run on the written files): of 29 523 plate rows 4
      724 are at ends left for a hand detail (at 1 501 joints); of the 4 263
      rows failing 1 984 are (at 1 107 joints) — 1 744 of them the rows that
      do not fit as assumed, every one of those, the rest 180 its bearing and
      end bolts mostly — so 2 279 rows fail at ends laid out. Every usage,
      misfit and word of the rows the same as before, byte for byte.
  73. **A plate's end distance at its holding bolts, along the bolt's
      force** (asked 2026-12-10). With the defaults 277 plate rows fail
      by the plate's end distance at a provisional holding bolt (the
      bolts holding a plate on a member), read along the bolt's force:
      84 less than 2 % short (a few tenths of a millimetre), 191 by
      2–6 % (about a millimetre), 2 more. The layout grows the plate
      round its holding bolts with the member's distances along the
      member, not the checks' end distance in the plate along the
      force. Question 69's form adds 8 such rows (20.9 mm against 21 mm),
      the only rows the geometry decides that keep it off by question
      71's rule. **Open — Recommended:** as question 70 for the turned
      flat: the plate's outline round each holding bolt with the larger
      of the plate's and the member's edge and end distances in every
      direction (the weakest steel at the joint), grown by 0.2 mm against
      rounding; on by default if no whole joint is lost and within the
      speed rule; then question 69's form measured again and turned on by
      question 71's rule if met. Expected: the 275 rows within 6 % no
      longer short, a few joints may lose a plate that no longer fits;
      40 joints whole more with question 69's form; time: a part.
      > **Decision (2026-12-10):** *"Unless it's very critical go ahead
      > with recommendations"* — as recommended, first: the plate's outline
      > round each holding bolt with the checks' own distances plus
      > 0.2 mm, on by default if no whole joint is lost and within the
      > speed rule; then question 69's form measured again, on the new
      > defaults, by question 71's rule.

      **Built 2026-12-10, off by default** (`LayoutSettings::hold_plate_distances`,
      `ohl-structure-layout run --hold-plate-distances`): the run writes
      the outline of a plate whose drawn outline comes nearer a holding
      bolt than the larger of the member's and the plate's edge and end
      distances (at the holding bolts' diameter), round a circle of that
      radius plus 0.2 mm at each, grown by 0.2 mm; a plate another plate
      is welded or bent onto keeps its outline; the plan places the bolts
      as before. Measured (one sitting, against the defaults): a plan
      keeping the bolts that far in lost 22 whole joints on one tower
      (plates held by nothing), dropped; the written outline at the
      member's bolt diameter 4 188 → 4 192 whole (13 gained, 9 lost at
      bent plates' flats by their buckling row), 0.4 % less processor
      time, rows 277 → 275 (the rule took the host's bolt diameter);
      with question 69's form on 4 232 whole, 5.4 % more time, 283 rows.
      Both causes fixed in the program as built, not measured yet:
      open question 78.
  74. **The joints with nothing for the layout** (asked 2026-12-10). Of
      the joints not whole with the defaults, 228 have no cause but that
      nothing there is for the layout (no end it may lay out, nothing
      left by it; none written) — the largest class whose only cause it
      is. Traced on the eight private towers: **85 crossings** — two
      members' runs (74) or three (11) crossing, each one part through
      the joint, nothing bolted there in the file; 74 of them two single
      angles of one section crossing at 45° or more with rolls that turn
      their legs towards each other. The analysis joins them at the node,
      but no bolt there is drawn, counted or checked. **119 joints** where
      only the pieces of one part run on into each other (55 with no
      member to host anything, 48 on a chord of an arm or the top, 16 on
      a built-up member): a node of the model inside one part, nothing to
      join. **24 ends** that end there bolting onto nothing (16 on a
      chord, 8 a leg's end). **Open — Recommended:** (a) a crossing bolt —
      one bolt of the members' design data through the two legs that
      face each other, a packing where they do not touch, within each
      flange's distances and clear of the joint's parts — built off by
      default and measured, on by question 63's rule; expected: up to 74
      joints whole (85 with three runs), little time (one bolt a joint);
      (b) the 119 joints within one part counted as nothing to lay out
      (said so, not "not whole"), a count only, nothing written —
      expected 119 fewer joints not whole, no time; (c) the 24 ends
      onto nothing stay for a hand detail, said as now (the model's
      question).
      > **Decision (2026-12-10):** *"Unless it's very critical go ahead
      > with recommendations"* — as recommended: (a) a crossing bolt, off by
      > default, measured; (b) the nodes inside one part counted apart,
      > not as "not whole" (said in the theory and the user guide); (c)
      > the ends onto nothing stay for a hand detail.

      **(b) Built 2026-12-10**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-share-of-joints-whole-decision-28);
      `left_reasons::NothingKinds`; a count only, nothing written). The
      share of joints whole already counted these joints apart (decision
      28) — the traces counted every joint not whole, these among them. A
      run now says what is at the joints it counts apart: on the eight
      private towers with the defaults, 338 — 119 nodes inside one part,
      85 crossings with no bolt in the file, 24 with an end onto nothing,
      110 with only members the layout does not lay out; 4 188 whole of
      the 6 514 joints the layout can lay out (64.3 %). (c) as before.
      **(a) not built in this part**: the crossing bolt needs a place in
      the structure file (no field holds a bolt between two members that
      both run on through a joint) — open question 77.
  77. **Where the crossing bolt lives in the file** (asked 2026-12-10).
      Question 74 (a)'s crossing bolt joins two members' runs that each
      run on through the joint as one part (`kind = "continuous"` on both
      pieces); no field of the file holds a bolt between them, so the
      bolt needs a format change (a new structure file version), read by
      the core, drawn by the joint details, tested by the clash check,
      checked (bolt shear and bearing on both legs under the force the
      analysis passes between the runs at the node, the packing's
      thickness in its grip) and counted. **Open — Recommended:** a new
      table `[[crossing]]` (`joint`, `members` = the two runs' pieces on
      one side, `bolts` = one bolt of the members' design data, `packing`
      thickness where the legs do not touch, the legs bolted by their
      faces facing each other), version 37; older programs refuse the
      file as for every new table; then the layout's crossing bolt built
      off by default and measured (up to 74 joints whole, 85 with three
      runs). Expected: two parts (format, drawing and checks; the layout
      and its measurement).
      > **Decision (2026-12-10):** *"Unless it's very critical go ahead
      > with recommendations"* — as recommended.

      **Built 2026-12-10, off by default**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-crossing-bolt-where-two-runs-cross-question-77)):
      `[[crossing]]` at structure file **version 39** (37 and 38 had been
      taken meanwhile; `ohl_structures::connections::TypeCrossing`,
      `CROSSING_VERSION`; every file of before reads and writes as before,
      tested), `connection_edits::set_crossing`; the layout's
      `LayoutSettings::crossing_bolt` (`--crossing-bolt`, a packing at
      most 16 mm, `--crossing-packing-max`), after the run at the joints
      where two runs cross; such a joint counted apart, not whole (not
      drawn, clash-tested or checked yet; the analysis joins the runs as
      before). Measured in one sitting on eight private towers: the 74
      crossings of two runs asked, **none bolted** — every one "no legs
      facing each other" (no two legs with their faces' normals within 5°
      of opposite); all else byte for byte as with it off, the same time.
      Open question 80.
  80. **How the towers' crossings lie** (asked 2026-12-10). The crossing
      bolt as built takes two legs back to back (their outer faces facing
      each other); on the eight private towers none of the 74 crossings of
      two runs has such legs. **Open — Recommended:** trace a few
      crossings (each leg's face and normal at the node, which legs lie on
      which), then let the rule take the way they lie — likely one leg's
      back on the other's inner face, the outstanding legs clear — still
      off by default and measured; the drawing, clash test and checks of
      the bolt after that, before any joint is counted whole by it.
      Expected: half a part for the trace and the rule.
  78. **Question 73's fixed form measured** (asked 2026-12-10). The
      setting as built (holding bolts' own diameter; plates with a plate
      welded or bent onto them left as drawn) was not measured in part
      43. **Open — Recommended:** measure it against the defaults in one
      sitting with the structure checks on the written files: on by
      default if no whole joint is lost, within the speed rule and the
      holding-bolt rows no longer short; then question 69's form again on
      the new defaults by question 71's rule. Expected: half a part.
      > **Decision (2026-12-10):** *"Unless it's very critical go ahead
      > with recommendations"* — as recommended.

      **Measured 2026-12-10**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plate-keeps-the-checks-end-distance-round-its-holding-bolts-question-73)),
      one sitting, eight private towers, the checks on the written files:
      the defaults as before byte for byte (4 188 whole, 2 913 s, 277
      holding-bolt rows); `hold_plate_distances` on 4 180 whole (8 lost
      by their plate buckling row, 39 joints worse), 2 929 s (+0.6 %), 275
      rows, 10 rows the geometry decides failing anew; with question 69's
      form on too 4 220 whole (+40, none lost against the row before),
      +6.0 % time, the same 8 geometry rows as before. No condition met:
      **both stay off.** Every one of the 277 rows is on a plate whose
      outline the run writes already; the setting grows those outlines by
      the rounding only (it reads the holding bolts far enough inside),
      while the checks read 20–20.5 mm along the force against 21 mm —
      open question 79.
  79. **Question 73's plates read two ways** (asked 2026-12-10). The
      setting reads each failing plate's holding bolts as far enough
      inside its outline; the checks read 20–20.5 mm along the bolt's
      force against 21 mm on the same written plate. Either the two
      place the holding bolt differently, or the outline is cut after it
      is grown (the cut at the flange's heel, a reach, a cut short), or
      the distance asked differs. **Open — Recommended:** trace one such
      plate both ways (the bolt's place, the distance asked, each edge of
      the outline as written) and fix what differs, then measure again by
      question 78's conditions; until then the setting stays off and the
      rows stay reported. Expected: half a part; the 8 joints lost by
      their plate buckling row looked at in the same trace.
  75. **Ends off the flange with the outstanding leg towards it**
      (asked 2026-12-10). 214 joints have no other cause:
      by the largest angle off among their ends left 61 within 5°, 43
      within 10°, 110 more. Within 10° (104): 39 refused only because
      their line would be pulled into the face by more than the 2° of
      decision 46, 20 because another end bolts onto them, **45 with no
      form's words** (no bent plate or turned flat said tried — as the
      50 ends of question 69 were). Beyond 10° (110) the turned flat's
      bound (10°) and the practice's no welds leave them. **Open —
      Recommended:** trace the 45 first (which forms each is tried with,
      why each is refused), as question 69 did, and build what the trace
      points to off by default, measured; expected: some tens of joints
      (question 69's trace gave 40 of 45); the 39 stay with decision 46;
      beyond 10° nothing now.
      > **Decision (2026-12-10):** *"Unless it's very critical go ahead
      > with recommendations"* — as recommended: the 45 ends traced as question
      > 69's were; what the trace points to built off by default,
      > measured.

      *Not started in part 43 (2026-12-10): questions 73 and 74 took the
      part; next after question 76.* A first look at the words: of the 50
      ends at the 45 joints, every one says only that a welded plate in
      its own plane does not fit (its outstanding leg towards the flange,
      it would stand on the plate); of the 125 ends left at the 104
      joints within 10°, 122 lie on a flange's outer face, none on a
      built-up member.

      **Traced 2026-12-10** (the run's words, the defaults against question
      69's form on). Of the 104 joints within 10°: the 45 with no form's
      words — 18 whole with question 69's form, which is what the trace
      points to (built, off: question 79 gates it); of the other 27, 22
      still name only the welded plate refused (no other form's words),
      10 a bent plate whose flat runs into a part or onto a plate. The 39
      refused by decision 46's 2°: 15 whole with question 69's form. The
      20 another end bolts onto: none. Nothing new built. Open question 82.
  82. **The rest of question 75's 45 joints** (asked 2026-12-10). **Open
      — Recommended:** after question 79 (which may turn question 69's
      form on: 33 of these joints), the same words as question 81 (every
      form's refusal said) for the 22, then decide; nothing before.
      Expected: counted with question 81's words.
  76. **Ends off the flange that a plate in their own plane would need
      welded** (asked 2026-12-10). 204 joints have no other cause: 76
      within 5°, 32 within 10°, 96 more. Within 10° (108): 67 refused
      because their line would be pulled into the face beyond decision
      46's 2°, 18 because the bent plate would run up onto another part,
      13 out of the bent plate's reach, 10 on a built-up member.
      **Open — Recommended:** trace the 67 against the turned flat (which
      takes an end a few degrees off without pulling its line in, but is
      tried now only for an end on a flange's inner face running towards
      the angle's other leg — or, with question 69's form, its back away
      over the heel — at most 10° off, its leg holding the direction of
      the member it bolts onto within 1°): if the flat fits them, let it
      be tried for them too, off by default, measured; expected: up to 67
      joints whole;
      the 18 and 13 after it; beyond 10° nothing now (no welds in the
      practice).
      > **Decision (2026-12-10):** *"Unless it's very critical go ahead
      > with recommendations"* — as recommended: the turned flat tried for the
      > 67 ends, off by default, measured.

      **Traced 2026-12-10** (the run's words, the defaults against question
      69's form on): the 67 ends lie on a flange's **outer** face, 2–10°
      off; the turned flat as built is a form for ends on the inner face
      leaving over the heel (or, with question 69's form, the back away
      over the heel), so it does not reach them — with question 69's form
      on, 2 of the 67 joints are whole. Each end's words name only the
      first form refused ("a welded plate in its own plane does not fit:
      no plate welded"); why the plate bent by the end's few degrees is
      not taken is not said. Nothing built. Open question 81.
  81. **The 67 ends off an outer face** (asked 2026-12-10). **Open —
      Recommended:** say every form's refusal for such an end (a trace
      in the run's words, nothing else changed), then decide between a
      turned flat on the outer face (the plate's far part turned about a
      line along the flange's toe) and the plate bent by the end's few
      degrees, whichever the refusals point to; off by default and
      measured. Expected: a part for the words and the trace, another
      for the form.

      *Not started in part 43 (2026-12-10): questions 73 and 74 took the
      part; next.*
  60. **A plate bent by an end's few degrees on a built-up member's
      angle.** 186 ends, the only cause at 59 joints: the plate bent by
      as much as the end lies off would lie on a built-up member, and a
      plate there is drawn through the work point, not on one of its
      angles. Question 50 (a) gave the plate bent round a built-up
      member's angle its bolts through that angle (`[plate.leg_bolts]`
      `angle`, structure file version 36). **Open — Recommended:** the
      plate bent by the end's few degrees laid on the angle of the
      built-up member facing the end, held by its own bolts through that
      angle as decision 31's plate (with the same NOT ON THE SAFE SIDE
      note on the stitch bolts), no new file field; behind its own
      setting, measured. Expected: at most 59 joints whole (151 of the
      ends at most 5° off, mostly one-bolt redundants on a bracing);
      time: none measurable, as for question 50 (a).
      > **Decision (2026-12-05):** *"Ok with recommendations, speed part after part 30"* — as recommended: built behind
      > its own setting, off by default, and measured; turned on only
      > with no whole joint lost and within the speed rule. For the part
      > after the speed part (L35).

      **Built 2026-12-07, on by default after the measurement**
      (`LayoutSettings::tilted_built_up_holds`; `ohl-structure-layout run
      --no-tilted-built-up-holds` gives the run before;
      [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#a-plate-bent-by-an-ends-few-degrees-on-a-built-up-members-angle-question-60)).
      Counted first: every one of the 186 ends' members is a built-up
      member of angles the joint details know; the words come from plans
      made without the plates on such an angle (J6's comparison, the
      run's guard), and with them the ends were left because the plate's
      flat, carrying only the bent plate, got no bolts of its own. Now such
      a flat is held by bolts through the angle its first end faces, named
      in the file (version 36's `angle`), with decision 31's NOT ON THE
      SAFE SIDE note on the stitch bolts. Measured on the eight private
      towers against the defaults in one sitting: joints whole 4 093 →
      4 122 (**29 gained, none lost**), 134 joints better and 8 worse, ends
      laid out 14 361 → 14 524, the ends left with those words 186 → 71,
      processor time 2.6 % more — on by default. No check, core, interface
      or plugin rule and no file format changed.
  61. **A built-up end straddling the flange itself** (asked
      2026-12-05): instead of a gusset on the flange's face, the flange
      of what the end bolts onto lies in the gap between the end's two
      angles, one angle on each face, its bolts through angle, flange
      and angle (two shear planes, no plate). **Counted 2026-12-05** with
      a diagnostic run over the 206 ends planned astride a plate on a
      flange's face and the 311 left because the angle the plan reads
      lies on the inner face: the angle on the flange's inner face and
      its outstanding leg clear of the root (radius and half the gap)
      and of the other leg, every bolt of the end within the flange's
      band (clear of the root by the nut, its edge distance from the
      toe) at one place along the end, room for the nut beside the
      outstanding leg — fits at 60 of the 206 and 111 of the 311 (the
      bolts never in the band at 65 and 109, the angle never clear of
      the root at 0 and 40, not both at one place at 81 and 51); room
      for the nut at every one that fits. **The gap:** at none of them
      is the end's gap the flange's thickness, and none would take a
      pack: every gap (0 to 6 mm, mostly 2 to 4) is thinner than the
      flange — of the 111, by 6 to 10 mm at 16 and by more than 10 mm at
      95 —, so the angles would have to be drawn farther apart than
      their section gives (a change of the section, not a pack).
      **Joints that would become whole: none** (of the 311, at only 2
      joints is such an end the only one left, question 57). **Open —
      Recommended:** not built; the gusset on the flange's face
      (question 44's second form) stays the form for these ends.
      > **Decision (2026-12-05):** *"Ok with recommendations, speed part after part 30"* — as recommended: not built
      > (no joint counted that it would make whole); the gusset on the
      > flange's face stays the form for these ends.
  62. **The parts' last round: only the parts a turn changes planned
      again?** (asked 2026-12-05.) The last round of question 56 loses
      no whole joint (21 gained) but adds half the run's time (3 336 →
      4 988 s on the eight private towers, 29 % to 80 % by tower). Most
      of it is the first round: it plans again the joints of every
      candidate part (a piece lying off and not turned alone, or left
      where half a turn may clear it), though it turns only 8 to 15
      parts per tower; a round on the turned parts' joints only took 5
      to 6 s (read with a diagnostic run of the first form). **Open — Recommended:** work out each
      candidate part's turn first from its pieces' ends, as the run's
      own turn does but without planning, and plan again only the
      joints of the parts it would turn; measured in one sitting as
      before, and turned on only if it then loses no whole joint and
      adds less than a tenth. If the turn cannot be found without the
      plans (the run weighs it over its rounds), the rule stays off as
      a setting for a last look at a tower.
      > **Decision (2026-12-06):** *"go ahead"* — as recommended: each candidate
      > part's turn worked out first without planning, only the joints
      > of the parts it would turn planned again; measured; turned on
      > only with no whole joint lost and under about a tenth more time,
      > else kept off as a setting. For the part after the speed part
      > (L35).

      **Built 2026-12-06** (`LayoutSettings::parts_turn_first`, **off by
      default**; `ohl-structure-layout run --one-part-together
      --parts-turn-first`;
      [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-parts-turns-found-first-question-62)):
      before the last round, the run's own turn choice is made with the
      parts' turns on at the candidate parts' joints, as far as the half
      and quarter turns, nothing written; the round lays out again only
      the joints of the parts so found. A part's one roll is found
      without a plan; its refusal (a joint planned with fewer ends) and
      its half turn cannot be found without plans and are weighed on the
      candidates' plans once. Measured on the eight private towers with
      `one_part_together`, against the defaults in one sitting: joints
      whole 4 093 → 4 114 (21 gained, none lost — the same joints as the
      round over every candidate part); 236 of 1 003 candidate parts
      found, 78 turned; the run's processor time 2 517 → 3 022 s (**20 %
      more**, 50 % before). With the setting off the files are the same
      byte for byte (the defaults and `one_part_together` alone). Above
      the tenth: **off**, kept as a setting for a last look at a tower;
      `one_part_together` stays off.
  63. **The test that keeps a turn only where it helps, without the
      growth?** (asked 2026-12-06.) With the turns weighed on plans
      without the growth of question 41 (b)'s two rules (its second
      step), the two rules make 29 joints whole and lose 2 at 7.5 % more
      processor time. At the 2 (one joint of an arm and its mirror image)
      a member no one roll lays flat at both ends is turned to lie flat at
      its other end (decision 20); without the rules both its ends are
      then laid out and the turn is kept, with them the plans with the
      grown plates lay out neither end, the turn is taken back, and the
      member lies 25° off its flange at the joint. **Open — Recommended:**
      that test (a turn kept only where an end of it is laid out) read on
      plans without the growth too, as the weighing now is; measured, and
      the two rules turned on with `turns_without_growth` only if then no
      whole joint is lost and the time stays within a tenth; `grown_clear`
      stays off.
      > **Decision (2026-12-06):** *"Unless it's very critical go ahead
      > with recommendations"* — as recommended: the test reads the plans
      > without the growth too; measured; the two rules on by default with
      > `turns_without_growth` only if no whole joint is lost against the
      > defaults and the time stays within a tenth; `grown_clear` stays
      > off.

      **Built and measured 2026-12-07, not kept**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-test-that-keeps-a-turn-read-without-the-growth-question-63)):
      where the plans with the growth lay out no end of a turned member,
      its joints planned once more without the growth and the turn kept
      where those plans lay out an end of it. With the two rules, against
      the defaults in one sitting: joints whole 4 093 → 4 083 (29 gained,
      **39 lost**), processor time 5.1 % more; against the test as before
      37 whole joints lost, none gained (78 turns more kept, written with
      the growth all the same, so nothing laid out at their joints). The
      code is as before; the two rules stay off by default.
  64. **The joints of a turn chosen without the growth planned without
      it?** (asked 2026-12-07.) Question 63 showed that keeping a turn
      because the plans without the growth lay out an end of it loses
      whole joints when its joints are still planned with the growth. The
      run's guards (L15, L20, the lap, decision 31) plan a joint again
      without a rule where it lays out fewer ends with the rule than
      without; the growth of question 41 (b)'s two rules has no such
      guard. **Open — Recommended:** a guard for the growth as for the
      others — a joint the two rules change that lays out fewer ends after
      writing than its plan without them (or as many on more plates)
      planned again without them — behind its own setting, off by
      default, measured with the two rules; the two rules turned on only
      if then no whole joint is lost against the defaults and the time
      stays within a tenth.
      > **Decision (2026-12-07):** *"go ahead with recommendations"* — as
      > recommended: a guard for the growth of question 41 (b)'s two rules
      > as the run's guards for L15, L20, the lap and decision 31 are
      > built (its own sets in the guard, the joint planned without the
      > growth told by what the run tells its plan); the two rules
      > measured again with it and turned on by default only if then no
      > whole joint is lost against the defaults and the time stays within
      > a tenth (the rule of question 63).

      **Built and measured 2026-12-08**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-guard-for-the-growth-question-64);
      `LayoutSettings::grown_weighed`, on; it acts only with the two
      rules; `--grown-unweighed` weighs the growth in the plan only):
      the guard's own sets, `PlanCtx::no_grown` (the plan with both rules
      off), the last of the run's guards in a pass. Measured on the eight
      private towers with the two rules, against the defaults (4 122
      whole) in one sitting: without the guard 4 149 (29 gained, 2 lost),
      9.0 % more processor time; with it 4 149 (29 gained, **2 lost**),
      19.6 % more — 19 joints better and 2 worse than without it, none
      whole more; with question 63's reading as well 4 112 (29 gained, 39
      lost). The two joints lost (one joint of an arm and its mirror
      image) lose a member's turn of decision 20 before any guard weighs
      them. A whole joint is still lost and the time is above a tenth:
      the two rules stay off; question 63's reading is not kept.
  65. **A run guard for question 58's seat on the inner face?**
      (asked 2026-12-08.) With `back_to_inner_face` 12 whole joints are
      lost (one joint, its mirror images and the same joint on two more
      towers): an end the defaults lay out on a bent plate is seated on
      the inner face and then left, though the plan compares itself with
      the plan without the seat; the run's guards (L15, L20, the lap,
      decision 31, question 64) plan a joint again after writing where it
      lays out fewer ends than without their rule, the seat has none.
      **Open — Recommended:** a guard for the seat as for question 64's
      growth (its own sets, `PlanCtx` told to plan without the seat, the
      flags 7 → 8), measured; the setting turned on only if then no whole
      joint is lost and the time stays within a tenth. Expected: the 12
      joints back (13 gained), time a few per cent at most (only joints
      with a seated end planned again).
      > **Decision (2026-12-08):** *"go ahead with recommendations"* — as
      > recommended: first traced whether the plan already leaves the end
      > or only the written joint; then a run guard for the seat as
      > question 64's (its own sets in the guard, the joint planned
      > without the seat told by what the run tells its plan, the guard's
      > flags 7 → 8); the seat measured again with it and turned on by
      > default only if then no whole joint is lost against the defaults
      > and the time stays within a tenth (the rule of question 63).

      **Built and measured 2026-12-08**
      ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/joint-layout.md#the-seat-on-the-inner-face-traced-and-its-guard-question-65);
      `LayoutSettings::back_in_weighed`, on; `--back-in-unweighed` weighs
      the seat in the plan only). **Traced:** the plan already left the
      end, not only the written joint. Question 58's comparison within
      the plan chose the plan without the seat, but two steps after it
      planned the joint again with the seat on — L20 item 2's comparison
      (the plates in their members' own planes farther out), taking that
      plan on a tie, and the faces forced onto a plate — and so brought
      the seat back; the end then went onto no plate. These steps now
      plan without the seat wherever the plan without was kept. **The
      guard:** a joint written with a seated end laying out fewer ends
      after the checks after writing than its plan without the seat, or
      as many on more plates, planned again without it, and with it again
      where that lays out less (`PlanCtx::no_back_in`, the guard's flags
      7 → 8, the last of the run's guards in a pass). Measured on the
      eight private towers against the defaults (4 122 whole) in one
      sitting: with the fix and without the guard 4 135 (13 gained, none
      lost), 2.0 % less processor time; with the guard 4 135 (13 gained,
      **none lost**), 53 joints better and 6 worse (4 better than
      without it), 0.7 % less processor time; 99 ends seated at 79
      joints. No whole joint lost and within the tenth:
      `back_to_inner_face` **on by default**.
- [x] L35. **The run made faster** (asked 2026-11-28: *"find ways to
  make it better and mostly faster as it takes a long time to run on the
  private examples"*). **Built 2026-11-28, in active development, not
  approved yet; speed only, every result the same.** A run lays the tower
  out 5 to 9 times (the turns weighed) and planned most joints again with
  exactly what it planned them with before; on a tower laid out before,
  three quarters of the time went into taking the old layout out of the
  file plate by plate. Now: a plan made of exactly the same is given again
  within a run, the plans of a pass and the joints in detail are worked out
  side by side on the machine's cores (`ohl-structure-layout run --threads`),
  the old layout is taken out in one pass
  ([what was measured](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#automatic-joint-layout-the-runs-repeated-work-kept-several-cores-the-old-layout-taken-out-in-one-pass-2026-11-28)).
  The written files of the eight private towers, as imported and laid out
  before, are the same byte for byte. Measured on them: a tower as imported
  about 2 times faster by the clock (3.5 to 5.5 minutes → 1.5 to 3), a tower
  laid out before run again 5 to 7 times faster (20 to 43 minutes → 4 to 8).
  > **Open questions** (the recommendation after the arrow): 1. The run
  > uses every core of the machine by default (the window too) → keep; a
  > setting in the window only if wanted. 2. Next for speed: the joints in
  > detail kept up to date instead of made from the file's text after every
  > round (a larger change in how the run holds the tower: about a third of
  > what is left) → after L34 (the layout made physically sound), measured
  > again then. 3. The weighing lays the whole tower out for every candidate
  > set of turns; laying out only the joints a turn can reach would need
  > proof that the others cannot change → not now.
  > **Decision (2026-12-05):** *"Ok with recommendations, speed part after part 30"* — a speed part right after L34's
  > thirtieth part: the run profiled first; the joints in detail kept in
  > memory between rounds (question 2); only the joints a turn can reach
  > planned again, with the proof that the others cannot change (question
  > 3); every written file the same byte for byte, no coarser result and
  > no planner input left out of the kept plans' key (the decision of
  > 2026-12-04: speed never by coarser results). The same words decide
  > L34's questions 58 to 61 and the next step of 41 (b) (see there).

  **Profiled 2026-12-06** ([where the time goes](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#automatic-joint-layout-where-the-runs-time-goes-and-the-joints-in-detail-kept-o44-l35-2026-12-06)):
  the main thread works about three quarters of the run's time, the other
  threads only while it waits — hence about 1.5 times the speed with four
  threads. On a large tower the turns weighed take 28 % of the work (the
  tower laid out again), the rounds of writing 28 % (all on the main
  thread), the joints in detail 39 % (29 % side by side) and the plans
  24 % (18 % side by side).
  The joints in detail kept in memory between rounds (question 2) were
  built and measured: no gain, not kept.
  **Decision (2026-12-06):** "Ok with recommendations" — on the three
  questions the profile left:
  1. The joints in detail kept between rounds gave no gain and are not
     kept; a later attempt counts its hits and misses first.
  2. The core looks a member's connection up by an index instead of going
     through every connection (`StructureType::connection`,
     `continuous_with`): speed only, the same results, with a test
     comparing the index with the scan. **Built 2026-12-06** (in active
     development, not approved yet;
     [measured](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#automatic-joint-layout-the-connection-index-and-the-layouts-and-plans-worked-side-by-side-o44-l35-2026-12-06)):
     `StructureType::connection_index`, the connection notes and the
     joints in detail read through it; every written file the same; the
     run's processor time 10.5 % less, its clock time 8.6 % less.
  3. Next for the clock time, in order: the L28 layout without the
     far-out plates worked beside the first layout; then the guard's
     plans and the clash rounds' replans worked side by side — each with
     every written file the same byte for byte. The first **built
     2026-12-06** (`memo::beside`): every written file the same, clock
     time 12.9 % less, processor time 2.5 % more (the second layout no
     longer finds the first one's kept plans).
     The second **built 2026-12-06** (`guard_asks`, `memo::warm_each`):
     every written file the same.

  **Measured 2026-12-06**, steps 2–4 together against the run before
  them, paired tower by tower in one sitting (the eight private towers,
  default settings, `--threads 4`, two runs at a time; every written file
  the same byte for byte, the structure checks the same):

  | Tower (joints) | Processor s, before | after | Clock s, before | after |
  |---|---:|---:|---:|---:|
  | A (213) | 27 | 29 | 18 | 15 |
  | B (1 006) | 335 | 301 | 238 | 169 |
  | C (970) | 351 | 319 | 249 | 184 |
  | D (922) | 418 | 380 | 299 | 232 |
  | E (1 058) | 450 | 414 | 323 | 218 |
  | F (899) | 393 | 358 | 276 | 208 |
  | G (884) | 347 | 324 | 249 | 191 |
  | H (900) | 394 | 359 | 278 | 215 |
  | All | 2 714 | 2 484 (−8.5 %) | 1 931 | 1 431 (−25.9 %) |

  Each step: the connection index −10.5 % processor, −8.6 % clock; the
  second layout beside the first +2.5 % processor, −12.9 % clock; the
  guard's and clash rounds' plans side by side about +2 % processor, −5 %
  clock.

  **The FE model's connections read by an index.** The profile also
  showed the FE model (`ohl-structures-fe`), built for the joints in
  detail, going through its members and joints for every connection it
  reads (`member_ends::read_connections`).
  **Decision (2026-12-06):** "Ok with recommendations" — a core change,
  speed only: the connections' members, joints, plates and splices looked
  up by an index instead, the same results, with a test comparing the
  index with going through the lists; measured on the eight towers.
  **Built 2026-12-07** (in active development, not approved yet;
  [measured](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#the-fe-models-connections-read-by-an-index-2026-12-07)):
  an index of the model's members and joints and the file's plates and
  splices by their names, each answer the first in the lists' order; a
  test reads 400 generated structures and the bundled examples both ways
  and compares the whole models. Every written file the same byte for
  byte, the structure checks the same; the run's processor time 1.6 %
  less (2 627 → 2 585 s), its clock time the same.
- Not built yet, J6's rest: built-up members arriving (as the end, not
  what it bolts onto), holding bolts onto a built-up member's angle (a
  plate on its outer face).
- [ ] L4. **A joint's detail copied to the other towers of the line**
  (laid out or done by hand) onto their matching joints, not only within
  one tower.
- Not scheduled yet: J7a's follow-up — the bracing's bolts used as some
  of the splice's bolts, for the bracing ends a confirmed splice's nuts
  block (1 242 on the real towers).

Later: the bolts chosen by the code plugins and the layout run again with
them.

### O45. Joint eccentricities and member shifts set automatically
From an investigation of 2026-11-19 (asked: "investigate a bit more how
to automatically set the joints eccentricities and member shifts").
**Decided 2026-11-19; A1–A3 built 2026-11-19, in active development, not
approved yet (step 4 of the [order](#next-in-order-decided-2026-11-19);
[theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/estimated-eccentricities.md)).**
Three offsets meet at a tower
joint: an angle bolted by one leg sits out of the plane (the codes'
rules for such angles cover it; it is not in the FE model); the sideways
shift (a rigid end offset in the analysis, read only at level 4 with the
joint details on — about three quarters of the real towers' joints have
no shift data); the welded plate's extra offset (not analysed).
- [x] A1 (M): the layout's planner run relaxed — the planned shift kept
  even where the joint is not written; where no plan exists, an upper
  bound; kept as an analysis value apart from the fabrication record,
  never shown as a laid-out joint; deterministic, followed after edits.
  Built 2026-11-19, in active development, not approved yet
  (`layout_run::plan_relaxed`, `eccentricities::estimate`): laid out /
  given / estimated / upper bound per end; the upper bound the shift limit
  and, where a plate in the member's own plane would be needed, that
  plate's offset at step 4's limit; a planned welded plate's offset too;
  made again from the file at every run (nothing written).
- [x] A2 (S): the analysis reads the estimates when the option is on;
  results say "estimated" and "upper bound at N ends"; theory and
  safe-side pages. Built 2026-11-19, in active development, not approved
  yet: OHL-Structure's Results › *Estimated eccentricities*
  (`estimated_eccentricities = true` in the layout's record); without,
  with, and with the unknown signs the other way — each member and plate
  its largest usage; NOT ON THE SAFE SIDE said for two or more ends of
  unknown sign at one frame joint and for an end left out.
- [x] A3 (S): measured on the 78 real towers (ends estimated against
  upper bounds, the usage change, the largest moments; against the real
  shifts of level-4 towers). Measured 2026-11-19 (kept privately): the
  planned shifts almost all 0, the upper bounds about a quarter of the
  ends and the whole effect; usages rise a great deal; on some towers the
  solve with the upper bounds does not settle (the case fails, said); the
  level 4 offsets of laid-out joints equal the estimates' for them.
  **Proposed: stays off by default** until the questions below.
  **Decision (2026-11-19):** "Okay go with recommendations" ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-19-decided-22-recommendations-approved)):
  (1) **an offset of unknown sign taken only in its member's own check**
  — built the same day, in active development, not approved yet: the core's
  `Member::free_offsets`, never in the solve, the moment N·e whole and
  sign-free at frame joints too (on the safe side for the member,
  statically admissible for the others); two solves instead of three; the
  mixed-sign note gone. On the 78 real towers (kept privately), one
  vertical case: towers solving with the option 64 → 72 of 73 (the one
  left fails without it too), the members whose usage rises 86 % → 27 %,
  the towers' largest usage with it median 0.84 → 0.58; (2) the upper
  bound stays the 30 mm shift limit plus the plate's offset, until J5;
  (3) towers that failed to solve were accepted until (1) — reported as
  failed (none left but one that fails without the option); (4) the
  estimates stay in OHL-Structure only, the core's line calculation does
  not read them; (5) on by default only after (1), J3 and the bent plate
  (all three built now), measured again with wind cases — **to do**: that
  measure (the comparison set has one vertical case).
- [ ] A5: measured again with wind cases, then on by default (the
  decision of 2026-11-19).
- [ ] B (M): the bolts worked out from the forces through the code
  plugins, iterated (two or three rounds), if the presets prove too rough.
- [ ] D (M): the out-of-plane seat offsets as rigid end offsets in the FE
  model, measured once as an option (needed for the welded plate's
  offset, O44).
Decided 2026-11-19: "estimated eccentricities" an option at level 3, off
until measured on the 78 towers, then on by default; where no layout
fits, an upper bound — the 30 mm shift limit, or the plate case's offset
where a plate would be needed — said "upper bound"; the bolts from the
class presets first, from the forces (B) next if too rough; the seat
offsets measured once as an option (D).

### O49. The member sizer: level 3 members chosen automatically
Asked 2026-11-26: *"Would it maybe help the joints to also automate
the level 3? (choice of members) where there would be a basic choice and
then plugins can adapt the values based on norms"*, then, on the plan
(the core's basic choice, the plugins' values, proposals only, never
silent): *"Okay go ahead with the builder"* — paused that day until the
joint layout's L28–L31 were merged, resumed 2026-11-27. **Stage 1 built
2026-11-27, in active development, not approved yet**
([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/member-sizing.md),
[user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/member-sizing.md)).
- [x] Stage 1 (L): **the core's basic choice** — per member group (one
  `group` with one section; members without a group with their mirror
  images; split or kept by the designer) the lightest section of the
  project's library in its family (shape and steel) passing the code's
  check at the target (100 % at most), the code's limits and the
  joint-fit limits; the forces solved again until the choice settles (a
  cycle or no settling: the heavier, said; a choice the structure does
  not solve with taken back, never lighter again, said); the proposal a
  full run with the chosen sections. **The plugins' values**: the code's
  check through the loaded plugin (the core's simple check NOT ON THE
  SAFE SIDE, said), the code's limits through a new optional export
  `member-limits` (interface 0.3, additive; asce10: 3.3, 3.4, 3.7.1;
  sia263: 4.5.1.7), the bolt distances and default bolts as before.
  **The joint-fit limits** with the rules Lay out joints uses (the code's
  distances by the layout's own function, the detailing practice in
  force by one function both now take; the leg takes its bolt at
  mid-leg, the member holds its bolts, a listed plate takes its leg;
  pieces in line of one group one part). Proposals only: Design ›
  Choose the members… (each group's change with its mass, usage,
  governing case and joint-fit problems before and after; Apply one undo
  step), `ohl-structure-size` on the command line. No file format change.
  Validation `structsize-001` (brute force over 216 combinations).
  Measured on eight private towers (kept privately).
- [x] Stage 1b (M), asked 2026-11-27: *"Are the bolt capacities checked too? And if it's a one sided bolt or 2 (if you have two plates, one on each side it's to sided and if only one it's just one. This changes capacity in most codes"*, then, on the
  plan: *"Yes please. Also make sure the joint layout can have 2 plates if
  needed and shows them properly"* (the two plates: O44 L33). **Built
  2026-11-27, in active development, not approved yet.** **Shear planes
  from the geometry**: an end between two plates (the second held by bolts
  of its own) and a built-up member's two angles on both faces of a plate
  filling their gap count two planes, one function in the core
  (`member_ends::worked_planes`, `planes_between_angles` shared with the
  joints' L15 plate between angles), the plugins' end bolts taking the
  same rule (`proved_planes`): planes the plies prove count over the
  member's design data, a difference said; never more planes than the
  plies prove. **One-sided rules read in the standards** (theory pages):
  ASCE 10-97 and ASCE/SEI 48-19 have none for a single lap, one bolt row or
  packings; SIA 263 gives its bolt resistances per shear plane (Table 16)
  and 6.2.4.4/6.2.4.5 (an angle by one bolt row, one bolt; already in the
  sia263 plugin), 6.2.2.5 (packings), 6.2.2.2 (long joints), 6.2.6.3
  (grip above 5 d). No interface change. **The sizer when the bolts
  govern**: a group failing only by the bolt shear its plugin names is not
  made heavier for it — more of its own bolts, else a larger bolt of the
  project's library, within the joint-fit limits; shown in Choose the
  members… (Bolts column) and `ohl-structure-size`; Apply writes them with
  the sections. Validation `structsize-002` (two planes: capacity twice,
  usage half, by hand). Measured on eight private towers (kept privately).
  **Questions** (each with a recommendation): (1) the second
  plate and its own bolts are checked for half the end's force (the share
  the bolt shear rule gives each plane), the first plate with the full force
  — *recommended: keep; a code clause for the split would replace it*;
  (2) SIA 263 6.2.2.2 (long joints, L_j > 15 d) is not in the sia263
  plugin, and the sizer's added bolts can make a joint long — *recommended:
  add it to the plugin next (the end's bolt pattern is sent)*; (3) the
  second plate's own bolts through the packing are checked by Lay out
  joints only, not in Results' joint checks (said NOT ON THE SAFE SIDE with
  the joint) — *recommended: add them to the joint checks as a bolt group of
  their own, with SIA 263 6.2.2.5's packing reduction in the sia263 plugin
  (an additive field for the packing)*; (4) (found 2026-11-27 making the
  pictures, after the clash fix below) the second plate's own bolts go
  between the end's steel and the joint, where the first plate's bolts onto
  the leg usually are: there it runs into them and is taken back (said),
  so on towers whose plates hug the joint it will rarely be kept —
  *recommended: let its own bolts be the first plate's leg bolts where
  they fall within it (one bolt group), else stop it short of them with
  its own bolts beside the end's*; (5) a group mixing bolt diameters gets
  no bolt proposal (the quarter-capacity variant on the private towers
  left 7 such groups above the target) — *recommended: a proposal per
  diameter within the group*; (6) (found in the same measurement) a group
  the bolts govern with no bolt proposal possible goes, by stage 1's "least
  usage" rule, to the lightest of equally failing sections — *recommended:
  keep its current section in that case (said)*.
  > **Decision (2026-11-27): as recommended** (*"Okay with
  > recommendations go ahead"*): (1) kept until a code clause gives a
  > split; (2)–(6) built as stage 1c (below). Then, the same day: *"for the
  > bolts please try to use the same ones for a joint. this would ease the
  > construction once outside"* — one bolt size (diameter and grade) per
  > joint wherever it can (stage 1c)
  > ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-27-decisions-o49-stage-1b-and-l33-recommendations-approved-one-bolt-size-per-joint)).
  Fixed 2026-11-27: the end's bolts through
  its second plate were counted as clashes, so Lay out joints never kept
  one; the run's note with an empty "not:" and the sketch's two-planes
  label shrinking the drawing. Pictures in the user guides.
- [x] Stage 1c (M), the decisions of 2026-11-27 to stage 1b's
  questions (above). **Built 2026-11-27, in active development, not
  approved yet** ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-27-o49-stage-1c-long-joints-packings-bolts-per-size-one-bolt-size-per-joint-the-second-plates-room)):
  (A) SIA 263 6.2.2.2 (long joints) in the sia263
  plugin from the end's bolt pattern; (B) the second plate's own bolts in
  Results' joint checks as a bolt group of their own, SIA 263 6.2.2.5's
  packing reduction in the sia263 plugin through an additive packing
  field; (C) a group the bolts govern with no bolt proposal keeps its
  current section (said); (D) bolt proposals per diameter within a group,
  one bolt size per joint wherever it can (more bolts of the joint's size;
  else the whole joint to the larger size, every bolt there changed and
  said; mixed sizes only where one size cannot fit, said with the reason);
  (E) the second plate on the first plate's leg bolts where they fall
  within it (one bolt group), else stopped short of them (O44 L33).
  As built: A — at a member's end from its bolt pattern (no pitch: Table
  17's minimum, said not checked for a wider one) and per bolt in the
  joint checks; ASCE 10-97 and ASCE/SEI 48-19 have no long-joint or
  packing rule (not found). B — the second plate's own bolts a holding
  group (half the end's force; plies the second plate, the packing, the
  first plate), the packing through the additive export
  `joint-check-groups-packing` (interface 0.3; the only core changes:
  `code.wit`, `ohl_plugins`, `ohl_member_check`), the L33 NOT ON THE SAFE
  SIDE note gone. C — `Basis::BoltsKept`, said. D — per size (diameter and
  grade); one size per joint (the old size's bolts at the joints taken
  along with the same count of the larger bolt, mixed only where it cannot
  be had, each said; the joints with one size and several counted before
  and after). E — nearer the joint, else on the leg bolts (one group,
  drawn once), else beside the end's past its toe; the packing the plate's
  outline where the leg is not; provisional bolts at the joint's size; the
  joints left mixed listed by every run. No file format change.
  Validation `structsize-003` (the second plate's own bolts, ASCE and SIA
  by hand), `structsize-004` (a long joint by hand), `structsize-005` (the
  leg bolts shared: β_p by hand). Measured on eight private towers (kept
  privately): with the quarter-capacity bolts 83 bolt proposals and no
  group left above the target (stage 1b: 7), CPU 510 s (stage 1b 698 s).
- [x] Stage 2 (M): level 3 members created from a level 2 outline (a
  first section per member from its role and length, then stage 1).
  **Built 2026-11-28, in active development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/outline-members.md),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/outline-members.md),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-28-o49-stage-2-level-3-members-created-from-a-level-2-outline)).
  **The role** of each member: its class, else the body generator's leg
  and redundant groups, else the shape (a leg within 30° of the vertical
  in line from a foot; within 5° of the horizontal a horizontal; else a
  diagonal; never a redundant from the shape — said NOT ON THE SAFE SIDE
  with its three parts). **The groups**: the file's kept; proposed for
  members with neither a group nor a section (the same role, pieces in
  line within 1° one part, mirror images about x and y one group; named
  `leg-1`, `diagonal-3`… bottom up). **The first choice**, the program's
  own starting rule (not a code's): per group the lightest section of the
  role's family (the library's equal angles by default, a family per role
  as a setting) with L_k/r at most 100 / 150 / 150 / 200 (L_k along the
  member's run between the points held in two directions) and the largest
  force — a first-order solve — at most 50 % of A·f_y and, in compression,
  of the Euler load; where the structure then does not solve, the groups
  the solver names start two sections up (said). **Then stage 1** from
  that start. Proposals only: Design › Create the members from the
  outline… (the proposal table per group with role, longest member, first
  and final choice, usage, mass, joint fit; Apply one undo step writing
  section, proposed group and class; Escape cancels) and
  `ohl-structure-size --create`. A section given by hand is kept unless
  its group is ticked; a group no section of the library passes for is
  not written — its members stay outline members, the structure level 2
  there, said. No core, interface or file format change. Validation
  `structsize-006` (the first choice by hand, the final choice by brute
  force over 216 combinations). Measured on the eight private towers
  stripped to outlines (kept privately; the table in the theory page):
  every member created and passing in both variants (the towers' groups
  kept: 2 353 groups, 197.5 t; groups proposed: 3 859 groups, 205.0 t;
  as built 259.5 t), none above the target, none left without a section;
  but 43 to 49 % heavier than stage 1 reaches from the towers' real
  sections (137.8 t) — 510 to 520 groups went back to the heavy first
  choice where the structure did not solve with a lighter one (three
  towers end heavier than as built), and every role is chosen from one
  steel by default; 978 and 1 001 s of CPU time (stage 1: 571 s). A
  passing level 3 design to start from, not yet the lightest (open
  questions 9 and 10).
- **The goal** (Decision (2026-12-06): "The idea would be to be able to
  go from level 2 to 4 automatically once we have all the load cases so
  go ahead with recommendations"): an outline (level 2) → its members
  (level 3, this sizer) → its joints laid out (level 4, O44 Lay out
  joints) and checked, without hand steps, once the load cases are
  complete. **Part A** (below, built): the finer take-back, the legs
  spliced by a longest piece, the steel per role measured. **Part B** =
  stage 3, **part C** = stage 4 and one run from level 2 to level 4.
- [x] Part A (M), the decision's questions 9, 4 and 10. **Built
  2026-12-06, in active development, not approved yet**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/member-sizing.md#the-take-back-o49-question-9),
  [outline](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/outline-members.md)).
  **The take-back** (question 9), stage 1 and stage 2 alike: a group
  whose lighter choice makes the structure not solve goes half-way back
  to the section that solved each time (a bisection on the family's
  list), and a later round may go lighter again only down to the section
  just above the one that failed (`bisection`, the default; `halving`
  and the old `whole` kept as a setting, `--take-back`); every step said;
  40 half-way tries, then 20 all the way for the groups named, then every
  group at once. Measured on the eight private towers before it replaced
  the old rule: every member passing in all 32 runs; from the real
  sections 137.8 → 128.6 t (−6.7 %, CPU +7 %); from outlines 197.5 →
  192.9 t (groups kept, −2.3 %), 205.0 → 194.9 t (groups proposed,
  −4.9 %), 215.9 → 203.5 t (roles from the shape, −5.7 %), CPU +18 to
  21 %. **The longest piece** (question 4): a setting of Create the
  members from the outline (`--create --longest-piece`, none by default:
  as before) that splices a proposed leg run at a joint from the foot up;
  at 12 m on the towers (groups proposed) 194.9 → 190.5 t (−2.3 %), 29
  more groups, the time the same. Not yet a detailing-practice value nor
  in the window (a file format change: open question 11). **The steel per
  role** (question 10): measured, nothing built — the towers use one
  steel grade for every role, so their own steel per role gives the same
  files byte for byte; the gap to stage 1 is the shapes and the thicker
  angles' separate material (open questions 11 and 12). Validation
  `structsize-007` (the take-back by hand, the lightest solving section
  by brute force) and `structsize-008` (the splice by hand). No core,
  interface or file format change.
- [x] Part A's follow-ups (S), the decision of 2026-12-09. **Question
  11 built 2026-12-09, in active development, not approved yet**: the
  detailing practice's `[layout_practice.sizing] longest_piece` (1 to
  30 m) and `[layout_practice.classes.<class>] steel` (`leg`, `bracing`,
  `redundant`; `crossing` refused — the sizer sizes those members as
  bracing), practice version 5 and structure file version 38, each
  written only where given, no effect on Lay out joints; Create the
  members from the outline takes them where its settings give none (the
  command line and the window's family win), said; the Detailing
  practice window's section 6, Member sizing. **The two gaps built
  2026-12-09** (Decision (2026-12-09), as recommended): the window's
  *Splice proposed legs: longest piece* (ticked, it wins over the
  practice's value) and the section library editor's **grade** field
  (writing one raises the file to version 3). **Stage 1c's question 6
  built 2026-12-09**: structsize-002's second plate no longer overlaps
  the end's bolt holes (the joint checks said "does not fit as given"):
  structsize-003's geometry (the end stopping 150 mm short, the plates'
  outlines, the second plate's own bolts at 60 and 100 mm), both cases'
  plate planes on the end's leg as the program seats it; no expected
  value changes. **Question 12 built 2026-12-09**: a material's optional
  `grade` (section library version 3) makes one grade's thickness
  variants one family (one list by mass, each section with its own
  strength). Measured on the eight private towers (the thicker angles'
  material given the thinner one's grade): variant r 128.6 → 122.9 t
  (−4.4 %), all passing, processor time +3.6 % (without `grade` the
  files byte for byte as before); variants a, b, c 3 to 5 % heavier (the
  three largest towers 4 to 11 % heavier by their first choice, the
  others the same), and in a one tower whose first sections no longer
  solve (refused, said). **Question 17, answered** (Decision
  (2026-12-09): "Unless it's very critical go ahead with
  recommendations" — trace it, fix it if a fault): **built 2026-12-09**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/member-sizing.md#the-release-and-the-same-profile-twice-o49-question-17)):
  traced to the take-back — groups taken back together for a buckling
  mode they did not take part in stayed at their first choice, the
  family's heaviest angle — and to the same profile listed twice in one
  family; fixed by the **release** (the groups taken back tried lighter
  again, all, then by halves; `--no-release` leaves it out) and by
  keeping one of two equal profiles (the higher yield strength). Measured:
  the sized real towers 5.8 % lighter, the created members 29 to 36 %
  lighter, all passing as before. **Question 19, answered** (Decision
  (2026-12-09), as recommended: start the groups at every joint the mode
  moved most heavier at once, not only the named members' groups,
  measured; until it solves, refused, said): **built 2026-12-09**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/outline-members.md#3-the-first-choice);
  `--heavier-named-only` gives the rule before). Measured on the eight
  private towers: only the one tower's first choice does not solve; with
  its groups dropped the files are byte for byte as before (the named
  groups were already those around); with its groups kept it **still
  does not solve** — twelve tries of 7 to 18 groups (6 to 9 before), the
  mode moving between two joints held in one plane (a crossarm tip whose
  arm members and hanger lie in one horizontal plane, and the top of the
  peak) at 2 to 4 kN, far below the members' own buckling loads: the
  joints' holding, not the members' size. Refused, said, as before
  (57 s either way). **Question 25, answered** (Decision (2026-12-09),
  as recommended: when the buckling mode keeps returning to the same
  joints, refuse at once and name the joints, the members holding them
  and their plane): **built 2026-12-10**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/outline-members.md#3-the-first-choice);
  `--heavier-every-try` gives the rule before): where the mode moves
  most at a joint it moved most in an earlier try and that joint is held
  only in one line or one plane (its members within 1°), refused at once,
  each such joint named with its members and plane, the outline's
  bracing said to be the designer's; a joint held in space does not stop
  the tries. Measured on the tower above (its groups kept, one sitting):
  refused at the third try instead of the twelfth, naming the crossarm
  tip and its horizontal plane; processor time 55.4 → 28.6 s (−48 %).
- [x] Stage 3 (M): the joint layout's "bigger member" option calling the
  sizer for the member (one group, its joint's members' fit as the
  target). Part B of the goal. **Built 2026-12-09, in active development,
  not approved yet; off by default** (`--bigger-members`; the layout's
  hook is one call, the step in `bigger_members`, the sizer's side
  `Settings::room` and `SizingInput::bolts`): the host of each joint left
  not whole (its widest-legged member, not one of the ends left) made
  wider by the sizer — the lightest of its family with wider legs passing
  the member checks at the load cases' forces, every other group kept,
  its bolts never changed (one bolt size per joint) — its joints laid out
  again, kept only where one lays out better and none worse, at most 24
  groups and 3 rounds; every group kept or not said in the run's notes,
  each joint helped in its own. Measured on the eight private towers
  (laid-out files, their load tables): off, the written files byte for
  byte as before; on, 29 groups bigger (+2.0 t), 88 more ends (+0.6 %),
  **no joint more whole** (none gained, none lost), processor time +43 %,
  and on one tower four joints with clashes the weighing missed (they
  show only in the count after writing). **Question 18, answered**
  (Decision (2026-12-09), as recommended): the weighing takes the look at
  each joint as written, on the file before and after, over every joint a
  changed member reaches — **built 2026-12-09**; **measured again
  2026-12-09** against that day's layout defaults (one sitting, off
  byte for byte the defaults' run): on, 36 groups bigger (+2.1 t), 87
  joints laid out better and 7 worse, **no joint more whole** (4 188 →
  4 187: none gained, one lost at a joint no changed member reaches),
  clashes left 395 → 407, processor time +39 % — it **stays off** (the
  rule: whole joints gained, none lost, within a tenth of the time).
- [x] Stage 4 (L): sizing with the joint layout in the loop (each round's
  choice laid out, the joints left fed back as limits); then one run from
  level 2 to level 4. Part C of the goal. **Built 2026-12-09, in active
  development, not approved yet** (`ohl-structure-size --to-level-4`;
  section 5 of Create the members from the outline;
  [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/member-sizing.md#from-level-2-to-level-4-o49-stage-4)),
  questions 13 to 16 answered as recommended (below). **Measured
  2026-12-09** on the eight private towers against the sizer and Lay out
  joints run by hand on the same defaults (the first round is that run on
  every tower): from the real sections 556 → 881 joints whole of 6 551
  (8.5 → 13.4 %), member steel 135.8 → 221.3 t (+63 %), processor time
  3 140 → 13 185 s, every tower's best round its last; from the outlines
  (groups proposed) 510 → 694 joints whole of 6 691 (7.6 → 10.4 %),
  132.4 → 198.4 t (+50 %), 4 158 → 12 862 s — five towers gained, one
  lost after its first round (kept, said), two ended after it (the sizing
  with the floors did not solve: open question 23). The estimate's rates
  are now these runs' (0.07 s and 0.04 s per member creating and sizing,
  0.55 s per joint laying out, the most per layout: above every run's
  time); `--threads` gives the layout's threads (as
  `ohl-structure-layout`). Open questions 21 to 23 below. **Question
  20, answered** (Decision (2026-12-09): "Unless it's very critical go
  ahead with recommendations": the loop stops after a round that gains no
  joint whole, the best round still applied; the window's estimate under
  a minute in seconds; the rounds counted alike in *Last run* and in why
  it ended): **built 2026-12-09**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/member-sizing.md#the-loop-stops-without-gain-question-20)),
  the stop after **two** rounds in a row without gain
  (`--stop-without-gain`, 0 never) — measured, one was too few: on three
  of the sixteen runs above a round without gain was followed by gains
  (2, 7 and 49 joints whole; 58 lost in all had the loop stopped there);
  with two, one run stops early (the same best round, its file byte for
  byte, processor time −26 %), the other fifteen unchanged byte for byte
  (open question 24).
  **Plan for part C (stage 4), 2026-12-09** (built as answered below). One run from a level 2 outline to level 4: (1) Create the
  members from the outline (stage 2, the detailing practice's longest
  piece and steel per class); (2) Lay out joints on the result with the
  bigger member on (stage 3); (3) **the loop**: the joints left not whole
  fed back to the sizer as limits — per member its least leg width (the
  room stage 3 asks), and per joint the bolts the layout used — then the
  groups sized again (stage 1 with those limits as floors, never lighter
  than a floor) and the joints of the changed groups laid out again;
  until no group changes, at most a few rounds (each round's choice kept
  only where no joint lays out worse and every member passes); (4) the
  joints' checks (Results' joint checks) and the members' checks run
  last on the final file; a member or joint failing is said, never
  hidden. The run writes one file (one undo step in the window) and a
  report: per round the mass, the joints whole, the groups changed, the
  time; per group its section from the outline to the end with why.
  Measured on the eight private towers (variants a, b, c): mass, joints
  whole, CPU, all passing, against stage 2 + Lay out joints run by hand.
  Questions 13 to 16, **answered** — Decision (2026-12-09): "Unless it's
  very critical go ahead with recommendations": each as recommended,
  built the same day (the floors per member's least leg width only; the
  bolts the layout used are the layout's own, one bolt size per joint):
  13. **Where the loop lives**: a new command (`ohl-structure-size
     --to-level-4`) and a window step after Create the members, or inside
     Lay out joints? *Recommended: a sizer command and a step of the
     Create window ("…and lay out the joints"), Lay out joints unchanged
     (it stays one tool; its bigger member option is the loop's one
     round).*
  14. **The floors kept between runs**: written into the file (a member's
     least leg as design data) or only within one run? *Recommended:
     only within one run (no file format change); the report says
     them.*
  15. **When the loop stops without every joint whole**: keep the last
     round or the best round (most joints whole, then the least mass)?
     *Recommended: the best round, said, the joints left listed by reason
     as Lay out joints does.*
  16. **Time**: on the private towers a sizing takes up to about 4 min
     and a layout run on a laid-out file up to about 9 min of processor
     time each; a loop of a few rounds on a fresh outline could take an
     hour or more. A time limit per run (default 1 h, the best round so
     far kept, said)?
     *Recommended: yes, with the time measured and shown before the run
     (settings explain their effect).*

  **Questions 26 and 27, open** (part E, 2026-12-10; the structure work
  on hold after it):
  26. **Floors judged at once**: the decided rule (a floor kept only where
     its joints laid out better in the next layout) loses 17 to 21 % of
     the joints whole the rule before gave (753 → 624 from the outlines,
     881 → 694 from the real sections) for 29 to 32 % less member steel;
     most floors raised do not pay at once, and a joint may need two
     family steps or a neighbour's floor. Judge a floor over two layouts
     (dropped only when its joints did not lay out better within two
     rounds)? *Recommended: yes, measured against both rules; on by
     default as now meanwhile.*
  27. **Orient angles on by default in the loop**: about twice the joints
     whole on every tower (624 → 1 338 from the outlines, 694 → 1 425
     from the real sections) at 2.3 to 2.6 times the processor time —
     about the same time per joint whole; off by the decision's rule (no
     more than a tenth more time). Turn it on by default in the level 2
     to 4 run (its estimate already counts the time)? *Recommended: yes;
     the time is the layout's honest work on joints that can become
     whole, shown before the run.*

  **Questions 21 to 25, answered** — Decision (2026-12-09): "Unless it's
  very critical go ahead with recommendations" (the standing direction):
  each as recommended, built in part E (question 25 above; the others
  below, each with its measurement). Question 24: the stop after **two**
  rounds in a row without gain is kept, recorded as decided (replacing
  "one" of question 20).
  21. **Orient angles in the loop**: a fresh level 3 file keeps the
     generator's rolls, and most of its joints are left because a member
     lies off the face it bolts onto (461 of the 822 joints left on the
     tower looked at). Orient angles before laying out, measured on four
     towers' level 3 files (real sections, one sitting, the joint
     details given by hand replaced in both runs): 378 → 582 joints
     whole (+54 %), processor time +0.6 %. Run Orient angles in the loop
     before each layout (Lay out joints itself unchanged)? *Recommended:
     yes, on by default in the level 2 to 4 run, said in its notes,
     measured on the eight towers before it is on.* **Built 2026-12-10**,
     off by default
     ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/member-sizing.md#orient-angles-before-each-layout-question-21);
     `--orient-angles true`, the window's tick): measured on the eight
     towers from their outlines (floors only where wider legs help in
     both), 624 → 1 338 joints whole (every tower gained, none lost),
     149.8 → 161.6 t of member steel, processor time 14 571 → 33 944 s
     (+133 %: the layout plans many more ends in depth; the turning
     itself 1 to 2 s a round); from the real sections 694 → 1 425, 149.4 →
     152.0 t, 10 499 → 27 114 s (+158 %), every tower gained — above the
     tenth more time the decision allows, so off by default. Open question
     27.
  22. **Floors only where wider legs can help**: every joint left asks
     its host wider legs, whatever its reason; the joints gained cost
     +63 % member steel from the real sections (+325 joints whole) and
     +50 % from the outlines (+184). Ask a floor only for the reasons
     wider legs can help (a bolt or an edge distance that does not fit, a
     clash, no room), and keep a floor into the next round only where its
     joint laid out better? *Recommended: yes, measured (joints whole and
     steel against the rule now).* **Built 2026-12-10**, on by default
     ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/member-sizing.md#floors-only-where-wider-legs-help-question-22);
     `--floors-where-helps false` and the window's tick give the rule
     before): a floor raised is judged after the next layout, kept where
     the ends left at its joints are fewer, else dropped and its member
     not asked again in the run, each round's counts said. Measured on the
     eight towers from their outlines: 753 → 624 joints whole, 210.5 →
     149.8 t of member steel (−29 %), processor time −5 %; one tower
     gained (30 → 39), one the same, six lost 5 to 32 each (most floors
     raised do not pay at once: 13 to 45 kept, 16 to 210 dropped per
     tower in round 2); from the real sections 881 → 694 joints whole,
     221.3 → 149.4 t (−32 %), processor time −20 % (every tower lost, 1
     to 40 each). Open question 26.
  23. **A round's sizing that does not solve**: on two towers (from their
     outlines) the sizing with the floors ended with a choice that did
     not solve at its final run (a buckling mode at joints held in one
     plane), so the loop ended after its first round (kept, said). Trace
     it in the sizer (its final choice should be one that solved, the
     groups taken back to their last solving sections) and fix it if a
     fault? *Recommended: yes; until then the rounds so far are kept,
     said, as now.* **Built 2026-12-10**
     ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/member-sizing.md#the-loop);
     `--no-final-solved` gives the rule before): traced to the sizer — on
     both towers the sizing with the floors ended in a cycle, and the
     cycle's heaviest sections per group (like the last two choices'
     heavier ones when not settled) were never solved together; where the
     final run does not solve with them, the groups not at the sections
     last solved go back to them (by the mode's members, else those
     around, else all) until it solves, said. Measured: one group went
     back on each tower, both ran all four rounds — joints whole in the
     best round 89 → 132 and 79 → 95, member steel 16.6 → 22.6 t and
     15.8 → 22.0 t, processor time 795 → 2 114 s and 649 → 1 800 s.
     The same within a round (found measuring question 22): a round's
     choice not solving with **no group lighter** than the sections that
     solved (a floor's wider legs) was refused ("no lighter group left
     to take back"); now the groups not at the sections that solved go
     back to them the same way, said.
  24. **Question 20's stop: two rounds in a row, or one** (as decided):
     one round without gain stops too early on three of sixteen runs
     (58 joints whole lost in all); two saved processor time on one run
     only at three rounds (−26 % there). *Recommended: keep two (built,
     on by default); with more rounds the saving grows.*
  **Equal legs in the frame analysis** (a core change, asked in part C:
  the frame analysis took an angle's legs as alike only where iy = iz and
  wy = wz exactly, so a library's equal angle whose values differ in their
  last digits was refused for a mirrored orientation, ending a sizing that
  tried it) — Decision (2026-12-10): "Yes go ahead but we'll put the
  structure part on hold after that to focus on the line design for a
  bit". **Built 2026-12-10**
  ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/structures-fe.md#model-and-axes);
  `Section::legs_alike`, `model::LEGS_ALIKE` = 1e-6 of the larger; no
  format change): in the example library five sections are taken alike
  now and not before (four of equal angles — single, double, cross, one
  invented — and a regular polygonal pole), none other; every model of
  the examples and of the structure analysis benchmarks (33) reads to the
  same model as before; the level 2 to 4 tests no longer need their
  horizontals turned the other way round. After this part the structure
  work is on hold (the decision's second half).
- [ ] Later (the decision's "for now" and "later" items): a gauge per leg
  width (a gauge table) as a detailing-practice value, used by Lay out
  joints and the sizer alike (question 1; the mid-leg gauge kept for
  now); a geometric rule proposing the class redundant (a member whose
  ends lie inside two other members' runs), as a proposal the designer
  confirms (question 6); a code plugin's own starting values through an
  additive optional export, if wanted (question 5); a setting "the four
  faces alike" (question 8).

**Questions 1–10, answered** — Decision (2026-12-06): "The idea would be
to be able to go from level 2 to 4 automatically once we have all the
load cases so go ahead with recommendations": each as recommended (built
or recorded above and in the [decision log](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md)).
The questions of stage 1c (1–6, asked with that stage) were answered the
same way.
1. On the private towers the joint-fit limits kept about two thirds of
   the groups one size heavier than their check alone needs (a few per
   cent of the mass), all by one rule: the code's edge distance to the toe
   with the bolt at mid-leg — the towers as built break it at a few
   hundred member ends each (narrow legs, their own bolts). Keep the
   mid-leg gauge (as Lay out joints draws one line)? *Recommended: keep
   it for now — it is what the layout builds; a gauge per leg width (a
   gauge table) as a detailing-practice value, used by the layout and the
   sizer alike, as the next step if wanted the narrower legs.*
2. A choice the structure does not solve with is taken back group by
   group and never made lighter again. *Recommended: keep (on the safe
   side, said per group); revisit with stage 4.*
3. Groups whose members carry capacities written by hand are left as
   they are. *Recommended: keep (they describe the old section).*
4. (Stage 2) A leg running straight from the foot to the top is
   proposed as one group, one section: an outline does not say where the
   leg is spliced, and the rule decided makes pieces in line of one
   section one part. Real towers step their legs down two or three
   times. *Recommended: a "splice here" mark on a joint (or a longest
   piece length as a detailing-practice value, e.g. the shop's bar
   length) that ends a proposed leg group there — the next step if
   lighter legs are wanted from an outline; until then the designer
   splits the proposed leg group by hand.*
5. (Stage 2) The starting values (slenderness 100 / 150 / 150 / 200, 50 %
   of A·f_y and of the Euler load) are the program's own. *Recommended:
   keep them as defaults; a code plugin could give its own through an
   additive optional export later (not needed: the final choice is the
   plugin's already).*
6. (Stage 2) A member without a class is never taken as a redundant from
   the shape (said NOT ON THE SAFE SIDE). *Recommended: keep; a body
   generator's redundants are known and classed. A geometric rule (a
   member whose ends lie inside two other members' runs) could propose
   the class later, as a proposal the designer confirms.*
7. (Stage 2) Supports are never guessed: an outline without a supported
   joint is refused. *Recommended: keep (Design › Support the feet is one
   click).*
8. (Stage 2) The mirror images that make one proposed group are those
   about x and y; the transverse and the longitudinal faces of a square
   tower stay two groups (different forces). *Recommended: keep; a
   setting "the four faces alike" if wanted the repetition.*
9. (Stage 2, measured) A choice the structure does not solve with goes
   back to the first choice, which is heavy (its buckling length runs
   between the points held in two directions — a start by the pieces'
   own lengths did not solve on three of the five towers tried): on three
   towers 155 to 177 groups ended there and the result is heavier than
   as built. *Recommended: build next a take-back that steps a group
   back section by section (half-way to its start each time) instead of
   all the way, in stage 1 and stage 2 alike — the "finer take-back"
   already noted for stage 1 —, measured on the same towers before it
   replaces today's rule.*
10. (Stage 2, measured) Every role is chosen from one family by default
   (the library's equal angles of its most numerous steel); the towers'
   own groups use several steels, which alone leaves the result up to
   19 % above stage 1. *Recommended: keep the default (the program
   cannot know the steels a builder stocks) and let the detailing
   practice name the steel per role, so that a utility's practice file
   carries it.*

**Questions 11 and 12, answered** — Decision (2026-12-09): "Unless it's
very critical go ahead with recommendations" (the standing direction,
given 2026-11-18 and renewed 2026-12-06): each as recommended, and stage
1c's question 6 (fix structsize-002's geometry) the same way (built or
recorded in part A's follow-ups below and in the
[decision log](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md)).
11. The longest piece and the steel per role as **values of the
   detailing practice** (question 4 and 10's recommendation) need the
   practice's format to rise: two optional keys, e.g.
   `[layout_practice.sizing]` `longest_piece = "12 m"` and
   `[layout_practice.classes.<class>] steel = "<material id>"` — practice
   version 5, the structure file's version raised only where a file
   gives one (as each practice key before), older files read unchanged, a
   plugin's `layout-practice` answer carrying them as text (no interface
   change). *Recommended: yes, both; the window's setting then shows the
   practice's value and the sizer takes it. A "splice here" mark on a
   joint (a joint field, also a format change) only if the longest piece
   is not enough.*
12. A role's family is one shape and one material; a steel's thicker
   sections lying under a material of their own (a lower yield strength
   above a thickness) are then never chosen with the thinner ones — on the
   private towers eight equal angles, among them the thickest. *Recommended: let a
   family span the materials of one steel grade by thickness (the
   material's grade named in the section library, a library format
   change to ask separately), so the default family reaches the heavy
   angles; until then a family per role is chosen by hand.*

### Done and taken out of this list
Built, in active development (not approved yet).
- **O5. Tension-only parts that stay nearly free** (decided 2026-10-19):
  a tension-only member carries compression up to its own buckling load,
  so it always solves (U1); the energy-based active-set update stays for
  later (U1, Structure analysis — known limitations).
- **O6. Clearances to the structure body** (2026-10-25, details decided
  2026-10-19): Checks › Internal clearances… and `ohl internal` — the
  conductors, jumpers and strings' live ends against every member, to the
  member's surface; the volumes on the strings (sphere, cylinder, box,
  cone; grounded, electrified, insulated; freedoms; several strings in
  one assembly), exact on the convex solids; rules `[[internal_rule]]`,
  by voltage or by the system's insulation level (2026-11-11), another
  distance with wind; a user guide page of its own (2026-11-12);
  [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/internal-clearances.md).
  Decision (2026-12-06): "Unless it's very critical go ahead with
  recommendations" — a **reach shorter than the body** (a member farther
  from a conductor's clamp in plan than the reach less the required
  distance) said NOT ON THE SAFE SIDE per structure and rule, with how
  far and the reach that covers it; the centre-line note in its full
  NOT ON THE SAFE SIDE form (built 2026-12-06, in active development,
  not approved yet).

*In Part A:* O3 item 2 (one name per object; attachment points linked
to joints, the Link tool and rigid links, in both applications). *In
Part C:* O9 (code-specific wind on structures, in the design-code
plugins).

## Unfinished or approximate (known limitations)

- **U1. Tension-only members** now carry compression up to their own
  elastic buckling load (O5, decided 2026-10-19; built, in active
  development, not approved yet): beyond it they are **bowed** and carry
  that load, shown in the results; without a second moment they go slack
  as before. A set that goes round, or a tie hiding compression in one
  half (a slightly kinked tie), has its ties split into their members:
  the case that used to go round now settles. *Still open:* keeping
  members active (flagged *approximate*) remains as a last resort when
  single members go round — no model tested reaches it; the
  energy-based active-set update that would always settle is for later
  (O5); no post-buckling rise or bending of a bowed member.
- **U2. Imported lattice towers**: looked at (2026-10-19; built, in
  active development, not approved yet). Most failures were the import:
  the source program's tension-only *beams* (insulators hung from the
  middle of such rods, X-bracing crossings) brought in as tension-only
  trusses, and joints placed at coordinates rounded to four digits
  (joints meant to be coplanar a little off: not held, nearly free,
  "unstable"). The core now has tension-only members that bend
  (`bending = true`) and members not checked (`check = false`, the
  source's fictitious members); the private importer uses them and places
  joints by their definitions. With U1 (compression up to the buckling
  load) and the relative holds, all but two of the first line's imported
  towers solve. A hold relative to its line is no longer refused above
  the 1 % limit (decided 2026-10-19), only flagged; holds to the ground
  still are. *Still open:* two towers stay unstable — joints a little
  off a plane by the export's rounding of their primary coordinates, and
  a small frame group that turns about the line of its frame chain.
  *Decision (2026-10-19):* the reading of the "tension-only beam" confirmed;
  the relaxed refusal for relative holds accepted; rebuilding rounded
  primary joints (one tower left) later; the exports keep the bending.
- **U4. OHL-Structure**: *built, in active development (not approved
  yet)*: the Results tab solves on the chosen extension, with the line's
  pole check (as the line does); wind bands rise with an extension (line
  and app, one rule); the structure report (HTML and members CSV, menu
  and `ohl-structure-report`). Follow-up of 2026-10-19, built (not
  approved yet): **the wind on the structures set apart from the wind on
  the wires** per load case (`[case.structure]` of the `.ohllc`, version
  2: the structures' own wind pressure and factor, defaulting to the
  weather case's pressure and the transverse factor; design-code plugins
  can supply them in the load cases they generate, the example plugins
  give none) — one rule for the line's structure checks (bands, member
  wind, pole) and OHL-Structure (the line values carry it; line cases put
  it on the members and the pole; recipes take `structure_wind` /
  `structure_wind_factored`); **`ohl structure analyse|report`**: `ohl`
  asks OHL-Structure's headless tool `ohl-structure-report` for a
  structure's results in JSON (a program of its own, found next to `ohl`,
  on the `PATH` or through `OHL_STRUCTURE_REPORT`; no crate dependency).
  Still open: the **report format, awaiting a decision** (reports
  will be needed as for the line); a PDF of its own and the input hashes
  in the report with it. Since 2026-10-25 the load cases' wind on the
  body takes the line's member wind (U5's drag and shielding factors);
  only the older form's pressure loads still take the projected area
  without drag.
- **U5. Cross-section library**: sections are now typed in OHL-Structure
  (Sections & materials › Cross-section library: new, edit, duplicate, delete,
  properties computed as typed, undoable), and the member wind takes drag
  and shielding factors as **data** (a `[wind]` table of the section
  library, from a design-code plugin's new optional `structure-wind` or
  typed): OpenOHL finds the lattice faces, their solidity ratios and which
  face shields which member. Still open: no code's factors yet (the code
  plugins return none, so the generic drag stays and nothing is shielded);
  the factors on OHL-Structure's surface loads and materials typed in the
  editor since 2026-10-25; built, in active development (not approved yet).
  *Decision (2026-10-19):* the choices of U5 confirmed (factors on the FE
  member wind only; only members in a face turned to the wind shielded;
  the face outline as the convex hull of its joints; no factor outside a
  table's range). **Materials typed in the section editor**: built 2026-10-25 (in active
  development, not approved yet): new, edit, duplicate, delete, a rename
  carried to the sections and the default material.
  *2026-11-15 (review of the member wind on inclined members; decided: "go
  ahead with your recommendations"), built, in active development, not
  approved yet:* SIA 261's inclination factors (Tab. 74) built in for every
  non-round shape and sin θ for round ones, tapered below 30° with the
  projected area, curves per shape in the library's `[wind]` so a code
  plugin can give its own, sin² kept as an option; without a given drag,
  SIA 261's force coefficient for the shape (Tab. 71) instead of 1 — the
  member wind up by about 16 to 24 % on the reviewed towers.
- **U6. Body generators**: redundants, plan bracing, widths per panel and
  several points on one crossarm built (2026-10-19, options off by
  default, in active development, not approved yet). A file using one is
  written at `.ohls` version 6 (one unreleased raise, also for anything
  else added before the next release; an older program says "newer").
  The joints the stabilisation holds across their face (the redundants'
  and plan bracing's) are held relative to the ends of the members they
  cut, so with P-Delta they follow the face: what they take is below
  5·10⁻⁴ of the loads in the tests, as in first order (held to the
  ground: 0.2–1.1 %), and a load across such a joint goes to the line's
  ends instead of the ground.

> **Comment:**

*In Part A:* U7 (the structure screen in OHL-Design) and U8 (level 2
and 3 members drawn with the line).

## Proposed stages (to discuss)

3. **Structures checked** — the codes moved into plugins behind the
   code-check interface (O4); OHL-Structure's open points (U4–U6).
4. **Line and structures together** — interaction levels 3 and 4 (O7).

## Detailed record

### Phase 5 — Advanced engineering modules
*Goal: feature parity with professional workflows.*

*Status: built as a base, in active development (not approved yet). Each item says what is simplified or left for later.*

- [x] `ohl-structures-fe`: 3D frame/truss FE analysis of lattice towers and poles (geometric non-linearity, guys) — standalone module. *Base:* `.ohlfe` models (truss, 3D Euler–Bernoulli frame, tension-only cables with pretension, supports, springs), first order or P-Delta (geometric stiffness, Newton iterations with exit clauses), skyline LDLᵀ with RCM ordering (1000 members in milliseconds), member usage (tension, compression with Euler buckling, linear N + M interaction; a member's own capacities and effective length, angle legs by structure directions, a dead-load factor on the self-weight), attachment nodes fed with each load case's factored loads (`fe` check in the structure usage, `ohl structures fe`, the Results tab of OHL-Structure). *Simplified / later:* no corotational large rotations, wind on the structure body only on profiles from the cross-section library (drag per shape, face drag by solidity and shielding of the faces behind only when the cross-section library's `[wind]` gives them — from a design-code plugin or typed; else one drag factor, no shielding), no code column curves or angle-section eccentricities, no member-load cases beyond self-weight and the load-case recipes, no 3D view of the model in OHL-Design. *Since then, built, in active development (not approved yet); added to this page 2026-11-07:* member capacities by ASCE 10-97 in the core, the default (2026-10-27; column curves, end eccentricity and restraint, angle legs' local buckling, bolts and net section; [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/asce10.md)), with its torsional and torsional-flexural buckling by the profile's symmetry (2026-11-03); SIA 263:2013 as a second capacity method beside it (`capacity = "sia263-2013"`, decided 2026-11-03; [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/sia263.md)); the end conditions and bolts taken from the joints where they are defined (O19)
- [x] **Joint stabilisation**: lattice towers drawn as trusses solve — joint directions no member stiffens (coplanar or collinear trusses, a frame chain free to spin) are held when the model would otherwise be a mechanism, and the force they take is reported; a load no member holds is refused (a hold to the ground; a hold relative to its line is flagged above the limit, not refused — decided 2026-10-19); true mechanisms are named with the joints that move *(since 2026-10-19, U6, not approved yet: a joint on a straight line of members is held relative to the line's ends, following its face with P-Delta; the others to the ground)*
- [x] **Tension-only members** (`kind = "tension"`, the "tension-only" members of tower programs): a truss in tension and in compression up to its own elastic buckling load π²EI_min/L_k² (L_k: `lk`, else `k` × length, k = 1 pinned), **bowed** beyond it carrying that load (slack without a second moment); solved by active-set iterations on that cap (members beyond it bowed, those loaded less put back, first order then P-Delta); members on one line through a joint switch as one tie, split into their members when the set goes round or a half hides compression; bowed members named in the notes, usage, `ohl structures fe` and OHL-Structure's results (benchmark `structfe-011`); tension-only members that bend (`bending = true`, a tower program's tension-only beams: frames while in, trusses bowed or slack; benchmark `structfe-012`) and members not checked (`check = false`, its fictitious members), `.ohls` 6, `.ohlfe` 3. *See Known limitations below:* the last resort
- [x] Wood/steel/concrete pole libraries and checks. *Base:* `.ohlp` poles (taper by diameter or circumference, fibre stress for wood, moment capacity at the ground line or by height, hollow wall), moment along the pole from the factored attachment loads (both directions, offsets) plus wind on the pole, P-Delta amplification from a tapered frame model (`pole` check, `ohl structures pole`). *Simplified / later:* one amplification factor for every height, no foundation/embedment check, no shear or deflection limits, no pole class tables (user data). *2026-11-03 (decided), built, in active development (not approved yet); added to this page 2026-11-07:* hollow steel pole shafts by ASCE/SEI 48-19 (the default for them, [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/asce48.md)) or by SIA 263:2013 (`pole code`), wood poles by SIA 265:2012 ([theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/sia265.md)); member buckling of a steel shaft by SIA 263 said not covered

#### Structure analysis — known limitations (unfinished)
- [ ] **Tension-only sets that do not settle — last resort** (recorded 2026-10-18; O5 decided 2026-10-19). Since the buckling-load cap and the splitting of ties (above), the case that used to go round (a pair of diagonals in halves through a joint slightly off a tie's line, the joint held otherwise only by a weak spring) settles. Kept as a flagged **last resort**: when single members still go taut and slack in turn (or after 1000 solves), they are **kept active as ordinary truss members**, the others iterated on, and the result is flagged — a note *"tension-only members kept active because the set did not settle: … — approximate (last resort)"*, those members marked *kept active (did not settle)*, the structure's usage **approximate** (never a plain pass). No tested model reaches it. Later (decided with O5): the energy-based (or damped) active-set update, which would always settle

### Structures in their own axes, three detail levels
*Before 1.0, agreed (2026-10-10). A structure is defined
in its own axes (x right of the line, y ahead, z up; 0;0 at the centre)
and placed in the line by a position, an angle and a height adjustment.*

- [x] Placement: the type's z = 0 may be any reference level (usually under the lowest crossarm); `foot` gives the level of its feet, so the placed structure stands with its feet on the ground, raised by the structure's `height_adjust` (foundations); extensions lengthen the body below the reference level
- [x] One file per structure (`.ohls`): joints and members in the type itself (sticks), level 3 adds sections, materials, supports and member kinds (truss / frame / cable / tension) to the same members; `.ohlfe` models still read. The level is **derived from the content** (1 stick figure → 2 lattice outline as soon as there are members → 3 as soon as every member has a section and a joint has a `support`; a structure standing only on springs stays at level 2 today); the marker follows
- [x] String points as joints, so strings follow the members *(since 2026-10-21 a point needs a joint: built, in active development (not approved yet) — a point is no longer put along a member; a joint is inserted on the member, the member split and continuous; files that placed one along a member are read so)*
- [x] Symmetry (optional, decided 2026-10-17): members and joints copied about x, y or both, to ease building — `[[symmetry]]`, edits mirrored, **Make symmetric** in OHL-Structure
- [x] **Body generators** (format version 3; the options version 6): legs and panels (single, X, K, diamond, Warren; horizontals), crossarms (triangular, rectangular), peak, copy a face — each writing ordinary joints and members; rebuild replacing only what a generator made; member groups with a section and kind per group; options off by default: redundants per panel (one or two levels), plan bracing (X, diamond) per level and where the slope changes or at the crossarms' levels, widths per panel, several points on one crossarm (2026-10-19)
- [x] **Poles with levels and extensions**: a `[pole]` table in the structure file (outline by height, round or polygonal; a solid pole counts), its levels, the pole check reading it as a `.ohlp`; extension pieces and leg extensions in the FE model of each placed structure *(U4, built, not approved yet: the pole check and extensions in OHL-Structure's FE results, wind bands raised by an extension, the structure report — HTML and members CSV from Results › Structure report… and `ohl-structure-report`, its format still to be decided; the structures' own wind per load case, `[case.structure]` of the `.ohllc`, one rule for the line and OHL-Structure; `ohl structure analyse|report` asking `ohl-structure-report` in JSON)*
- [x] Lattice tower geometry from another program's XML export (joints, members, sections) into levels 2 and 3 *(the private importer, outside the public code; see U2)*
- [ ] Level 2 from LiDAR: a plugin (later); the classes holding structures chosen by the user from all classes, as in the display options
- [x] Clearances to the structure body: none for level 1 (LiDAR points only, separate topic); levels 2 and 3 computed *(O6: the conductors, jumpers and strings' live ends against the members, and the volumes on the strings, 2026-10-25)*
- [x] **Structure application OHL-Structure** (`ohl-structure`, decided 2026-10-17, [spec](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/structure-building.md)): a separate program on the same workspace crates, started from **Edit** on a structure in OHL-Design or by opening a `.ohls`, or on its own (start page, launcher, its own libraries and plugins); its tabs (geometry, body, design, load cases, results, use in the line), undo, what is missing for each level *(the structure report built, its format still to be decided (U4); not yet: the mechanism found by a trial solve among the advice)*
- [x] Levels as decided: 1 attachment points only (stick figure, not verifiable); 2 the real geometry (no code check); 3 every part and joint detail, computed (FE) and code-checked (e.g. SIA 263). **Poles** the same: 1 points without body, 2 outside lines, 3 detailed engineering (a wall thickness, or solid). `[[body]]` polylines give level 2 only in 3D. At levels 1 and 2 maximum loads only on the strings, never for the structure itself (its capacity only at level 3) *(the level derived from the content; the code check of level 3 waits for the code-check plugins below)*
- [x] A structure file as a structure family: body and leg extensions chosen per position adapt it to the ground; each placed structure unique to its position (its own name, loads, model, results) — OHL-Structure started for a placed structure works on its own loads and extension
- [x] **Load-case recipes** per structure (`[[load_case]]`, `.ohlslc` or CSV): which line value, factor, one-sided share, on which points or members, surface loads (wind, snow); evaluated by the core with the line's values at each placed structure; the loads in a table, editable (typed values kept over the evaluation), exported and imported *(since 2026-10-25 a load case of two parts — the line's forces, unfactored and a windy case from both sides, with their factors and a tick per point; the loads on the structure itself: self weight, wind on the body in eight directions, ice, point loads — in the Load case editor; the older form still read; [spec](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/structure-load-cases-spec.md))*
- [x] **Cross-section library**: a project library kind the structures refer to (not copied), exported and imported *(base: `.ohlsec` profiles and materials with computed properties; a member's section from the library first, then the structure's tables; the FE check's member wind on the profiles, the wind bands kept out of the model; member areas for surface loads; sections typed in OHL-Structure (Sections & materials › Cross-section library: the library's shapes, properties computed as typed, what is wrong said, each change an undo step in order with the structure's edits; members pick them); wind factors for structures as data (`[wind]`: drag per shape, a lattice face's drag and shielding by solidity ratio and spacing) from a design-code plugin's optional `structure-wind` (WIT `code-wind-plugin`, interface 0.3 unchanged for older plugins; the code plugins' stubs give none) or typed, with the faces, solidity ratios and shielding computed from the geometry (`docs/theory/structure-wind.md`, validation cases structwind-001/002). Since 2026-10-25: materials typed in the editor, and the load cases' wind on the body takes the member wind with these factors. Later: the codes' factors in their plugins (O9))*
- [x] Structure exports: IFC4 (member solids and the analysis model with load cases), IFC2x3 for steel-detailing programs, SAF 2.2 (xlsx) for analysis programs, CSV tables; checked with free tools (IfcOpenShell validation with the schema's rules, geometry and content; SAF sheets, columns and references; `tools/check_structure_exports.py`, test run when `OHL_IFC_PYTHON` is set) and sample files in `examples/exports/`; a tension-only member that bends is exported as a frame with its tension-only behaviour and `check = false` as information (IFC property set, the analysis member's description, SAF layer, CSV columns) *(not yet: the imports tried in another program; other tower programs)*
- [ ] Code checks of members and joints as plugins (e.g. SIA 263) *(2026-11-11, built, in active development (not approved yet): the interface — `member-check`, `joint-check`, `bolt-distances`, 2026-11-18 `member-check-full` — with an example plugin; SIA 263:2013 and ASCE 10-97 moved into the bundled plugins `sia263` and `asce10` on 2026-11-18, with `joint-check-full`, and their bolt capacity for the bolt tools (`bolt-distances-full`, third round); not yet: the pole codes, O4)*
- [ ] **Fully integrated structure editors with a 3D preview** for every detail level (1 stick figure, 2 sticks of the structure, 3 full design), all in one window: geometry, members, sections, materials, supports, strings and wire points, the type's use in the line, checks — lattice towers and **poles of wood, steel (and concrete)** alike *(base: OHL-Structure, with poles in Body › Pole and Design › Pole, sections and materials typed; still to come: checks per level, the use in the line)*

### Structure–line interaction — levels of computation
*Agreed (2026-10-10), levels defined 2026-10-17 as is common in line design software: how far the line and its structures are computed together, chosen per run.*

- [x] **Level 1** — ruling span: sections sagged by the ruling span method on rigid structures
- [x] **Level 2** — FE of the wires on rigid structures (`ohl-wirefe`, what OpenOHL has today); the conductors' forces put on the structures, every structure checked once *(today's structure loads and usage)*
- [ ] **Level 3** — FE of the wires with a linear stiffness matrix at each structure's suspension points, derived from the structure (level 3 structures only) *(built, in active development, 2026-11-16: the structure loads, wire tensions, string checks and the loads sent to OHL-Structure; the clearances still rigid, said)*
- [ ] **Level 4** — the full solve: structures and line iterated until both converge (displacements and forces between passes below tolerances; exit clauses, damping, reports of what did not converge) *(built, in active development, 2026-11-16: the same checks as level 3; a structure failing at level 4 taken linear and reported failing; the clearances still rigid, said)*
- [ ] The level chosen per line (Line › Criteria › Calculation options) and per run (`--structures-as`), shown with every result that takes it; a structure below level 3 is rigid at levels 3 and 4, and the result says so *(2026-11-16; per check and per structure group later)*

---

# Part C — Shared

The engine both applications run on, the formats, plugins and SDK, the
server and version control, validation and docs, 1.0 and further ahead.

## Where it stands

- **Two applications on one engine**: **OHL-Design** (`ohl-design`: the
  line, sag-tension, clearances, layout, drawings) and **OHL-Structure**
  (`ohl-structure`: structures and their loading), with the `ohl` command line.
  Project renamed OpenOHL (formerly OLS CAD).
- Phases 0 to 5 of the detailed records are built as a base, all in active development (none approved yet); the structure work
  (levels 1–3, poles, extensions, generators, loads per placed structure,
  FE with joint stabilisation and tension-only members (compression up to
  their own buckling load), cross-section library,
  exports) is in place with the limits listed below.
- **321 validation cases pass** (count of 2026-11-29, `ohl validate
  benchmarks`; 315 before the six of that day, `joints-025…030`, a bent
  plate's bend with the lap's eccentricity apart; 277 on 2026-11-18, the last added that day: `sia263-001…003`, run through
  the bundled plugin; with O22, 2026-11-11: `tbbim-003`,
  `finstr-001…004`, `saglim-001…002`, `hotcreep-001…003`,
  `ptforce-001…002`, `tbgap-001…003`) and there are 27 theory pages; the
  private Swiss plugin and the importers of another program's files live
  outside the public code.

### Just finished (2026-11-14)
All built, in active development (not approved yet):
- **Check windows** (2026-11-12): each with a user guide page of its own
  opened by its user guide buttons, the help beside each field (the grey
  lines behind a (?)), units in the labels, what is not on the safe side
  said; the swing arc on by default in the clearance, vegetation and
  safety volume checks; the field windows in three pages (3D volumes, 2D
  profiles, 2D cuts); plugins' help pages of their own.
- **The built manual inside the applications** (2026-11-12): Help and
  the user guide buttons open it offline.
- **A CAD navigation scheme** and a red snap dot where a click would
  pick, in both applications (2026-11-12).
- **Version management** (2026-11-10): one window for every merge,
  library files merged entry by entry, keep both offered.
- **Packaging** (2026-11-11): a draft release workflow with the Windows
  installer, the macOS disk image built locally.
- **Safe side** (2026-11-08 to 11-09): checks not done are said, never
  passed; clauses not covered named; clearance distances growing with the
  altitude.
- **Post insulators** (2026-11-14): on structures, fixed or braced, their
  load to their base with its moment, their ratings checked, a jumper at
  their top at a fixed exit angle; a jumper's load on a clamp fixed to the
  structure no longer dropped.
- **Staking table** (2026-11-14): Line › Structures › Staking table… and
  `ohl staking` — stations, offsets, line angles, spans, coordinates,
  ground, bearings, and the feet of the typed structures.
- In Part A: O22–O26 in part, the plans (O14). In Part B: level 4 and the
  joints in the calculation, the code-check plugin interface (O4).

### Just finished (2026-11-07)
All built, in active development (not approved yet):
- **One shared UI crate**, `crates/ohl-ui` (decided 2026-11-07): the
  look, messages, notices, long tables, the artwork's drawing and the
  glyph test's helpers, used by both applications; still to move: the
  hotbar's drawing and the check footer
  ([A shared UI crate](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/ui-shared.md)).
- **Duplicate code merged** (2026-11-06): helpers that had been copied
  around (CSV fields, the 3D cross product, the tick menu, the
  out-of-date test, the weather case match and others) have one
  definition each; no change of method or result. The copies between
  the two applications that stay are decided in the same page.
- **The docs checked as a whole** (2026-11-04): every page in the book,
  every `ohl` command in the overview; measuring with two angles for two
  points and an Angle tool for three.
- In Part A: the thermal rating at a current, the conductor surface
  gradient in 2D cuts, the clearance runs counted and faster, the radial
  ground clearance within the reach, the wire solver's relaxation
  without its own clock, the sheet templates explained with drawings,
  the plans' headings and scale bars, the field windows' shared setup.
  In Part B: the joint details, SIA 263 and the pole codes, the load
  cases per structure.
- **GitHub issues tidied** (2026-11-07): the epics #28 (tower and pole
  FE), #44 (the renderer), #48 (version control) and #50 (roles and
  permissions) closed as built bases, their follow-ups on this page (O4,
  O7, O19, O20; Phase 3's renderer items; Server and version control —
  more capabilities); #12 retitled "Creep: a time-based law" (Phase 1);
  #34 (stable plugin SDK and registry) and #35 (theory manual and
  validation report) still open (Phase 6).

> **Comment:**

## Open points — waiting on a decision

*Done and taken out:* O2, the project folder renamed on disk (2026-10-18;
folder, repository and website renamed, formats, crates, plugins and
local data ols → ohl).

### O9. Design-code loads still to come
Security / broken-wire and construction loads, and code-specific wind on
structures, in the design-code plugins. The core's **broken-wire case**
built 2026-10-25 (in active development, not approved yet;
[Load cases](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/loads.md#a-broken-wire-casebroken)):
a load case names the section, the span (or every span, one at a time,
the worst of each force kept) and optionally the set (`[case.broken]`,
`.ohllc` 3); the section is solved with that wire gone, its clamps held
by their strings alone (the strings next to the break swing to the spans
left), giving the unbalanced longitudinal loads at the structures
(validation `brokenwire-001…003`, hand-checked); `ohl line
--load-cases`, the Load cases library; such a case reaches
OHL-Structure as a library case of the structure's groups (since
2026-11-15; before, also as an unfactored line result from Criteria ›
Loads for structures, now gone). Still to come: the codes' security
and construction cases written by their plugins (the format is
documented for them), the dynamic impact beyond a factor. (A single
subconductor of a bundle broken: `subconductors = k` since 2026-11-11,
both readings — gone and hanging in the spacers — since 2026-11-25,
[O48](#o48-two-safety-gaps-closed-the-climbing-load-on-every-member-a-single-subconductor-of-a-bundle-broken).)
*Status (2026-11-03; added here 2026-11-07), built, in active
development (not approved yet):* `.ohllc` version 4 — several broken
wires in one case, solved together per section, and **removed**
conductors (the wire absent from the solve) apart from broken ones
(decided: broken only for conductors that actually break); a broken-wire
case sent to OHL-Structure breaks all its wires and leaves its removed
conductors out.
*Status (2026-11-29), built, in active development (not approved yet):*
**Decision (2026-11-29):** "go ahead with the ice and wind on a single
span." — `.ohllc` version 8: a load case's **span rules**
(`[[case.spans]]`), relative to the structure the loads are for: the
spans behind, ahead or both (optionally the n next to it), all wires or
the phases, the earth wires, one side of the centre line, some sets, one
circuit, each with a factor on the ice load and on the wind and an added
weight (× each wire's own weight); `mirror` (default) solves each way
the rules name as its own case. Each structure takes the line solved
with the rules about itself (level 2: structures whose sections are
apart in one solve; level 3 and 4: one coupled solve per structure);
the structure loads, the usage checks (the allowable spans not checked
in such a case, said), OHL-Structure's library cases and their line
forces take it; the Load cases form's section 4 *Ice and wind on single
spans* edits it, with its time
([Load cases](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/loads.md#version-8-ice-and-wind-on-single-spans-casespans)).
For the design codes' unbalanced ice, unbalanced wind and longitudinal
security overloads; the codes' plugins write the rules with their own
factors.
**Decision (2026-11-30):** "You can fix the small things already" — a
jumper takes the larger ice and wind factor of the spans at its two
ends (conservative); the structure bodies keep the weather case
(NOT ON THE SAFE SIDE where a factor is above 1, said); at calculation
level 3 and 4 the spans are counted along the route, through the strain
structures.
> **Decision (2026-10-19):** All three, each in its respective design-code
> plugin. The core gets a **broken-wire case** type (the section solved
> with the wire gone) for the plugins to use: approved.
> **Decision (2026-10-25):** The broken wire given per span and set in a load
> case (or every span in turn, the worst kept).

### O11. Validation report
Phase 1 validation against published examples (CIGRE TB 324, textbooks)
is started (2026-10-20, built, in active development (not approved yet)):
31 textbook cases with hand derivations and an independent reference
script, and the 16 TB 324 examples whose inputs are complete
([Textbook and published cases](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/validation/textbook.md), which also
says which examples were left out and why). The cases found that a
heated span weighed more than its wire (the finite elements by
\( e^{\alpha\Delta t} - 1 \), the closed forms with every lengthening);
corrected 2026-10-21 by decision: every calculation keeps the
wire's weight (`tbheat-001…003`; [Decision log](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md)).
Also 2026-10-21 (decisions; built, in active development (not
approved yet)): the weight is the data sheet's at its reference
temperature (20 °C unless the wire type gives one), taken at the stringing
temperature (`tbwref-001…002`), and the finite elements carry the ice and
wind per metre of the stretched conductor (`tbice-001`), with an option
per unstretched metre as other programs (`tbice-002`, a Simplification).
A full validation report is
a goal for 1.0; the non-linear (stress-strain and creep) examples need
published curves (no tables typed from memory).
> **Decision (2026-10-19):** Later: when reference data is available,
> it will be said.

### O17. A database as the model's backbone — the country server
In a standalone server mode, the project's model kept in a database
(instead of the project file) through a connection the server holds, so
that other software can read and write the line and OpenOHL fits into a
larger ecosystem (asset management, GIS, planning tools). Stronger
version validation goes with it: every change checked against the
revision it was made from, the model's schema version checked at each
connection, and writes from outside validated as the session's commands
are. Since 2026-11-18 this is the country server below (PostgreSQL, the
server the only writer, the session over a store).
> **Decision (2026-10-25):** Not now, but in the roadmap: a connection to a
> database as the backbone of the model in a standalone server mode, to
> connect it to existing software and integrate it into a bigger
> ecosystem; it will also need stronger version validation.

**The country server** (plan of 2026-11-16; decided: a whole country in a
database, not all in memory, the user picking the routes they work on and
the rest loaded near them, the computations on those routes, an admin
deciding what each user may see; [ADR-0013](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/adr/0013-country-server.md)).
The plan's 15 questions answered as recommended on 2026-11-16 ("Just
reduce the synthetic test otherwise ok for the plan": PostgreSQL; a line
of the network is what a project is today; ids unique, clashes renamed
with the line's code; default deny with see-grants; a hidden neighbour
computed on the server and reported without its details; shared towers
checked under each line's cases, the worst kept; fields pulling in lines
within 500 m; plugin checks declaring an optional reach; PostGIS;
offline working sets without reservations at first; library requests as
pending drafts; the import keeping the current state; the server's
project lines called branches; Compose and OIDC, the operator's IT
deciding). Started 2026-11-18 (decided: rights and roles "applied to almost
every element and library"; the single-user model saved in today's
format; every model and element of a server in PostgreSQL, each model
exported on its own as a project file). Sizes: S about a session, M two
or three, L four or more. The phases, in order:
- [x] 0 Decisions: ADR-0013, its amendments, the database's tables drafted
  (2026-11-18).
- [x] 1 A synthetic country of the size in mind (12 000 pylons, 2.5
  systems a pylon), deterministic, and today's baseline: open 25 s, an
  edit about 32 s (2026-11-18).
- [x] 2 The store interface under the session (SQLite), files unchanged
  (2026-11-18). Left: the point-cloud and background stores still open
  the file themselves.
- [x] 3 Commands applied in place and validated locally (what a command
  touches and what refers to it): an edit 30–60 s → 2–4 ms on the
  synthetic country, open 25 → 1.8 s; a part of a line in a file of its
  own (2026-11-18).
- [x] 4 The PostgreSQL store (`ohl-store-pg`), the same store tests on
  both stores, `ohl network import` (ids renamed with the line's code,
  twin towers listed) and `ohl network export` of one model as a project
  file (2026-11-19). Decided 2026-11-19: one model is one store, branches
  per model until phase 11; the objects' JSON kept as text, not jsonb;
  twin towers listed within 0.5 m with the same type, their height and
  orientation differences shown, never used to hide a pair, the admin
  deciding; the import makes the "imported from FILE" revision by
  default, `--no-revision` to leave it out (built); renamed ids nested
  accepted, never the same code twice; `tools/check.sh` requires the
  PostgreSQL tests on this machine (`OHL_REQUIRE_PG_TESTS=1`; the CI stays
  manual and skips them); `ohl network init --name`. To build of these:
  the twins' differences shown, the check script's requirement, `ohl
  network init`.
- [x] 5 The server on the database (`ohl network serve`): every model in
  memory, each command one transaction, the stream by interest (models,
  routes, tiles) with heartbeats and catch-up, tile packages built by
  packager threads (each section solved alone, the same to the bit), the
  web client by tile, protocol 3 (alpha clients refused); every memory
  and latency target met on the synthetic country (2026-11-19). Decided
  2026-11-19: the context case solved ahead when the server is idle (in
  phase 6, low priority, its memory bounded); catch-up positions for
  changes without a log entry: fine; tiles of level 2 (1 024 m) and a
  context case of 15 °C still air as a network setting, the context wires
  labelled a drawing — never a result, never used by a check; one model
  per line stays the recommendation, and the packager's copy of a whole
  line goes with phase 6 and O42's in-place work; default deny: only
  users an admin added may join a network, even as viewers (today a
  newcomer is a viewer of everything until phase 7).
- [x] 6 The client's working set and context (L): the working set picked
  as whole routes (a list or the map), a part of a route by station range
  or from one structure to another, or an area drawn on the map — always
  snapped out to whole tension sections, shown before it is confirmed,
  saved by name (decided 2026-11-16); context tiles around the camera,
  read-only (LRU); a partial replica fed by the stream (a route newly
  added caught up); "add this route to my working set"; the desktop's
  single file unchanged. With it: the idle solve of the context case, no
  whole-line copy in the packager. **Built 2026-11-19, in active
  development, not approved yet** ([user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/working-set.md),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-19-country-server-phase-6),
  [measured](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#synthetic-country-phase-6-working-sets-and-context-2026-11-19)):
  File › Join a network (picks shown as the server snaps them, saved by
  name, network schema 3); the replica a project file of today's format
  holding the working set and, read-only, what its sections' solves read
  (they solve as on the whole line, tested), fed by rows (what changed,
  came, went; joining again: only what differs, by a hash of each
  object); File › Working set (a route of the same line added, caught
  up); context tiles 5 × 5 around the camera, 64 MB, drawn grey, a
  drawing; the idle solve (the synthetic country's 26 543 tiles in 60 s,
  78 MB of shapes); each tile's part of a line for the packager instead of
  a copy of the whole line. On the synthetic country: a third of a route
  loaded in 0.08 s (1.8 MB), a move's rows in the replica p95 24 ms,
  joining again after 20 moves 0.35 s. Decided as conservative (the
  open questions below): other sections on its structures come as
  context, not as members; a working set is on one line; a 64-bit hash
  per object; protocol 3 with messages added. Left: checks on a working
  set pull no neighbours in (phase 10); the extent worked out per change
  costs the model's size (an index by route next; matters for a country
  as one model).
  **Decision (2026-11-19):** "Okay go with recommendations" ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-19-decided-22-recommendations-approved)):
  other sections on a working set's structures are read-only context
  (E17); one line per working set until phase 11 (E18); the 64-bit FNV
  hash for joining again, for now (E19); protocol 3 (E20); 5 × 5 context
  tiles and a 64 MB cache, a setting later (E21); **a replica's import
  entry written with an empty command**, as the network's import (E22) —
  built the same day, in active development, not approved yet: the whole
  route's replica on the synthetic country 3.48 → 1.98 MB (the line's own
  copy 2.6 MB).
- [x] 7 Rights and roles (M): roles as named permission sets (shipped:
  viewer, designer, checker, library maintainer, line admin, network
  admin; permissions see, edit, create, delete, review, export, lock,
  request, manage rights), assignments of a user or group, a role and a
  scope (the network, a region, a line, a route or part of one, an object
  kind, an object, a library, a library file, an entry), default deny, an
  explicit deny set by network admins only, one function for the commands
  and the server's outgoing filter (the tile packages' rights class),
  "see as user", the audit; property tests that no message holds a hidden
  id or coordinate. **Built 2026-11-20, in active development, not
  approved yet** ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-country-server-phase-7),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/server.md#a-networks-server-in-active-development),
  [measured](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#synthetic-country-phase-7-rights-and-roles-2026-11-20)):
  the one function `ohl_session::rights` (a scope a conjunction of
  constraints; the union of grants, see needed, a deny wins whatever the
  order); every server operation with a rule (an exhaustive match) and
  every object a command changed decided as it was and as it is, in the
  same unit of work (refused: nothing kept); everything the server sends
  filtered by the same function — lines and routes listed, tile packages
  per rights class (the exact set hidden in a tile), changes ("read these
  tiles again" for who may not see all of one), catch-ups, working sets
  and their rows, route details, error messages, the users' presence and
  locks; only the network's users join, with their personal invitations;
  rights changed by `ohl network rights …` (network schema 4), audited,
  taken by the running server before its next job, a client whose
  rights changed let go; "see as user" for who manages rights (both
  users' rights). Decided as conservative (the open questions below):
  a region grants what lies inside it and denies what it touches; a
  grant on a route, region or object lets see its lines' settings and
  library files; the line as a whole needs a scope of the whole line;
  branches, commits and tags need edit on the whole line; a part of a
  route's grant does not make new objects; an export needs export on the
  whole line; users, groups and roles by network admins only. Measured
  on the synthetic country with 204 users and 1 297 assignments: a
  command's rights decided p95 23 µs, a tile's rights class p50 28–39 µs
  and its package filtered p50 0.18 ms (once, then kept), a move applied
  and broadcast p95 9.8 ms (phase 5: 10.3 ms), the start 2.5 → 2.8 s.
  > **Decision (2026-11-20):** as recommended — ("Go ahead with
  > recommendations"; [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-decided-country-server-phases-7-10-11-and-12--recommendations-approved); questions 1 and 2 built with phase 11
  > as recommended; the recommendation after the
  > arrow) 1. A designer of a part of a route making new objects in it?
  > → yes, with phase 11; a whole route until then. 2. Branches, commits
  > and tags need edit on the whole line until phase 11? → yes. 3. Users,
  > groups and memberships by network admins only? → yes, as built.
  > 4. Export only of the whole line? → yes; parts as offline working
  > sets (phase 12). 5. A client let go when its rights change? → yes, as
  > built. 6. Presence and locks hidden from who does not see everything?
  > → now; filtered per object with OHL-Server stage B. 7. A project's
  > edit grants turned into assignments at import? → yes (later), both
  > checked until then. 8. "See as user" for whoever manages rights,
  > within what both see? → yes.
- [x] 8 Towers shared by several routes: a change that breaks another
  line's connection refused, naming it; a change that only moves it
  allowed, its results marked stale and its owners told; protected lines
  refused pending their owners' review; a merge breaking a connection is
  a conflict; OHL-Design's editable routes, notices and stale marks
  (2026-11-18).
- [x] 9 Country libraries (L): kinds locked for the whole server, their
  maintainers, requests for additions (may be refused; a pending draft
  usable in the requester's own branch, blocking review and merge),
  releases, pins (built lines pinned, designs in progress following the
  latest), *Update library pins*, withdrawn entries, a use index, the
  import's mapping of today's per-project libraries. **Built 2026-11-20,
  in active development, not approved yet**
  ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-country-server-phase-9),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/server.md#country-libraries-phase-9-in-active-development),
  [measured](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#synthetic-country-phase-9-country-libraries-2026-11-20)):
  each kind kept once for the network (its files as they are now,
  releases kept as blobs once), a line holding the files of the release
  it is pinned to as its own library files (the engine and the `.ohl`
  format unchanged; an export stands alone, `network.library_pins` and
  `network.library_withdrawn` in its meta); kinds or files locked (a
  line's own file of a locked kind refused by the server; unlocking by
  network admins; an emergency change by a network admin, audited);
  maintainers as assignments (*review* and *lock* on the kind); requests
  granted or refused by a maintainer other than the requester, seen only
  by the requester and the maintainers (a draft only by its writer, the
  line hidden from a maintainer who may not see it); a pending draft a
  file `request-N.ext` in its requester's own branch only, blocking its
  review and merge into main until granted or taken out; releases that
  change no line; *Update library pins* (`ohl network library
  update-pins`, the server's `UpdateLibraryPins`) as one logged command,
  the routes using a changed entry marked out of date, a built line moved
  only by whoever reviews it; withdrawn entries kept by the lines using
  them, never newly used; a use index kept with every command and read
  through the rights (no hidden entry or line); the import mapping each
  entry (the same, added to a kind not locked, or asked for — never
  replaced); network schema 5; `ohl network library …`. Measured on the
  synthetic country: Update library pins of its 147 lines 3.3 s (per line
  p50 21 ms), the use index of the wire every span uses 0.31 s (a
  route's viewer 39 ms), moves and working sets as fast as with phase 7's
  code (a move p50 9.1–9.7 ms against 9.1–9.8 ms). Left: Update library pins in
  OHL-Design, notices when a release makes a line behind, the
  engineering impact before a pin moves, a line's file filtered per
  entry, branches' use index (phase 11), OHL-Server's Libraries page
  (stage D).
  > **Decision (2026-11-20):** as recommended — ("go ahead with
  > recommendations"; [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-decided-country-server-phase-9s-10-recommendations-approved);
  > question 9 and the branches' use index built with phase 11; the recommendation after the
  > arrow) 1. A release moves no line; designs in progress follow by
  > `update-pins --following`, shown behind? → yes, as built. 2. Unlocking
  > by network admins only? → yes. 3. A grant by a maintainer other than
  > the requester? → yes. 4. A draft "replaced" = taken out of the branch;
  > a withdrawn request's draft still blocks? → yes. 5. A built line's
  > pins moved by whoever reviews the whole line (no review flow of its
  > own yet)? → yes for now; a library review with OHL-Server stage D.
  > 6. Update library pins not undone by Undo (updated back to the
  > release before)? → yes. 7. A withdrawn entry stays in releases, never
  > newly used; results using it marked "not on the safe side" later? →
  > yes, the marks with the app's library notices. 8. The import adds new
  > entries of unlocked kinds, asks for the rest, keeps the model's own
  > files until Update library pins? → yes. 9. A draft only in the
  > requester's own branch? → yes; a team's branch with phase 11. 10. A
  > line's library file sent whole to whoever sees it (an entry's deny
  > holds on the network's library)? → filter per entry with OHL-Server
  > stage D; deny the file until then.
- [x] 10 Scoped computations (L; an engine change and an optional plugin
  interface step, approved 2026-11-20: "You can go ahead with
  recommendations and the changes to pull nearby lines"): each check's
  own reach, neighbours pulled in, other lines' wires as targets,
  structure loads with other lines' sections, hidden neighbours computed
  on the server, results saying what was pulled in and marked stale when
  it changes. **Built 2026-11-20, in active development, not approved
  yet** ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-country-server-phase-10),
  [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/scoped-checks.md),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/server.md#checks-with-their-neighbours-phase-10-in-active-development),
  [measured](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#synthetic-country-phase-10-scoped-computations-2026-11-20)):
  `ohl_scope` (each check's reach; the candidates by a bound of each
  span's wire before it is solved; clearances between wires with this
  line's and other lines' wires as targets, crossings among them; the
  field with the lines within 500 m, added by size, what lies beyond
  said NOT ON THE SAFE SIDE; the loads on shared towers — twins — under
  each line's cases, the worst kept); the network's server computes them
  on what it holds (each part as solving it alone reads it, never a whole
  line), a hidden neighbour computed too and only counted (never named
  nor placed), every result listing what it pulled in and watched — told
  stale once, OHL-Design marking the working set's routes out of date
  (phase 8's marks); a check run on the replica alone says NOT ALL
  CHECKED where its reach needs more; plugins' optional `[reach]` (none:
  the whole line and every line within 2 km). Proven on the synthetic
  country: scoped clearances equal to the whole network's to the bit (the
  same pairs, distances, violations), shared towers' loads to the bit;
  the property that no message holds a hidden id or place extended to
  checks. Measured on
  the synthetic country: a whole route's clearances 9.6 s, its field
  8.4 s, a shared tower's loads 0.39 s; moves, joining again and replica
  loads as fast as with main's code.
  Left: OHL-Design's windows asking the network for these checks; a
  worker of their own (today on the authority between commands); the
  ground and points on the network; rules across weather cases; the
  field's left-out part bounded; shared towers at level 3/4.
  > **Decision (2026-11-20):** as recommended — ("Go ahead with
  > recommendations"; [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-decided-country-server-phases-7-10-11-and-12--recommendations-approved); question 1 built with phase 13: the
  > checks' worker thread; the recommendation after the
  > arrow) 1. Checks computed on the authority between commands (a long
  > check holds the edits)? → a worker thread of their own next. 2. The
  > field's wires beyond 500 m left out, said NOT ON THE SAFE SIDE? →
  > keep, add a bound of what is left out later. 3. A wire at most 1.5
  > times its ends' distance for the candidates (checked on what is
  > solved)? → yes. 4. Several lines' sections at one point added, their
  > strings counted again; other lines' sections in every case the twin
  > takes? → yes. 5. A plugin without `[reach]`: the whole line and every
  > line within 2 km? → yes. 6. A result stale when anything changes in
  > its reach's tiles (more often than needed)? → yes. 7. A hidden
  > neighbour's distance said ("within X m")? → yes, as the plan's answer.
- [x] 11 Version control at scale (M–L): trees split, branches over
  working sets, merges at shared towers. **Built 2026-11-20, in active
  development, not approved yet**
  ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-country-server-phase-11),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/server.md#branches-over-a-working-set-phase-11-in-active-development),
  [measured](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#synthetic-country-phase-11-version-control-at-scale-2026-11-20)):
  **split trees** on a network's models (a trie of the objects by the
  hash of their kind and id, 64 objects a leaf, the library files in the
  root; the desktop's project file keeps flat trees, both read
  everywhere): a commit hashes and writes what changed since the line's
  last tree, a diff or a merge reads the nodes and objects that differ,
  ahead/behind and merge bases exact as before; **merges from what
  differs**, validated as a command is (locally), library files' merges
  the whole way; **branches over a working set** (`CreateWorkingSetBranch`:
  its routes, its maker, a team), only changes stored, the rules of
  shared towers on every command with its routes, its stale marks written
  when it reaches main; **merges at shared towers**: a broken connection
  a conflict, named; a move marking the other routes stale and their
  connected owners told; a protected main waiting for a review. With the
  open questions left for phase 11: a commit needs edit only on what
  it records, a branch over a working set its routes, its work its maker
  and team, its merge into main what it changes there (tags and
  whole-line branches the line whole, as before); a part's designer makes
  new objects inside the part; a draft usable in a team's branch; the
  branches' use index (only their changes). Network schema unchanged (5).
  Measured on the synthetic country as one model (108 785 objects): a
  commit of one changed route 6.7 s → 0.10 s, its status 1.4 → 0.11 s, a
  branch's diff 134 → 10 ms, its merge 33.8 → 0.12 s, a merge at a shared
  tower 10.7 → 0.08 s (flat trees, as phase 9's code writes them, against
  split ones); moves, replicas, joining again and Update library pins as
  with phase 9's code.
  Left: a branch's line in memory is a whole line (its JSON shared:
  a branch the size of its working set with phase 12); reverts and
  rollbacks read whole states; history, diffs and reviews served to a
  network's clients and OHL-Design's window for these branches. Its two
  open items **done with phase 12** (2026-11-20): the rules of shared
  towers on edits made directly on a network's main line, and a
  branch's base read along what differs (opening the country as one
  model with branches 20.8 → 4.7 s).
  > **Decision (2026-11-20):** as recommended — ("Go ahead with
  > recommendations"; [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-decided-country-server-phases-7-10-11-and-12--recommendations-approved); the recommendation after the
  > arrow) 1. Split trees only on a network, the project file keeping flat
  > ones? → yes, as built. 2. A model exported keeps its split trees
  > (readable by this build on), or is flattened (new revision ids, the
  > bundle round trip lost)? → keep them, as built. 3. Tags, whole-line
  > branches, rollbacks and reviews' merges still need the whole line? →
  > yes for now. 4. A commit decided object by object (it records others'
  > uncommitted work only if its user may edit it all)? → yes, as built.
  > 5. A branch's stale marks written when it reaches main? → yes, as
  > built. 6. A merge into a protected main moving another route's tower
  > waits for a review, even by a line admin? → yes, as built (phase 8's
  > rule). 7. A team named by users and groups, a draft's requester named
  > in it? → yes, as built. 8. Merges changing library files the whole
  > way? → yes, until library files merge entry by entry on the trees.
- [x] 12 The offline working set (M): exported with read-only
  neighbours, back as a bundle. **Built 2026-11-20, in active
  development, not approved yet**
  ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-country-server-phase-12),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/server.md#offline-working-sets-phase-12-in-active-development),
  [commands](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/network-commands.md#offline-working-sets-phase-12),
  [measured](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#synthetic-country-phase-12-the-offline-working-set-2026-11-20)):
  `ohl network export-working-set` (the server's `export_working_set`)
  writes a working set as a project file of today's format — the working
  set editable, its context and the line's own neighbours within the
  checks' reach read-only, other lines' neighbours (what solving their
  sections there reads, with their wire and case files) in
  `network.neighbours` — filtered by the rights (the working set seen
  whole, export on each of its objects; what its user may not see left
  out and counted, never written), its base the main revision (the main
  line's changes recorded first by phase 11's rule), the export recorded
  (`offline_export`, network schema 6: its tree's hashes, no object
  copied) and audited, no reservation; `ohl network check-offline` runs
  the scoped checks on the file with the server's own code (the same
  report, tested to the bit, or NOT ALL CHECKED where the file cannot
  give it); `ohl network offline-bundle` makes a bundle of only the
  changes; `ohl network import-bundle` (the server's `import_bundle`)
  verifies it against the recorded export and applies it on a new branch
  over the working set made from the export's base — never on main — as
  one command decided by the user's current rights and the rules of
  shared towers, then committed; conflicts with main listed, never
  settled; read-only neighbours, library files, a bundle changed by hand,
  of an unknown base, another user's or brought back twice refused,
  nothing kept. With it, **phase 11's two open items done**: the rules of
  shared towers on commands made directly on a network's main line (the
  routes its user may edit something on, narrowed to the working set its
  connection follows; the same code path as a branch), and a branch's
  base read along what differs from the main line (opening a model with
  branches, a line made from a revision). Measured on the synthetic
  country: a whole route exported in 0.25 s (7.7 MB, 15 other lines near), bundles of 20 / 500 changes brought back in 0.29 / 0.66 s, the country as one model opened with its branches 20.8 → 4.7 s; moves, replicas, joining again and the start as with main's code.
  Left: ~~OHL-Design's Offline copy menu for a network~~ (built
  2026-11-21, phase 16); the export on a thread of its own (built with
  phase 14); ~~OHL-Design's
  check windows using a file's neighbours~~ (built 2026-11-23, below);
  ~~a revision of main's changes made by the server so any designer can
  export~~ (built 2026-11-23, below).
  > **Decision (2026-11-20):** as recommended — ("Go ahead with
  > recommendations"; [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-decided-country-server-phases-7-10-11-and-12--recommendations-approved); question 6, the export on a thread of
  > its own, still to build: see phase 13; the recommendation after the
  > arrow) 1. Edits directly on main: a user's routes those they may edit
  > something on, narrowed to their connection's working set; who may
  > edit every route and follows none as before? → yes, as built.
  > 2. An export records main's unrecorded changes first, only by who
  > may edit them all? → yes for now; a server-made revision next.
  > 3. Export on each object of the working set, see on its context and
  > neighbours? → yes. 4. The line's own neighbours all left out when one
  > is hidden? → yes for now; section by section later. 5. The area the
  > working set's bounds grown by the reach (500 m) and three span
  > margins? → yes; a corridor if files grow too big. 6. The export on the
  > authority between commands? → a thread of its own next. 7. A bundle
  > one command on a new branch, the offline revisions not kept? → yes.
  > 8. A bundle twice refused, another of the same export allowed? → yes.
  > 9. Library files and settings not changed offline? → yes.
- [x] 13 Security, deployment, backups (M): a security review of the
  network server (the interest pace, tile limits, queues), Compose files,
  OIDC sign-in, a restore drill, migrations refused without a recent
  backup, TLS to a database on another host. **Built 2026-11-20, in
  active development, not approved yet**
  ([the review](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/server-security-review.md),
  [decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-country-server-phase-13),
  [deployment](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/server-deployment.md),
  [commands](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/network-commands.md#operations-phase-13),
  [measured](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#synthetic-country-phase-13-security-backups-and-the-checks-worker-2026-11-20)):
  **the review**, 15 findings each fixed and tested or accepted with its
  reason — checks, exports and bundles queued behind the commands (one
  per user, four in all), a check's reach bounded (10 km, a field 2 km),
  new tiles per client and second bounded (64, 1 024 being made), lists
  bounded, large messages within one 256 MB budget (a browser's 8 MB),
  IPv6 limits by /64, no client words in paths, no secret in logs or
  command lines; **invitations** reissued per user (older ones refused,
  the user let go) and with an optional end (`--invite-days`);
  **OIDC sign-in** as an option (`jsonwebtoken`, `ureq`; signature,
  issuer, audience, times; keys fetched and kept; subjects mapped to
  users by network admins); **backups** (`ohl network backup`: `pg_dump`
  in an exported snapshot, a manifest with each model's hash) and
  **restores** into an empty database with **the restore drill** (every
  model compared); **migrations refused** without a backup newer than
  `backup_max_age_hours` (24) unless `--i-have-a-backup` (audited);
  **TLS** to a database on another host (`sslmode`, `sslrootcert`; refused
  without unless `sslmode=disable`); **Compose** files (PostgreSQL with
  PostGIS and a role without superuser, the server, a backup job,
  healthchecks, fake example secrets); network schema 7. With it, the
  the approval of 2026-11-20: **the checks' worker thread** (phase
  10's question 1) — a check computed from a snapshot on a thread of its
  own, its report the same as on the authority, a change landing
  meanwhile marking it stale.
  Measured on the synthetic country: main's code against phase 13's on fresh databases of the 147 lines (a shared machine, the quietest rounds): a move applied and broadcast p50 9.2 → 8.4 ms (a route's designer 9.5 → 8.9 ms), a replica loaded 0.076 / 0.130 → 0.074 / 0.120 s, joining again after 20 moves 358 → 355 ms, the start 3.0 → 2.8 s; a backup of the 147 lines 7.0–10.6 s (13.6 MB), a restore with its drill 13.8–14.1 s; **a move while a whole route's clearances run (12 s): on the authority the first waited 12.08 s, on the worker p50 9.6 ms, p95 27.8 ms (836 moves meanwhile)**.
  Left: the offline export on a thread of its own (phase 12's question
  6, approved; built with phase 14); ~~OHL-Design's sign-in window~~
  (built 2026-11-20, below); ~~the web client's sign-in window~~ (built
  2026-11-21, phase 16); a role per
  task in the database; WAL archiving driven by `ohl`; OHL-Server's
  Operations page (stage F).
  > **Open questions** (asked 2026-11-20; the recommendation after the
  > arrow) 1. Long work queued behind the commands, one per user, four
  > in all? → yes, as built. 2. A check reads at most 10 km around its
  > working set, a field 2 km? → yes. 3. 64 new tiles a second per client,
  > 1 024 being made at once? → yes, settings of the server. 4. Invitations
  > reissued per user and with an optional end, the old ones valid until
  > reissued? → yes; an end of 90 days by default once OHL-Design shows an
  > expired invitation. 5. OIDC subjects mapped by network admins, no
  > automatic accounts? → yes; from a group claim later if wanted.
  > 6. Backups by `pg_dump` with a restore drill, WAL archiving the IT
  > department's? → yes. 7. A migration refused without a backup newer
  > than 24 h, the override audited? → yes. 8. A remote database refused
  > without TLS unless `sslmode=disable`? → yes. 9. Compose with a role
  > without superuser, the image on PostgreSQL's? → yes; a slimmer image
  > later. 10. The checks' worker from a snapshot of the lines within
  > 10 km? → yes; the export next.
- [x] 14 Scale validation (S): the synthetic country measured end to end;
  a real line's import measured locally only. **Built 2026-11-20, in
  active development, not approved yet**
  ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-country-server-phase-14),
  [measured](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#synthetic-country-phase-14-scale-validation-and-the-exports-thread-2026-11-20),
  [commands](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/network-commands.md#measurements-each-but-bench-scoped-edits-the-network-use-a-database-made-for-it)):
  `ohl network bench-scale` (80 clients joining at once, 40 editors
  moving at once while checks and exports are asked) and `bench-offline
  --during-reach`; with it **the offline export on a thread of its own**
  (phase 12's question 6, approved): decided on the authority (rights,
  base, neighbours, replica in one moment), written on the exports'
  thread, recorded and answered on the authority; a change landing while
  it is written marks it stale (`changed_meanwhile`, `stale`) instead of
  being replayed; the same file either way (tested). Found and fixed
  while measuring: **long work starved** behind forty editors (it now
  starts after 2 s, at most once every 2 s) and **a big model's first
  revision** (more than 7 minutes → 25 s: the version store's statistics
  read again during it), and **a line's library import** reading every
  file of a kind again for each entry (about a sixth of the time on a
  real line measured locally). Measured on the synthetic country: a move while
  a whole route is exported with 10 km on the country as one model 1.40 s
  (on the authority) → p50 6.7 ms, at most 714 ms (on the thread);
  checks and exports asked while 40 users edit started after 60 s → p50
  6.0 s; 80 joins at once p50 3.8 s to the whole first view; about 200
  moves a second through the authority; 1.31 GB idle, 2.29 GB with 85
  clients working; a backup 6.2–7.2 s, a restore with its drill
  8.4–10.0 s; moves, replicas and the start as with main's code. The
  real line's import measured locally (results private).
  Left: ~~the export's decision on a big model (0.7 s on the country as
  one model: its extents over the whole model) and a bundle brought back
  there (10 s) still on the authority~~ (built 2026-11-20, below); the
  real country's lines on a server of their own.
  > **Open questions** (asked 2026-11-20; the recommendation after the arrow)
  > 1. An export decided on the authority and written on a thread of its
  > own; a change landing meanwhile marks it stale instead of being
  > replayed into the file? → yes, as built (a replay would make the file
  > differ from the base its record names).
  > 2. A user whose rights change while their export is written gets
  > nothing (asks again)? → yes, as built.
  > 3. Long work that has waited 2 s behind commands that keep coming
  > starts anyway, at most once every 2 s (a pause of up to its snapshot or
  > decision for the editors)? → yes, as built; a setting of the server if
  > 2 s proves wrong in use.
  > 4. The version store's statistics read again during a large first
  > revision (ANALYZE after 2 000 blobs, then each doubling)? → yes, as
  > built; a store reading many blob hashes at once later.
  > 5. The export's decision on the country as one model (0.7 s) and a
  > bundle brought back there (10 s) still on the authority? → for now;
  > next an index by place in the session (the extents) and the bundle on
  > the exports' thread.
  > 6. Forty editors moving without a pause is the saturation measured
  > (about 200 moves a second); is that enough for the country? → yes for
  > now (a working day's edits are far fewer); measure again with the real
  > country's lines once they are imported on a server of their own.
- [x] 15 The rest of the exports' thread and the sign-in window (S):
  phase 14's "left" and phase 13's OHL-Design sign-in window. **Built
  2026-11-20, in active development, not approved yet**
  ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-20-country-server-the-rest-of-the-exports-thread-and-the-sign-in-window),
  [measured](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#synthetic-country-the-rest-of-the-exports-thread-2026-11-20),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/sign-in.md)):
  **an index by place in the session** (each structure's routes, the
  structures by cell, the longest span: an extent looks at its
  candidates only, each tested as before — the same extent, tested
  against the whole scan); **a bundle's branch made ready on the
  exports' thread** (decided and applied on the authority; changes of
  main meanwhile its conflicts, rights changed meanwhile nothing
  applied; the same report and branch as on the authority, tested);
  **a network's database keeps the main lines' spatial index only**
  (writing a whole model's for each new branch was most of a bundle);
  **OHL-Design's Sign in to a network window** (the invitation's end
  said, reissued and expired invitations explained, "Sign in with your
  organisation" when the server offers it: the code flow with PKCE and a
  loopback redirect, no password in OHL-Design, tokens in memory only;
  tested against a fake provider on the loopback); **personal
  invitations 90 days by default** (phase 13's question 4). Measured on
  the country as one model: an export's decision 0.79 → 0.31 s (a move
  during the export at most 804 → 314 ms); a bundle of 20 changes 22.8 s
  on the authority (10.7 s on a quieter round) → 2.4 s asked → answered,
  the authority held about 0.1 s for its decision and 0.1–0.3 s for its
  final apply (a move meanwhile p50 6.8 ms, at most 243 ms); moves,
  joins, memory and the start as with main's code.
  Left: ~~the web client's sign-in~~, ~~a clean-up of the branches'
  spatial rows written before~~, ~~OHL-Design's Offline copy menu for a
  network~~ (all built 2026-11-21, phase 16).
  > **Open questions** (asked 2026-11-20; the recommendation after the arrow)
  > 1. An extent narrowed by an index by place, every candidate tested as
  > before (the same extent, tested)? → yes, as built.
  > 2. A network's database keeps only the main lines' spatial index (a
  > branch's in memory; rows of branches written before ignored)? → yes,
  > as built; a clean-up of the old rows with the next migration.
  > 3. A bundle decided and applied on the authority, its branch's line
  > made ready on the exports' thread; the final apply on the authority
  > (it changes the model, decided by the rights and lines as they are)?
  > → yes, as built.
  > 4. A change of main landing while a bundle is made ready: one of its
  > conflicts; rights changed meanwhile: nothing applied? → yes, as built.
  > 5. Personal invitations 90 days by default (`--invite-days 0`: until
  > reissued)? → yes, as built.
  > 6. The organisation's sign-in in the user's browser (code flow with
  > PKCE, a loopback redirect), tokens in memory only, renewed with the
  > refresh token; signing in again after OHL-Design restarts? → yes; an
  > OS keychain only if users ask for it.
  > 7. The sign-in question answered without a new protocol number (a
  > server of before answers nothing: invitations only)? → yes.
  > 8. The web client's sign-in → build it next, with the provider's
  > origin added to the page's `connect-src`.
- [x] 16 The web viewer's sign-in, the Offline working set window, schema
  8 (S): phase 15's "left" and its questions 2 and 8, phase 12's "left".
  **Built 2026-11-21, in active development, not approved yet**
  ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-21-country-server-the-web-viewers-sign-in-the-offline-working-set-window-schema-8),
  [the window](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/offline-working-set.md),
  [the web viewer's sign-in](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/sign-in.md#in-the-web-viewer),
  [the security review](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/server-security-review.md#the-web-viewers-sign-in-2026-11-21)):
  **the web viewer's "Sign in with your organisation"** (the code flow
  with PKCE in the tab, `web/signin.js`; the page's own address the
  redirect; tokens in the page's memory only, the one-time values of a
  sign-in under way in the tab's session storage until it is back; the
  page's `connect-src` names the provider's origin, from the configured
  issuer only; the provider must allow the page's redirect and its
  origin on its discovery document and token endpoint — documented;
  tested against the fake provider on the loopback, the page's own script
  run in Node.js); **OHL-Design's Offline working set window**
  (Versions › Offline copy: export, check offline, make the bundle,
  bring back — the tool windows' rules, a stale export said in red with
  what changed meanwhile, what changed on the server said on bringing
  back; `ohl-server`'s new `offline-checks` feature, no PostgreSQL client
  in the desktop; tested against a local network's server, its pictures
  made from it as `USER=tester`); **network schema 8** (the branches' old
  rows of the spatial index deleted, a migration after a backup; tested on
  a database holding such rows). With it, O44 L9's loosened layout test
  made exact (each joint's value; the plate's 0.8° to the flange).
  Measured: a whole route's clearances checked offline in OHL-Design
  17.6 s on a synthetic country of 300 pylons (on a thread of its own:
  the window stays usable).
  Left: the web viewer's glue driven in a real browser against a real
  provider (its script tested in Node.js; the page checked to parse);
  ~~OHL-Design's check windows using an offline file's neighbours~~
  (built 2026-11-23, below); a server setting naming a token endpoint on
  another origin, if a real provider needs it.
  > **Open questions** (asked 2026-11-21; the recommendation after the arrow)
  > 1. The web viewer's tokens in the page's memory only, a reload signing
  > in again? → yes, as built (a session storage of tokens only if users
  > ask).
  > 2. The page's `connect-src` names the issuer's origin only; a provider
  > splitting its token endpoint onto another origin not reached from the
  > page? → yes, as built; a server setting naming that origin if a real
  > provider needs it.
  > 3. The desktop and the web viewer the same OIDC client (the audience),
  > both redirects registered with it? → yes, as built (one audience the
  > server checks).
  > 4. The Offline working set window under Versions › Offline copy, its
  > four steps in one window? → yes, as built.
  > 5. An export answered after its window stopped waiting writes no file
  > (the export stays recorded on the server)? → yes, as built; export
  > again.
  > 6. An existing file never replaced by an export or a bundle? → yes, as
  > built.
  > 7. `ohl-server`'s `offline-checks` feature, the desktop without a
  > PostgreSQL client? → yes, as built.
  > 8. Schema 8 deletes the old branch rows in the migration's own
  > transaction (no `VACUUM`: the database's administrators or autovacuum
  > give the space back)? → yes, as built.
- [x] Follow-up of 2026-11-21 (S): two server tests that failed under the
  full check's load (and passed alone) made certain; phase 14's second
  real line refused at import ("the project has no line") found and
  fixed. **Built 2026-11-21, in active development, not approved yet**
  ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-21-an-older-projects-lines-kept-as-differences-upgraded-on-their-whole-state)).
  **The exports' thread held
  at a gate in the tests** (`ExportGate`, tests only) instead of a fixed
  wait of 1.5 s: a move or a rights change made while an export is
  written or a bundle made ready came after it when the test's own steps
  (reading the model, a request) took longer than the wait — the export
  not stale, the bundle applied without its conflict (shown by taking
  the wait away: the same failure); now the work is decided, the change
  made, then the work let through. **The server tests' waits generous**
  (one constant, 120 s instead of 5–20 s; a wait ends as soon as its
  condition holds): the property of rights waited 10 s for a merge's
  answer, which took up to 7.3 s with the machine loaded (measured), more
  in the full check; a fixed 300 ms sleep in the sign-in test is a wait
  for the connection gone. What the tests check is unchanged.
  **An older project with project lines kept as differences opens**
  (and imports): the objects' upgrades run once when a project of before
  2026-11-15 opens (here: the load case sets read into structure groups)
  took each project line's rows for a whole line; a line kept as
  differences holds only what it changed, no settings row of its own, so
  the project was refused — in the network's import and in OHL-Design
  alike, a session bug, not the file's or the importer plugin's. Now such
  a line is upgraded on its whole state (its base revision with its rows
  laid over it) and what changes is written as its own rows; the
  upgrades are marked done once every line is (tested on an invented
  project of the same shape: refused before, open after). The real line
  refused in phase 14 now imports (measured locally only).
- [x] Follow-up of 2026-11-23 (S): phase 16's and phase 12's "left" —
  **OHL-Design's check windows with an offline file's neighbours**
  (decided 2026-11-23: "go ahead with the server too"). **Built
  2026-11-23, in active development, not approved yet**
  ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-23-country-server-the-check-windows-with-an-offline-files-neighbours),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/offline-working-set.md#checks-with-the-exports-neighbours)):
  on an offline working set's file, **the Clearances window's rules to
  other lines take the export's other lines** — those within the rules'
  reach solved in every position checked with their own lines' settings
  and wire libraries (the library built by the network's code) — and
  find the same pairs at the same distances as the network's own check
  on the file (tested against a local network's server, a synthetic
  country of 150 pylons with a tower shared by two lines); **never
  silently**: a block before Run and the report's lines say the export's
  date (and number), the lines read, those within reach, and that they
  **may be stale** — with what changed while the file was written when
  OHL-Design wrote it (the server's answer kept in the file as the
  application setting `app.offline_export`; the format unchanged);
  **NOT ALL CHECKED** in red for what the file cannot give (neighbours
  left out, a reach beyond the export, a neighbour not solved, case pairs
  to other lines), and **the verdict never *Every rule met* then** (also
  fixed for a joined working set's replica, where it was a note under a
  ✔). **Structure loads, the fields and plugins name the export's
  neighbours** (the shared towers, the lines within 500 m, those within a
  plugin's reach), NOT ALL CHECKED, pointing to the Offline working set
  window's checks; **found**: the field windows on a joined replica said
  nothing of the neighbours not pulled in — they now do. Measured on the
  synthetic country of 300 pylons (two runs, a shared machine): a
  route's clearances (one weather case, its rules to other lines and
  between its wires) 3.5–3.9 s on the file alone → 5.8–7.3 s with its 2
  neighbour lines (OHL-Design's window); the network's own check on the
  same file 5.2–5.6 s.
  Left: ~~the loads on shared towers~~ and ~~the magnetic field~~
  computed with the export's neighbours in the windows themselves (both
  built 2026-11-24, below); rules to other lines across weather cases.
  > **Open questions** (asked 2026-11-23; the recommendation after the arrow)
  > 1. Structure loads, the fields and plugins name the export's
  > neighbours (NOT ALL CHECKED) instead of adding them; the Offline
  > working set window adds them for the loads on shared towers and the
  > magnetic field? → yes for now; next, those two computed with them in
  > the windows themselves by the network's code.
  > 2. The server's answer on the export kept in the exported file as an
  > application setting (not in the line, its revisions or a bundle)? →
  > yes.
  > 3. The neighbours solved in the weather case and wind position of this
  > line's check, each with its own settings and wires? → yes, as the
  > network's checks.
  > 4. Rules to other lines across weather cases still not in the window,
  > NOT ALL CHECKED when the export's neighbours are there? → yes, until
  > the network's checks take case pairs.
  > 5. The verdict NOT ALL CHECKED whenever a reason holds, also on a
  > network's working set joined? → yes.
- [x] Follow-up of 2026-11-23, second (S): phase 12's last "left" — **a
  revision of main's changes made by the server so any designer can
  export** (phase 12's question 2, approved 2026-11-20: "a revision of
  main made by the server itself (audited) when someone exports, next").
  **Built 2026-11-23, in active development, not approved yet**
  ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-23-country-server-a-revision-of-main-made-by-the-server-so-any-designer-can-export)):
  main's unrecorded changes are recorded before an export as a revision
  by the network's server (`network:server`, a name no user can have),
  after the export's own rights checks, audited under the exporter's
  name (*server revision*), broadcast as any commit, on a protected main
  too (it moves nothing); before, the exporter recorded them and a
  route's designer was refused while others' changes were unrecorded.
  Tested on PostgreSQL: such a designer's export, refused before, goes
  out on the server's revision.
  > **Open questions** (asked 2026-11-23; the recommendation after the arrow)
  > 1. The server's revision also on a protected main (it records what
  > main holds; no review)? → yes: it changes nothing a review would
  > look at.
  > 2. Always the server's revision, even when the exporter could record
  > every change themselves? → yes: one author for main's bookkeeping,
  > the exporter named in the message and the audit.
  > 3. Its author `network:server` (not a user)? → yes.
- [x] Follow-up of 2026-11-24 (S): the first follow-up's "left" — **the
  Structure loads window computes an offline file's shared towers with
  the export's other lines** (decided 2026-11-23: "go ahead with the
  server too"). **Built 2026-11-24, in active development, not approved
  yet** ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-24-country-server-structure-loads-with-the-shared-towers-other-lines),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/structure-loads-window.md#shared-towers-offline-working-set)):
  each Run computes, beside the window's own loads, every tower of the
  working set shared with another line of the export with every line's
  sections on it, under each line's load cases, the worst kept — **the
  network's own check on the file**
  (`ohl_server::offline_checks::shared_tower_loads`, the same run as
  `check_offline`'s structure loads) — shown in the Results' **Shared
  towers** view (the export and lines read, that they may be stale, the
  verdict, the worst with its governing line and case, or one line's
  case); **tested** against a local network's server: the same points,
  governing cases and factored loads, to the bit, as the network's check
  on the same file (11 shared towers). **NOT ALL CHECKED** in red for a
  shared tower outside the working set, a line's sections or cases not
  read or not solved, a reach beyond the export, neighbours left out;
  the Usage view says the shared towers' usage is this line's loads
  alone. **Found**: the window's notes were all grey, NOT ALL CHECKED
  among them (now red). Measured on the synthetic country of 300 pylons
  (a heavily shared machine): the window's own loads (145 structures, 9
  load cases) 4.0 s; its 32 shared towers with the other lines 38–39 s
  beside them (in parallel: the run 39 s); the network's check on the
  same file 35–37 s (150 pylons, 11 shared towers: 15.1 s against
  15.0 s).
  Left: ~~the usage check of a shared tower on the combined loads~~
  (built 2026-11-25, below); ~~the magnetic field with the export's neighbours in its window~~
  (built 2026-11-24, below).
  > **Open questions** (asked 2026-11-24; the recommendation after the arrow)
  > 1. The shared towers in a view of their own (the Loads and Usage views
  > keep this line's own loads, the usage of the shared towers NOT ALL
  > CHECKED)? → yes for now; next, the usage check of a shared tower on
  > the combined loads.
  > 2. The shared towers computed with every Run, not on a button? → yes:
  > a run without them would be incomplete on such a file; a tick to
  > leave them out (said NOT ALL CHECKED) if they prove slow.
- [x] Follow-up of 2026-11-24, second (S): **the Magnetic field window
  adds an offline file's lines near** (the first follow-up's question 1,
  "next"). **Built 2026-11-24, in active development, not approved yet**
  ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-24-country-server-the-magnetic-field-with-an-offline-files-lines-near),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/magnetic-field.md#other-lines-on-an-offline-working-sets-file)):
  after this line's run, the export's other lines whose wires come within
  500 m of the sections whose spans the window computed, each solved in
  the run's case with its own settings and wires — **the network's own
  selection and sources** (`ohl_scope::fields::other_lines`, split out of
  the network's field check, reached through
  `ohl_server::offline_checks::field_neighbours`) — their field added by
  size at every profile point, given point and cut (*Other lines'
  current* for their circuits without one). **Tested** against a local
  network's server: per span the same highest field as the network's
  check on the same file, to the bit; the same sums. **NOT ALL CHECKED**
  (red) for a reach beyond the export, neighbours left out, a neighbour
  not solved, the volumes (this line's field alone); NOT ON THE SAFE SIDE
  for the wires beyond 500 m, a given point far from the spans, a circuit
  at 0 A. Measured on the synthetic country (a heavily shared machine):
  the working set's spans as the network computes them 6.0–6.8 s for this
  line + 3.7–7.7 s for the other lines, the network's check on the file
  10.0–11.7 s; the window with its defaults (profiles every 1 m)
  10.6–11.1 s alone → 17.0–20.0 s with the lines near. **Found**: the
  field windows drew their NOT ALL CHECKED notes faint since 2026-11-23
  (now red).
  **The electric field** (the third item of the night) — ~~not built~~
  built 2026-11-24 (the third follow-up, below). What it needed, as
  written then: an electric field in `ohl_scope` — the lines within reach
  solved **together** (one system of potential coefficients over every
  line's conductors and earth wires: a neighbour's conductors change this
  line's charges, and its earthed wires screen, so independently computed
  fields added by size are not a proven bound), the other lines' phase
  angles to this line's unknown — the worst over their relative angles,
  or a bound said; then the network's check, `check_offline` and the
  window on the same code, as the magnetic field now.
  Left: the volumes' surfaces with the other lines; ~~the electric field
  (above)~~ (built 2026-11-24, below); the given points' own reach.
  > **Open questions** (asked 2026-11-24; the recommendation after the arrow)
  > 1. The other lines taken within 500 m of the sections whose spans the
  > window computes (the network's selection)? → yes.
  > 2. The volumes' surfaces without the other lines (NOT ALL CHECKED)? →
  > yes for now; the surfaces from the summed field next.
  > 3. The other lines' current typed in the window, not kept with the
  > project? → yes for now.
  > 4. The electric field with other lines: solved together, the worst
  > over their relative phase angles (exact, costs a solve per angle
  > step), or each line alone added by size with a stated bound? → solved
  > together: the charges are linear in the voltages, so each line's
  > field part can be solved once and the worst over the relative angles
  > found from them without sampling (one other line: in closed form;
  > several: a bound from the same parts, said); the network's check first,
  > then the window as for the magnetic field. *(Built that way
  > 2026-11-24, the third follow-up below, awaiting a decision.)*
- [x] Follow-up of 2026-11-24, third (M): **the electric field with other
  lines, solved together** (the second follow-up's "left" and its open
  question 4; decided 2026-11-23: "go ahead with the server too"). **Built
  2026-11-24, in active development, not approved yet**
  ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-24-country-server-the-electric-field-with-other-lines-solved-together),
  [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/electric-field.md#other-lines-solved-together),
  [user guide](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/electric-field.md#other-lines-on-an-offline-working-sets-file)):
  1. **The network's check** (`ohl_scope::electric`, the scoped check
     `electric_field`, `ohl network check-offline --check electric`): the
     lines within the field distance (the magnetic field's selection,
     split out as `ohl_scope::fields::near_sections`) **solved together**
     — charge simulation (`ohl_electrical::joint`, new: every line's
     wires and earth wires cut into straight pieces of uniform charge,
     graded from 4 m near the profile to 60 m, *Pq = V* over the
     ground plane under each point, one LU on all cores per profile) —
     **by parts** (one line's phases of one frequency each, every other
     wire at zero), the worst over the unknown phase angles in closed
     form: Σ|E_k|² + 2 Σ_{k<l} |⟨E_k, E_l⟩|,
     **exact for one other line**, **an upper bound for more** (said in
     every result, with what the system took in); at each point the
     larger of this line alone in its own model and the lines together.
     **Tested**: two long parallel wires against the image method in 2D
     by hand (within 0.5 %), the worst against 3 600 sampled angles, the
     three-part bound; on the synthetic country every point at least this
     line alone. Measured: 0.4–7.2 s per working set of four sections
     (one to three profiles, 586–1 068 pieces).
  2. **OHL-Design's Electric field window on an offline file**: the same
     with the export's neighbours (`ohl_server::offline_checks::electric_neighbours`,
     the same `joint_lines` / `joint_at` at the window's profile points and
     given points, the window's voltages for this line); the notes say the
     export, the lines solved together, the method, that they may be
     stale, NOT ALL CHECKED (red) where incomplete (the cuts and volumes
     this line alone among them); the "NOT ON THE SAFE SIDE where they
     come near" note gone where they are computed. **Tested** against a
     local network's server: per span the network check's highest value
     (to the bit; this line and two other lines: three parts, the bound).
     Measured on the offline test's synthetic country (300 pylons, a
     heavily shared machine): the working set's spans as the network
     computes them 7.2–7.9 s for this line + 6.5–6.7 s for the other lines
     solved together, the network's check on the file 13.4–14.9 s; the
     window (plane ground, every 5 m) 8.8 s alone → 15.6 s with them (the
     window's default tiled floor every 1 m: over 300 s alone there); with
     another test suite on the machine (load ~96) 47 s and 89 s.
  Left: ~~the cuts and volumes with the other lines; the jumpers in the
  joint system; the Offline working set window's step 2 offering the
  electric field~~ (all three built 2026-11-25, below).
  > **Open questions** (asked 2026-11-24; the recommendation after the arrow)
  > 1. At each point the larger of this line alone (its own model) and
  > the lines solved together, rather than the joint value alone? → yes:
  > the two models differ (the joint one leaves the jumpers out, takes
  > every charge from the whole system), neither should lower the other.
  > 2. The joint system per profile reaching the field distance (500 m)
  > from the profile's middle, pieces graded 4–60 m? → yes: some 50 pieces
  > per wire and kilometre, seconds per working set; the reach a setting
  > of the check with the field distance.
  > 3. Three or more parts said "an upper bound" rather than searched for
  > the exact worst? → yes for now: the bound is never above the parts
  > added by size and needs no sampling; an exact search over two or more
  > angles later if the bound proves loose on real corridors.
  > 4. Other lines at their systems' highest operating voltage, else the
  > nominal (NOT ON THE SAFE SIDE, said)? → yes, as this line's.
- [x] Follow-up of 2026-11-25 (M): the 2026-11-24 follow-ups' "left" —
  **the usage of a shared tower on every line's loads; the electric
  field's cuts, volumes and jumpers with the other lines; step 2 offering
  the electric field** (decided 2026-11-23: "go ahead with the server
  too"). **Built 2026-11-25, in active development, not approved yet**
  ([decisions](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md#2026-11-25-country-server-the-usage-of-a-shared-tower-on-every-lines-loads-the-electric-fields-cuts-volumes-and-jumpers-with-the-other-lines),
  [theory: usage](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/scoped-checks.md#the-usage-of-a-shared-tower-on-every-lines-loads),
  [theory: cuts and volumes](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/electric-field.md#cuts-and-volumes-with-the-other-lines)):
  1. **The usage of a shared tower on every line's loads**: each case of
     a shared tower (a line's case, every line's loads on it) is one load
     case of the working set's structure (`ohl_scope::loads::combine`)
     checked by **the same structure check as the line's own loads**
     (`ohl_scope::loads::tower_usage` → `ohl_loads::capacity`). OHL-Design's
     Structure loads window checks them with its own types and lists them
     in the Usage view beside its own cases (*line L's case C, every line
     (shared towers)*): the governing usage the larger of the two (per
     member too: the largest member of either); the Shared towers view
     names each tower's governing usage. The network's check (server,
     `check_offline`, step 2) reads the line's structure libraries
     (`Neighbourhood::structure_checks`) and reports each tower's governing
     usage against 100 %. Broken wires in every span: every combination of
     one break per line for the finite-element and pole checks (at most
     256, more NOT ALL CHECKED), the envelopes added for the allowable
     loads; **the server runs no member-check plugin** (NOT ALL CHECKED
     there, checked in OHL-Design). **Found**: twins turned apart have
     their loads added in each one's own axes and by point label — now
     NOT ALL CHECKED above 0.5° (loads and usage). **Tested** on the
     synthetic country (150 pylons, every structure given an invented
     type with allowable loads): 4 shared towers, 72 cases of every line's
     loads — the allowable loads' usage equal by hand to the Shared towers
     view's summed points (largest 148 %); 36 of the line's own cases
     through the same path equal, to the bit, to the line's own check; the
     network's check on an offline file and the window say the same of
     the synthetic towers (no type: not checked, not red).
  2. **The electric field's cuts and volumes with the other lines**: a
     cut as a profile (its own system); a volume gets a second set of
     surfaces with every line solved together, drawn with its own (the
     larger of the two), its run cut into stretches of 53 m each with its
     own system (`ohl_scope::electric::JointAlong` on
     `ohl_electrical::joint::System`, a system solved once and asked at any
     point after; `joint::solve` unchanged to the bit, tested). **Tested**:
     a stretch's values equal a profile's centred there, to the bit;
     against a local network's server, every cut point at least alone and
     a second volume of every line near, said. Measured on the offline test's synthetic country (150 pylons, a shared machine): one span's volume (2 m steps, plane ground) 145 s alone → 155 s with the export's lines (6 systems of at most 739 pieces, 1.7 s of it the lines together); a cut in the same span 24 s alone, 22 s with them (the same within the machine's noise), the lines together adding up to 0.076 kV/m.
     The scoped check's electric field per span equal to the window's
     computation, to the bit (also after the timing fix, item 5).
  3. **The jumpers in the joint system**: each held at the voltage of the
     section ending where it starts (a bundle of that section's, the
     jumper's own conductor). **Tested** against the line alone in its own
     model on the synthetic line, 2 m under its jumper (three points):
     alone 8.8–11.2 kV/m (3.1–4.9 without its jumper); the joint system
     with the jumper 7.8–9.3 kV/m (at most 16 % below alone), without it
     2.5–4.6 kV/m (72 % below): the jumper's field is now in the system;
     the larger of the two models is kept, so the result there is the line
     alone's.
  4. **Step 2 offers the electric field** (distance, limit in kV/m; the
     loads check renamed *Loads and usage of shared towers*).
  5. **Found: a scoped check's result depended on the load** (the full
     check under a load average of ~115: the network's electric field on
     the offline file 0.74–1.45 kV/m on three spans against the window's
     1.16–2.03): the wire solver's 120 s time limit could stop a
     neighbour's section (said NOT ALL CHECKED, a lower value). Every
     section solve of a scoped check now has the iteration limit and no
     clock (`ohl_scope::solve_budget`); tested with the slow path forced
     (a neighbour that cannot be solved: NOT ALL CHECKED, named).
  Left: an exact search over the phase angles for three or more parts
  (the bound kept); the usage on every line's loads at calculation level
  3 or 4 (rigid now, said NOT ON THE SAFE SIDE as the loads).
  > **Open questions** (asked 2026-11-25; the recommendation after the arrow)
  > 1. The usage on every line's loads as cases of their own in the Usage
  > view (the governing the larger), not a separate view? → yes: the
  > colours, counts and CSV take them without a second list.
  > 2. Broken wires in every span: every combination of one break per line
  > (at most 256, more NOT ALL CHECKED)? → yes: an envelope is no bound for
  > a member force; 256 finite-element solves per case are seconds.
  > 3. The network's server runs no member-check plugin (a type naming one
  > NOT ALL CHECKED there, checked in OHL-Design)? → yes: a library could
  > otherwise make the server run a program installed on it.
  > 4. A volume with the other lines as a second set of surfaces drawn
  > with the own (the union), rather than one surface of the larger
  > field? → yes for now: the own run's floors are not kept after it; the
  > union is the larger field's level set, the same region.
- [ ] **One model per line: the network's design** (decided 2026-11-25:
  "a line with an y connection that's 2 routes should be made into one
  model … Only separated "lines" should be put in the country server
  (only connected at substations but not the same line)", and "for the
  model merging this has to be dealt with at the network design level and
  then corrected with the app that has the capabilities for it. Keep the
  function with "twin" as is"). **Decided**; the join command's three
  questions answered "Ok with recommendations" (decided 2026-11-25). **The
  join command built 2026-11-25** (built, in active development, not
  approved yet): OHL-Design's File › *Join routes from another project…*
  and `ohl project join` (`ohl_session::join`; the renaming, the twin
  criterion and the library entries' matching shared with `ohl network
  import`; [user guide](docs/user-guide/join-routes.md),
  [decisions](docs/development/decisions.md)). **Replaced on 2026-12-09
  by the plan below, *One country-wide model*, approved that day**
  (Decision (2026-12-09): "yes for the other questions and go ahead");
  the desktop keeps *Join routes from another project…*.
  1. **The rule**: one model per line, its branches included — a line
     branching (a Y or T connection, two or more routes sharing a tower)
     is one model, its shared towers one object each (towers shared by
     several routes, phase 8). Separate lines are separate models; they
     meet at substations, and where another line's circuits ride on the
     same towers.
  2. **Where the split is decided**: at the network's design, before the
     import — not by the server. `ohl network import` stays one project
     file = one line (unchanged).
  3. **Where it is corrected**: in the application that has the
     capability — OHL-Design. To build: a command joining the routes of
     another project file into the open project (one model), its twins
     with the project's own towers offered to become one shared tower
     each (the user deciding, each listed with its height and orientation
     difference), ids clashing renamed and listed, library entries mapped
     as the import maps them, one undo step and one revision.
  4. **Twins stay as they are**: towers of separate lines within 0.5 m
     with the same type are listed by the import for an admin, never
     merged, and the scoped checks take them as one tower (loads and
     usage on every line's loads, clearances, fields; turned more than
     0.5° apart NOT ALL CHECKED). This covers **substation portals**
     holding several lines' starts and towers carrying another line's
     circuits. The admin's command merging twins (formerly under *Later*)
     is dropped.
  > **Decision (2026-11-25):** "Ok with recommendations"
  > 1. The join command in OHL-Design under File (*Join routes from
  > another project…*), not in OHL-Structure? → yes: routes, sections and
  > towers are OHL-Design's.
  > 2. A twin becomes one shared tower only when the user ticks it (none
  > ticked by default)? → yes: never a silent change of the data.
  > 3. Two twins with different heights or attachment points: the open
  > project's tower kept, the other line's sections re-attached to its
  > points by label, those without a matching label refused and listed?
  > → yes: nothing guessed.
  > **Open questions** (of the built join, asked 2026-11-25; recommendations
  > given):
  > 4. A library entry the other file has with other values: the join is
  > refused unless the user ticks *use this project's entry for the joined
  > routes* (listed under *To look at*). Keep the tick, or always refuse?
  > → recommended: keep the tick (none ticked by default, the change of
  > the joined routes' data listed; refusing always forces editing one of
  > the files first for a weather case named alike).
  > 5. Electrical systems, circuits and structure groups of the same id
  > (or circuit name) are always renamed, never taken as the same — a
  > branch carrying the same circuit then has two circuits. Keep? →
  > recommended: yes (nothing guessed); join the circuits afterwards with
  > the circuit tools where they are one.
  > 6. A joined structure in no structure group may fall into one of the
  > open project's groups by its rules (fewer load cases): listed under
  > *To look at* only. Keep, or put such structures into a group of their
  > own keeping their cases? → recommended: list only for now (the user
  > sees each change before Join); a group of their own as an option later
  > if it happens on real lines.
  > 7. The revision *joined routes from FILE* is made at once on the
  > project line worked on (Undo takes the line back, the revision stays in
  > the history). Keep, or leave committing to the user? → recommended:
  > keep (the "one revision" decided).
- [ ] **One country-wide model (plan 2026-12-09, revised twice the same
  day with the answers; approved 2026-12-09)** — approved, to be built
  phase by phase in its order (C1 first); nothing built yet.
  **Decision (2026-12-09):** "yes write the plan for one country-wide
  model", after the question "do we agree that a country wide server is
  not made of multiple models but one huge model where routes, circuits
  and alignments are defined and the we can choose who has access to
  what to work on and that only some routes can be exported to be worked
  on right ?"
  **Decision (2026-12-09), on the plan's first version:** "okay so the
  wording line should be merged to Route. we would have Model -> Route ->
  alignement. a circuit can then go on multiple routes based on the
  connections. export would be chosen routes. if a route meets another,
  the next section should also be accounted in (in a perimeter of at
  least 100m(variable value) and minimum one full section (tension pylon
  to tension pylon) so that the computation make sense. twins merged with
  confirmation. i don't know if we should also redesign the model to make
  it possible to have bigger models than what the ram allows with data
  coming from the harddrives when it's needed and not everything being
  stored in ram (i don't know if it's not already the case)"
  **On the second version** (its questions, item 12):
  **Decision (2026-12-09):** "in terms of parameters i would say they
  should be given per route"; **Decision (2026-12-09):** "for sections on
  2 routes (should not happen as transition pylons are usually tension
  but you're right we never know) it should take the safe side option by
  default"; **Decision (2026-12-09):** "should be a offline working set
  but also be imported back as a new branch as default to be compared to
  the existing. if multiple branches in the model then it should also be
  multiple new branches (e.g. construction phases)"; **Decision
  (2026-12-09):** "Each route it's own but some things are enforceable on
  a server wide basis like which weather cases exists, the content of
  libraries and so on..."; **Decision (2026-12-09):** "One for the
  network" (the plugin set); **Decision (2026-12-09):** "Measure first"
  (memory); **Decision (2026-12-09):** "yes for the other questions and go
  ahead" — the remaining questions as recommended, and the plan approved
  to build
  ([decisions](docs/development/decisions.md#2026-12-09-decided-the-plan-for-one-country-wide-model-approved-o17)).
  Taken from these answers: **no line object** — the hierarchy is
  **model → route → alignment**, the word *line* merged into *route*;
  **parameters per route** (item 3); **circuits across routes** by the
  connections; **exports of chosen routes** with the routes they meet
  taken in, **coming back as new branches** (item 6); **twins merged with
  confirmation**; **every route in a desktop file on its own parameters**
  (a desktop format step) with **network-enforced** libraries and weather
  cases (item 3); the memory **measured first** (item 8). **The decision
  of 2026-11-25 (*One model per line*, above) is replaced by this plan**;
  the desktop keeps *Join routes from another project…*. Each phase is
  checked, documented and approved before the next; a measure of C1
  missing its target is asked about before C2; the new questions of the
  last revision (item 12) are put before the phase that needs them. Read
  from the code of 2026-12-09 (main `5472c4e3`); sizes as above (S about
  a session, M two or three, L four or more).
  1. **The target.** A network's server holds **one model**: every route,
     alignment, alignment point, structure, section, jumper, spacer,
     electrical system and circuit of the country, ids unique in it. A
     tower on several routes is **one object** (phase 8's towers shared by
     several routes; no twins between routes any more, except those an
     admin keeps apart). A **circuit** runs on as many routes as its
     connections take it. Libraries stay **country-wide as today** (phase
     9). Rights and roles stay **on objects as today** (phase 7's one
     function, default deny), scoped by **route** where they were scoped
     by line. Users work on **chosen routes** (working sets, phase 6).
     **Only chosen routes are exported** — as an offline working set
     (phase 12, brought back as a bundle) and as a standalone `.ohl` for
     a desktop user — rights-filtered, in today's format, with the routes
     they meet taken in read-only (item 6).
  2. **The word "line" merged into "route".** Where it is used today and
     what the plan does with it:
     - **Server and database** (`crates/ohl-store-pg/src/schema.rs`): the
       table `line` (one row per model: `id`, `name`, `owner_group`,
       `built`, `library_pins`) and the key `line_id` of every model
       table (`object`, `object_ref`, `oplog`, `spatial`, `vc_blob_use`,
       `vc_ref`, `line_meta`, `line_user`, `offline_export`); `oplog.lines`
       (models a change touched). → **Kept as they are**, one row and one
       `line_id` value (the model's); the words *model* in the
       documentation for them. What a line row carried that belongs to
       routes (owner group, built, pins) moves to the routes (item 3).
     - **Rights** (`ohl_session::rights`): `Scope::line`, the scope kind
       `line` of `assignment`, `Target::Line` (a model's branches, tags,
       rollbacks, export, rights' admin), the shipped role `line_admin`.
       → The **`route` scope** takes the line scope's place (a route, a
       part of one, or several routes); `Target::Line` becomes the whole
       model (network admins: network tags, whole-model branches,
       rollbacks, the migration) and a **route target** for a route's tag,
       export and rights' admin; `line_admin` renamed **route admin**
       (its permissions unchanged; decided, item 12). At the migration a
       line-scoped assignment becomes one route-scoped assignment per
       route of that line (listed).
     - **Server code** (`crates/ohl-server/src/network.rs`): `Model { code,
       … }` per model, `NetClient.model`, `interest_of_line`, the
       `network` message's lines, `WorkingSetSpec::model`, the
       `--line CODE` option of `ohl network` (`import`, `export`,
       `plugins`, `measure`, `export-working-set`, `rights`, `library`,
       the benches). → One model; `--line` replaced by `--route ID…`
       where it chose what to work on (export, export-working-set,
       rights, library pins) and dropped where it named the model
       (`--line` kept one release as an alias that names its old routes,
       decided, item 12).
     - **OHL-Server**: the Lines page (lines listed, *Export…*, *Import a
       line…*), the Shared towers page's twins "of a line", the Plugins
       page per line, the map's routes coloured by their line's voltage
       and owner. → a **Routes** page (routes listed, export of chosen
       routes, import of a project file as new routes, the migration's
       report and twins to confirm), twins within the model, one plugin
       set, the map by the routes' own voltage (their circuits' systems)
       and owner.
     - **The documentation**: ADR-0013's words (*Line*: "a design unit,
       as a project is today"), the user guide's network pages
       (`server.md`, `ohl-server.md`, `network-commands.md`,
       `working-set.md`, `offline-working-set.md`), the data model's
       server database. → Rewritten with the phases that change them.
     - **The desktop's own "line" wording** (decided as recommended,
       2026-12-09): the menu **Line** (Line › Structures, Sections,
       Terrain, Criteria…), **project lines** (the project's branches:
       Versions › Project lines…), the **line settings** (Criteria), the
       type `ohl_line::Line` and the JSON format `ohl-line` inside the
       project file, *Join routes from another project…*'s "project line
       worked on", `ohl project …`'s messages. → *Project lines* renamed
       **branches**, as the server calls them (C9); the menu **Line**
       kept until the user guide's review of the menus (a rename moves
       every help page's path); the type and the file's JSON keep their
       names.
  3. **Where a line's settings live now: per route.** A line carried: the
     criteria (calculation options `solver`, creep-stretch, bimetallic
     model, electrical settings, default values), the structures'
     reference case (`reference`), library pins (with them its weather
     cases, load cases, clearance rules), structure groups, systems,
     circuits and circuit starts (one row each, `META_ROWS` in
     `crates/ohl-session/src/lib.rs`), the plugin set (`line_meta`), owner
     group and built (`line`). Decided (2026-12-09):
     - **Parameters per route**: each route has its own criteria,
       reference case, library pins, owner group, built and protected (a
       change of a built route's objects waits for a review, as a
       protected `main` today) — not a network default with differences.
       A new route is offered a copy of another route's parameters (the
       user picks which). Routes pinned alike share one **library set** in
       the model; a route pinned to an older release keeps its own.
     - **Enforced for the whole network** (decided: "some things are
       enforceable on a server wide basis like which weather cases
       exists, the content of libraries and so on"): routes **choose
       among** what the network has and cannot add outside it — by
       default (new question 6): **which weather cases exist**, load
       cases, clearance rules, and the **content of every library kind
       that feeds a computation** (wires, structure types, insulator
       assemblies, galloping, ambient, finite-element models,
       cross-sections and steel, bolts, poles, typed structure loads),
       through phase 9's locks and releases (an addition is a library
       request); **the plugin set** (one for the network, decided). Not by
       default: costs, field plans, sheet templates. A route parameter (a
       calculation option, the bimetallic model…) lockable for the whole
       network by a network admin, none locked by default.
     - **Structure groups, systems, circuits and circuit starts: objects
       of the model** (kinds of their own on the network, ids unique; one
       country-wide row each would log the whole list twice for every
       change and send it the whole way — 1.0–1.5 s for every user on the
       synthetic country, phase 3).
     - **CRS and heights' datum**: the network's (as now).
     **A desktop file holds every route on its own parameters** (decided:
     "Each route it's own"): a **desktop format step** — the line file's
     version raised, additive: a route may carry its own parameters; a
     route without them takes the file's line-level ones, so every file of
     today reads as it does now (one set for all its routes) and is
     written the same while no route has its own. An older build refuses a
     file of the new version, as at every version step. The solvers read a
     section's parameters from its route instead of the line's — **an
     engine change** (`ohl_line` solve, the session's parts, the check
     windows), asked as new question 7 before C3 builds it.
     **A section, jumper or tower on several routes whose parameters
     differ** — a section leaving a branching tower, a tower at a
     connection, a circuit crossing from one route to another (decided:
     "it should take the safe side option by default"): **solved under
     each of its routes' parameters (and library sets, load cases), the
     worst kept** for every result (sags, clearances, tensions, loads,
     usage, fields), the routes and the governing one named. **On the
     safe side** as long as each route's parameters are admissible for
     it: an envelope of admissible solves is never below any of them; one
     solve more per distinct parameter set. Nothing else is offered now (a
     governing route picked by hand would not be on the safe side; only
     if asked, NOT ON THE SAFE SIDE said). Today's rule for twins (each
     line's cases on a shared tower, the worst kept; `ohl_scope::loads`)
     is the same rule.
  4. **Circuits across routes by the connections.** Today, inside one
     model: a **conductor path** is the sections joined by jumpers or a
     shared wire point, whatever their routes
     (`ohl_line::electrical::conductor_paths`); a **circuit** is named
     conductor paths (`ohl_line::circuits`: "circuits follow the physical
     connections", 2026-10-21); a path takes its system phase from any of
     its sections; **circuit starts** say where power flows in; the
     validation checks one system phase per path, each path whole. A
     circuit of a Y line already runs on several routes. What changes in
     one model: the paths, circuits and systems are **the network's**
     (names unique: clashing ones renamed `CODE-name` at the import and
     the migration); **a path through a merged twin**: two lines' sections
     re-attached to the same wire point of the kept tower become **one
     path** (a connection made), which the migration's plan lists and a
     different system or phase refuses (the twin stays two towers until
     settled) — never a silent connection; a path's whole check grows
     with the path (country-long paths measured in C1); the circuit's
     routes are worked out from its sections (reports, rights, the map).
  5. **What changes, part by part** (beyond items 2–4):
     - **The import** (`crates/ohl-store-pg/src/import.rs`): one project
       file → **new routes in the one model** through `ohl_session::join`
       (shared with the import: `fresh_id`, `twin_distance`,
       `match_entry`): ids clashing renamed `CODE-id`, its settings onto
       each of its routes (per route), its
       twins **offered to become shared towers, each confirmed by a
       network admin** (decided), its library files mapped as now.
     - **History and versions** (`oplog`, `ohl_session::versions`,
       `trees`): one log and one `main`. Split trees already make a commit
       cost what changed (one route on the country as one model: 0.10 s,
       phase 11). To add: each log entry's routes (an `oplog` column
       beside `tiles`) so history windows filter by route; a **route's
       tag** and a **rollback of routes** as a revert of their objects,
       checked by the shared towers' rules. Branches over a working set
       (phase 11) unchanged. Undo per user as today
       (`Session::undo_entry`).
     - **Scoped checks** (`crates/ohl-scope`, `Neighbourhood`:
       `sections_in` → (model, section), `library(model)`,
       `cases(model)`, `potentials(model)`): keyed by **route** (each
       section with its routes' settings, item 3); the loads of a tower on
       several routes under each route's cases with every route's wires,
       the worst kept; twins left apart still taken as one tower. Phase
       10's proof run again. A plugin without `[reach]` (today the whole
       line and every line within 2 km, `UNKNOWN_REACH`): the working
       set's routes whole and every route within 2 km.
     - **Towers shared by several routes** (`ohl_session::shared`):
       already per route — unchanged. Rights on **a section on several
       routes** (two former lines on the same towers: `section_routes`
       gives both): today a route scope covers an object on *any* of its
       routes (`rights.rs`, `Target::Object`), so a designer of one route
       would edit the other's wires. Proposed: **editing a section,
       jumper or spacer on several routes needs edit on each** (seeing
       one: any); towers keep phase 8's rule; the migration lists the
       stretches where two routes share every tower, offering to make
       them one route (a network admin confirming; decided, item 12).
     - **The server** (`network.rs`, `Model`): one model; a desktop
       follows **working sets only** (a whole model followed is refused:
       on the country 2.3 s and all of it, phase 5); a command failing
       after the session applied it reads the model again (about 2 s for
       every user — measured in C1).
     - **Working sets and offline files** (`ohl_session::working_set`,
       `offline`, `NeighbourLine`, `network.neighbours`): picks over any
       routes, each **editable on its own parameters** (the format step,
       item 3); the routes met but not chosen read-only with their own
       parameters (as `NeighbourLine`s today: a part with its own
       settings and library files). Network schema 9
       (saved working sets and offline exports without a model, the
       migration); protocol messages additive.
     - **The standalone export** (`crates/ohl-store-pg/src/export.rs`):
       one whole model today → **chosen routes**, written as a part made
       whole (item 6), rights-filtered, *export* on every editable object,
       **recorded** as an offline export is (no reservation); its work
       comes back **as new branches** (item 6), never as new routes.
     - **OHL-Design**: File › Join a network and Versions › Offline copy
       pick routes (the line picked first today); Sign in unchanged;
       **File › Join routes from another project…** stays (desktop
       projects split into files still need it; its code is the
       import's).
     - **The desktop `.ohl` format**: the project file's schema 6
       unchanged; the line file's version raised once, additively, for
       routes' own parameters (item 3); a desktop project is the exported
       routes, `network.*` meta keys as today.
  6. **Export of chosen routes with what they meet, and the work coming
     back.** Where a chosen route
     meets another — a shared tower, a connection (a jumper, a shared wire
     point), a crossing or a parallel within reach — the other route's
     sections are taken in **read-only**: **every section within a
     perimeter** of the chosen routes **and at least one full section**
     (tension structure to tension structure) beyond each meeting point,
     with what solving them reads (their structures, strings, jumpers,
     spacers, library entries, settings), so that the chosen routes'
     computations (a connection tower's loads, a crossing's clearance)
     have the neighbour's wire solved whole. **The perimeter: a setting,
     100 m by default, never below 100 m** — "at least 100m (variable
     value)" read as both the minimum and the default (decided, item 12).
     Today: the offline export takes the working set's context (what
     solving each of its sections alone reads: the sections and jumpers
     on its structures — each section whole, so the next section at a
     shared tower is already in —, its spacers' sections, alignments
     within 500 m) and the neighbours within the **checks' reach**
     (`--reach`, 500 m by default, at most 10 km); a scoped check pulls in
     by **its own reach** (clearances by the rules' distances, fields
     500 m, a plugin's `[reach]`, without one 2 km); the online replica
     takes the context only. **The larger applies**: the perimeter and
     its full section are a floor under each of them — the replica and
     the standalone export get it too, a check or an export with a larger
     reach keeps it. A neighbour the user may not see is left out and
     counted, the checks then NOT ALL CHECKED (as today).
     **The work coming back** (decided: "should be a offline working set
     but also be imported back as a new branch as default to be compared
     to the existing. if multiple branches in the model then it should
     also be multiple new branches (e.g. construction phases)"):
     - **As an offline working set** (phase 12, unchanged): its bundle
       onto a branch over the working set.
     - **By default, the file imported as new branches** of the model
       (`ohl network import-branches FILE`, OHL-Server's Routes page,
       OHL-Design's Offline working set window): **one new branch per
       project line of the file** (construction phases: several), each a
       branch over the exported routes made from the export's base,
       named after the file and the project line (new question 5),
       **compared with the existing** by phase 11's diff and merge plan —
       never merged by the import, never new routes.
     - **Mapping onto the model's ids**: an export keeps the model's ids
       (no renaming going out) and is **recorded** (`offline_export`: its
       revision, tree hashes, routes, the user); what a project line
       changed is the difference between the export's revision and the
       line's head (as `offline_changes` works it out). The line must
       **descend from the export's revision**; a file not exported from
       this network, or a line made apart from it, is refused (new
       question 1).
     - **Objects added** on the desktop: kept on the branch; an id the
       model has outside the export renamed `BRANCH-id` with what refers
       to it, listed (the join's rule; new question 2). **Objects
       deleted**: deleted on the branch, a tower other routes use refused
       by the shared towers' rules (listed). **Read-only context** (the
       routes met, in `network.neighbours`) cannot be changed in the file
       and is ignored. **Library files** changed on the desktop: left out
       of the branch and listed (an addition goes through a library
       request; new question 3). **A route's parameters** changed: on the
       branch, by the user's rights.
     - **Refused, nothing kept, each listed**: an unknown export, a line
       not descending from it, uncommitted changes (commit first), another
       user's export, a project line brought back already (naming the
       branch it made; new question 4), revisions that do not verify (a
       file changed by hand), plugins other than the set (as bundles).
  7. **Migration** of a network of one model per line (`ohl network
     one-model`, a network admin; the server stopped):
     1. **Backup first**: refused without a backup newer than
        `backup_max_age_hours` (phase 13), the restore drill run on it.
     2. **The plan, nothing written** (`--plan`, HTML and JSON): every
        pair of twins (within 0.5 m, the same type) with its distance,
        height, level and orientation difference, whether its wire point
        labels match and which conductor paths it would join (item 4);
        the stretches where two routes share every tower (item 5);
        clashing system, circuit and structure group names (renamed
        `CODE-name`); each line's settings → each of its routes' parameters; pins
        → library sets; line-scoped assignments → route-scoped ones; the
        plugin sets (one version of each, or refused); and **what refuses
        it**, listed: branches over working sets not merged or dropped,
        offline exports not brought back, pending library drafts, changes
        not recorded (the server's revision records them first).
     3. **Twins confirmed** by a network admin, each ticked (none by
        default; decided), the route admins of both shown the list; a
        ticked twin merged as *Join routes* merges (the built route's
        tower kept, else the admin's pick; the other's sections
        re-attached by wire point label; a label missing or a path joined
        with another system: two towers, listed; NOT ON THE SAFE SIDE if
        a ticked twin is not one tower, said as the join says it).
     4. **The move**, one transaction: every model's rows under the one
        model, the renames, the merged twins, the routes' settings, the
        assignments, the saved working sets, one revision "one model
        from N lines", the audit.
     5. **Proof**: every old line's routes exported from the one model
        equal its old model's export, renames and merged twins aside
        (listed); the scoped checks give the same results; the restore
        drill on a backup made after.
     6. **The old models kept read-only** (logs, revisions, tags,
        exportable) until a network admin removes them; undone by
        restoring the backup.
  8. **Memory — what is held now, and bigger than memory.**
     **Now** (ADR-0013, *Server memory*; `network.rs`): the server holds
     **every model's objects whole in memory** — each object's JSON (kept
     shared) and the typed line made of them, with the reference index,
     the spatial and place indexes, the rights' places and the use cache
     — changed in place by each command. Measured on the 12 000-pylon
     synthetic country: **1.18–1.22 GB** as one model (1.25–1.31 GB as
     147 models; the line's JSON 53 MB, the project file 159 MB): about
     **100 kB per pylon**, 11 kB per object. What **streams from the
     database in bounded caches** already: structure types' models,
     resolved structures, solved section shapes, check results, tile
     packages (each a setting, an LRU); the log, revisions and blobs
     (read when asked). **Point clouds, terrain and backgrounds** are not
     in the network's database yet (they stay in project files; *Later*
     below: in PostgreSQL, served by tile) and are never held whole.
     **Desktop clients never hold the whole**: a working set's replica
     and context tiles (5 × 5, a 64 MB cache). So the answer is: the
     heavy data does not sit in memory, **the model's objects do**.
     **Bigger than memory.** Growing with the objects (linear, to be
     measured): about 5 GB at 50 000 pylons, 10 GB at 100 000, a
     64 GB server full near 500 000 (extrapolated). The design option:
     - **Always in memory, small**: every object's id, kind, routes,
       bounds and tile, hash (split trees), and the **reference index**
       (who refers to what) — what finding, rights, extents and local
       validation look up; some hundred bytes per object.
     - **Loaded on demand**: the objects' JSON and typed parts, **by
       route or tile** from PostgreSQL (the rows and the spatial index
       are there), kept in an LRU bounded by a setting, the working sets
       of connected users pinned; written back by the command's
       transaction as now.
     - **What needs care**: local validation reads the changed objects
       and what refers to them (loaded first, by the reference index);
       a conductor path is checked whole (a long path loaded whole);
       commands the whole way (settings, library files) become streaming
       passes route by route; a command's latency gets a miss (a route's
       rows read: milliseconds to some tens); the session's
       `ohl_line::Line`, `in_place`, `validate_local` and the solvers all
       assume a whole line in memory — an engine and session change of
       size L or more, with the property tests (whole = on demand) again.
     - **A cheaper step first**: one representation instead of two (the
       objects' JSON and the typed line both held), which might halve the
       memory (to measure).
     Decided ("Measure first"): measure in C1 on synthetic countries of
     **12 000, 50 000 and 100 000 pylons** (memory, open, an edit, the
     whole validation, a command the whole way), and build the
     out-of-memory model only if a target is missed.
  9. **Performance.** Measured on the 12 000-pylon synthetic country
     **as one model** (CH, 108 785 objects; phases 4, 5, 11, 12, 14,
     15): imported in 16.9 s without its revision, opened in 1.9 s, a
     move p95 9.8 ms, a command the whole way 1.0–1.5 s (phase 3), a
     commit of one route 0.10 s, a branch's merge 0.12 s, a merge at a
     shared tower 0.08 s, the first revision 24 s, opened with branches
     4.7 s, an export's decision 0.31 s, a bundle of 20 changes 2.4 s
     (the authority held about 0.1 s for its decision and 0.1–0.3 s for
     its final apply), the whole model exported 9.8 s. **Only on the 147
     lines** so far: rights with 204 users (phase 7), 40 editors and 80
     joins (phase 14), Update library pins (3.3 s), the idle solve (60
     s), backups and drills. **Becoming country-sized**: commands the
     whole way (item 3's split makes them a route's), `named_plugins`
     reading the whole model, the uses and places caches made at start,
     a failed command reading the model again, the first revision after
     a start, the backup manifest's one hash, the history windows (an
     index by route), country-long conductor paths. **To measure first**
     (C1): these on CH with phase 7's users, the benches of phases 6–15
     (`bench-scale`, `bench-rights`, `bench-working-set`,
     `bench-offline`, `bench-versions`, `bench-library`) on CH against
     the 147 lines, a log of a year's edits, and item 8's sizes; targets:
     phase 5's (a move p95 < 50 ms, start < 60 s, idle < 2 GB at 12 000
     pylons) and no command holding the authority more than 2 s.
  10. **Phases** (approved 2026-12-09, built in this order; each checked,
      documented and approved before the next):
      - [x] C0 Decisions (S): the questions answered 2026-12-09 (item 12);
        ADR-0013 pointed to the plan.
      - [ ] C1 Measured first (S): items 8 and 9 on synthetic countries
        of 12 000, 50 000 and 100 000 pylons; a measure failing its
        target asked about before C2. **Measured 2026-12-09 at 12 000
        and 50 000 pylons** (100 000 not yet; the tables and what they
        say: [performance](docs/development/performance.md#synthetic-country-one-model-at-12-000-and-50-000-pylons-c1-2026-12-09);
        `ohl network bench-model` and `ohl synth country --extent-scale`
        added). Met: server start (2.2–2.5 s; 11.3–12.6 s at 50 000),
        idle memory (1 318 MB at 12 000, 4 521 MB at 50 000: 10–12 kB an
        object, 90–110 kB a pylon, linear), an export's decision
        (0.2–0.4 s held; 0.26–0.71 s at 50 000), a route's commit
        (0.13 s; 0.19 s), merges at 12 000 (0.4–0.6 s), backups (6.7 s;
        29 s, beside the server). Measured on a machine shared with
        other builds (load 3–50): the quietest runs kept. **Missed**
        (the questions below):
        - **a move applied and broadcast, < 50 ms at p95**: held p95
          268 ms at 12 000 pylons (5.4 times the target; 9.8 ms in phase
          5), held p95 1 313 ms at 50 000 — since 2026-12-06 (O35)
          every edit that may change which structures the alignments hold makes the
          whole line's route views again (0.24 s at 12 000, 1.0 s at
          50 000, linear);
        - **no command holding the authority more than 2 s**: at 12 000
          pylons a section's edit (it goes the whole way on this model,
          the cause not traced) 1.8 s, a settings row 1.1 s, the model
          read again after a failure 2.4–2.5 s, Update library pins 2.2 s,
          the first revision of a model imported without one 42 s (an
          export asking for it held the authority 26 s); at 50 000 pylons
          a move itself 1.1–1.3 s, a section's edit 9.5 s, a settings
          row 13.5 s (12 times for 4.2 times the pylons), the model read
          again 15–19 s, Update library pins 10 s, a merge at a shared
          tower 2.6 s, the first revision 160 s — all grow with the
          model.

        **Open questions of C1** (asked 2026-12-09, before C2; the
        recommendation after the arrow):
        1. The move's target: make the route views after an edit only
           where the edit can change them — the alignments within reach
           of what it changed — instead of the whole line's (an engine
           change in `ohl_line::solve::Sides::update` and `Line::views`,
           its result tested equal to the whole remake on random edits),
           before C2? → yes: it brings a move back to its phase-5 cost
           (≈ 10 ms) at every size, also on the desktop (0.26 s a move
           at 12 000 pylons in a project file today).
        2. A section's edit going the whole way on the synthetic country
           (1.8 s at 12 000 pylons): trace why the in-place path refuses
           it and fix it as a plain bug if it is one, before C2? → yes:
           an edit should cost what it touches (phase 3's rule).
        3. Commands the whole way holding the authority (a settings row,
           Update library pins, a model read again): leave them to C3 (a
           route's settings, their rows objects) and C11 if a target is
           still missed then, rather than a step of their own now? → yes:
           C3 makes them a route's; measured again in C10.
        4. The first revision of a model imported without one (42 s at
           12 000 pylons, every object hashed): made by the import (as
           `--no-revision` is not given by default) or on the exports'
           thread, never on the authority? → yes: the migration (C8)
           makes one revision "one model from N lines" in its
           transaction; an export or a commit then never hashes the
           whole model on the authority.
        5. 100 000 pylons: measured on a quiet machine before C2 (the
           project file alone ≈ 20 GB at its peak, its import about
           quadratic: 262 s at 50 000), or left to C10? → before C2,
           after questions 1 and 2 are built (the extrapolation: about
           9 GB idle, a start of about 25 s; memory is not what misses —
           C11, a model bigger than memory, is not needed at these
           sizes).

        **Decision (2026-12-10):** "Unless it's very critical go ahead with
        recommendations" — questions 2, 3, 4 and 5 as recommended;
        question 1 asked (an engine change: not built until approved).
        **Built 2026-12-10** (in active development; [performance](docs/development/performance.md#c1s-follow-up-a-sections-edit-in-place-the-first-revision-in-the-import-2026-12-10)):
        - **2.** Traced: two plain bugs — the in-place path sent every
          command touching a section the whole way on a line whose
          circuits are given by the names on its sections (now only a
          section added, deleted, put elsewhere or given another circuit
          name), and `bench-model` stored its circuits row as a bare
          list, never read (a settings row of another form is refused
          now). A section's wind factor held 1 809 → 5.4 ms at 12 000
          pylons, 8 191 → 9.8 ms at 50 000.
        - **4.** The revision "imported from FILE" made in the import's
          transaction, always (`--no-revision` gone), its blobs written
          in batches: the revision 32.6 → 6.8 s at 12 000 pylons (the
          import 47.9 → 21.0 s), 144 → 34.7 s at 50 000 (234 → 125 s);
          the first export's decision after an import held 26.0 → 1.3 s
          and 124 → 5.2 s.
        - **3.** Recorded under C3 and C10.
        - **5.** Waits for question 1 (100 000 pylons once questions 1
          and 2 are built; since 2026-12-10 also for a quiet machine, and
          after C2 — see question 6's decision below).
        - **1.** How it would be built and tested is written down: one
          alignment's view made alone, the views within reach of an edit
          made again, the sections whose holding changed measured again;
          the oracle the whole remake on random edits.

        **New question of C1** (asked 2026-12-10):
        6. The first export or commit after a server's start hashes every
           object of the model once in memory (the split tree's index:
           1.3 s held at 12 000 pylons, 5.2 s at 50 000): make that index
           when the model is opened, on the start's own threads (start
           +1–5 s, still < 60 s), instead of on the authority's first
           command? → yes: no command then holds the authority for it;
           the start stays far below its target.

        **Decision (2026-12-10):** "Unless it's very critical go ahead with
        recommendations" — question 6 as recommended. **Built 2026-12-10**
        (in active development; [performance](docs/development/performance.md#c1s-question-6-the-split-trees-index-made-when-a-model-is-opened-2026-12-10)):
        the index made when a server opens (or reads again) a model, on up
        to 8 threads; the first export's decision after a start held
        1.31 → 0.30 s at 12 000 pylons, 5.30–5.64 s → 0.70–0.72 s at 50 000; the
        start 2.4 → 3.1–3.4 s and 10.5–11.7 s → 13.9–15.4 s.
        **Order changed (2026-12-10):** question 5 (100 000 pylons) waits
        for question 1 (the engine change, still asked) and a quiet
        machine; C2 does not depend on it.

        **Decision (2026-12-10):** "Yes go ahead but we'll put the
        structure part on hold after that to focus on the line design for
        a bit" — question 1 as recommended. **Built 2026-12-10** (in
        active development, not approved yet;
        [performance](docs/development/performance.md#c1s-question-1-the-route-views-made-again-only-within-reach-of-an-edit-2026-12-10),
        [decision log](docs/development/decisions.md#2026-12-10-decided-and-built-c1s-question-1-o17)):
        - **1.** After an edit only the views of the alignments it can
          change are made again (`Sides::update`, each alignment's view
          made on its own; the whole line's still when an alignment is
          added, deleted or put elsewhere), the same views bit for bit
          (random edits compared with the whole remake). A move on the
          desktop p50 / p95 290–296 / 343–363 → 4–6 / 9–12 ms at 12 000
          pylons, 1.1–1.2 / 1.1–1.5 s → 11–13 / 21–22 ms at 50 000; held
          by the server's authority p50 263–272 → 12–25 ms and 1.14–1.35
          s → 16 ms (p95 30–53 ms and 42–43 ms, of 20 moves; the loaded
          sittings apart). The engine's update alone p50 2.4 ms, p95
          8–10 ms at either size. Nothing else measurably slower (the
          desktop's open at 50 000 pylons within the machine's spread).
        - **5.** Not measured: the machine was not quiet enough (other
          runs, load 10–76); waits for a quiet hour.

        **New question of C1** (asked 2026-12-10):
        7. The first move after a command the whole way (a settings row,
           Update library pins, the model read again) holds the authority
           0.28–0.38 s at 12 000 pylons and 1.2–1.8 s at 50 000: such a
           command drops the wind sides and the next edit makes them whole
           (`Sides::of`). Keep them through a command the whole way when
           it changed no structure, section, alignment or route (the
           settings rows), and make them again on the same thread as the
           command otherwise (so its own time includes them, not the next
           edit's)? → yes: a session change outside the engine (the
           views stay those of `Sides::of`, tested the same); the
           settings rows become a route's in C3 anyway.
      - [x] C2 Routes in place of lines (M): the route scope, route
        targets and the route admin, routes' owner group, built and
        protected; the section rule of item 5; phase 7's property (no
        message holds a hidden object) extended. **Built 2026-12-10** (in
        active development, not approved yet; [ADR-0013](docs/adr/0013-country-server.md#rights-and-roles-on-almost-every-element-and-library),
        [decision log](docs/development/decisions.md#2026-12-10-c2-routes-in-place-of-lines-o17)):
        network schema 9 (`route_setting`; `line_admin` renamed
        `route_admin` with its assignments; C4's schema step becomes 10);
        `Target::Route` (a route whole: its settings, its admin); a
        section, jumper or spacer on several routes edited, made or
        removed only with the permission on each (`UserRights::allows`);
        `ohl network rights route ROUTE [--owner-group G] [--built B]
        [--protected B]` (owner group by its route admin, built and
        protected by who may lock the route whole; audited, the rights'
        revision moved on) and `explain --route`; on the server a command
        on main changing a built or protected route's objects (before or
        after it, or the route itself), or the model's settings or
        library files, refused unless its user is the admin of each such
        route — otherwise through an approved review's merge; a built
        route's pins by who may review it; its owner group told when its
        results go out of date. Tested on the server (a designer of one
        route, a section on two, a protected and a built route, their
        settings, the audit) and phase 7's property test with several
        routes, route admins and protected and built routes. Measured
        ([performance](docs/development/performance.md#c2-routes-in-place-of-lines-2026-12-10)):
        nothing measurable at 12 000 and 50 000 pylons (a move held 264–282 ms and 1.11–1.13 s, a wind factor 4–5 ms and 9–13 ms, before and after alike, for a network admin, a designer of every route and a route admin of protected routes; 147 and 587 route assignments made in 0.2 and 0.8 s); about a quarter of the synthetic country's sections are on several routes (12 294 of 50 936; 48 141 of 210 654).

        **Open questions of C2** (asked 2026-12-10; the recommendation
        after the arrow; the small and reversible ones taken under the
        standing direction, marked *taken*):
        1. Where a route's own settings live: a network table kept with
           the rights now (`route_setting`); in C3 the owner group and
           *built* become the route's parameters (objects, versioned) and
           *protected* the route's own ref (R1), the table read by that
           step? → yes (*taken*: the table is one step, read by C3/R1).
        2. Several routes in one assignment: none — several routes are
           several assignments, one each (as the migration will give a
           line's) → yes (*taken*).
        3. The model's settings and library files (every route's results)
           changed on main while a route of it is built or protected:
           refused unless the user is that route's admin — on the safe
           side until C3 makes settings a route's? → yes (*taken*,
           built).
        4. An approved review's merge passes every built or protected
           route of the model (a review is still of the whole model);
           approval per route is the versions' R4 → leave it to R4.
        5. A line scope stays valid (it covers every route of its model)
           until the migration (C8) turns each into one per route; the
           name `line_admin` is taken as `route_admin` for one release,
           a new role of that name refused → yes (*taken*).
        6. The Roles page's picture in the user guide still shows
           `line_admin` until the apps' pictures are made again → in C9,
           with the other pages' (*taken*).
        7. Update library pins on a protected (not built) route: allowed
           to whoever may edit the model's library pins today (as on a
           protected main line); a built route's pins only by whoever may
           review it whole → yes (*taken*); per-route pins are C3's.

      - [ ] C3 Parameters per route (L; new questions 6–8 decided
        2026-12-10; part 1 built, part 2 open): each
        route's parameters and pins, library sets, the network-enforced
        kinds and locks, structure groups, systems, circuits and circuit
        starts as objects; the desktop format step and the solvers taking
        a section's route's parameters (the engine change asked); every
        part (`Session::drawing_part`, replicas, offline files, scoped
        checks) with its routes' parameters, a section on routes of
        different parameters solved under each, the worst kept (item 3);
        tested: every section solves to the bit as in its old model, and
        every file of today reads and writes as before. Also (C1's
        question 3, decided 2026-12-10): the commands that go the whole
        way by nature — a circuit's settings row (1.1 s held at 12 000
        pylons, 13.5 s at 50 000), Update library pins (2.2 s; 10 s), the
        model read again after a command not kept (2.4 s; 15–19 s) —
        become a route's here (its settings and pins, their rows
        objects); no step of their own before.
        **Decision (2026-12-10):** "Yes go ahead but we'll put the
        structure part on hold after that to focus on the line design for
        a bit" — new question 7 (the engine change) as recommended.
        **Decision (2026-12-10):** "Unless it's very critical go ahead
        with recommendations" — new questions 6 and 8 as recommended.
        **Part 1 built 2026-12-10** (in active development, not approved
        yet; [theory](docs/theory/route-parameters.md),
        [user guide](docs/user-guide/route-parameters.md),
        [decision log](docs/development/decisions.md#2026-12-10-decided-and-built-c3-parameters-per-route-part-1-o17)):
        - **A route's own parameters** (`Route.parameters`: Creep-Stretch,
          the bimetallic conductor model, the calculation options, the
          default values, the electrical settings), part of the route's
          object — its history keeps them; **line file version 28**,
          written only by a line with a route carrying them (every file of
          today reads and writes as before); OHL XML carries them in the
          `<route>` (`<parameters>`).
        - **The solvers** (question 7): each section under the set of the
          routes all its structures share (else of every route of its
          structures), the line solved once per set governing a section
          (`ohl_line::parameters::per_set`: every line solve and the live
          solve); a line whose routes carry no set of their own solves as
          before, bit for bit; one set on every route solves as the line
          with that set (random assignments tested). A section on routes
          of different sets, or solved together with one of another set
          (an assembly, a spacer, a jumper; a shared tower at levels 3 and
          4), solved under each: the **wire clearances** check it under
          each, the worst governing; the structure loads and the fields
          say NOT ON THE SAFE SIDE where they take the own routes' set only
          (the envelope there is decision 10, part 2).
        - **Line › Criteria › Parameters per route…**: a route given a
          copy of the line's or of a chosen route's set (question 8; none
          copied silently), or taking the line's again; the Criteria
          windows edit the set of the one route worked on (View › Working
          on) when it carries its own.
        - **Measured** (synthetic country, 12 000 pylons, from scratch):
          two sets 442 s against 223 s for one whole solve, a tower moved
          6.9 s against 4.6 s ([performance](docs/development/performance.md#parameters-per-route-c3-part-1-2026-12-10)).
        - **Locks** (question 6): `ohl network rights lock-parameter
          NAME [--unlock]` (network admins; `net_meta`
          `locked_parameters`, no schema step — C4's stays 10); a
          command leaving a route's own set differing from the model's on
          a locked parameter refused unless by a network admin.
        - **Not built yet** (part 2): question 6's library kinds enforced
          by default (question 12), the settings rows as objects and C1's
          question 3's measures (structure groups, systems, circuits,
          circuit starts), pins and library sets per route on the
          network, decisions 10–14 below (9 needs nothing built).

        **Questions 9–15 of C3** (asked 2026-12-10). **Decision
        (2026-12-10):** "Unless it's very critical go ahead with
        recommendations" — all seven taken as recommended:
        - **9. The structures' reference case** stays the line's (the
          network's) for every route — a reference state per set would
          need the reference check once per set — until a route needs its
          own.
        - **10. The envelope in the structure loads and the fields** (now
          NOT ON THE SAFE SIDE notes): each structure where a section of
          several sets hangs computed again under each other set, the
          largest usage kept and named; the fields per span with the
          electrical settings of the span's routes. Part 2.
        - **11. The cost at scale** (one solve of the whole line per set: a
          country of 147 routes each with its own set, 147 solves): each
          set solved only on the part of the line it governs (the sections
          it governs and what solving them reads, `line_part`), its
          equality to the whole solve tested and measured at 12 000 and
          50 000 pylons. Part 2.
        - **12. Question 6's library kinds enforced by default:** locked on
          a new network (`ohl network init`) and listed at C8's migration;
          never an existing network's unlocked kind locked silently.
        - **13. A parameter locked for the network changed on the model**
          by a network admin: the routes whose own set carries it updated
          in the same command (else a designer's next change to such a
          route is refused).
        - **14. The check windows' own settings** among the default values
          (the clearances' wind step, vertical band and search margin, the
          zones' width and depth): the finest of the sets of the sections
          checked (conservative) rather than the line's.
        - **15. Part 2's order:** the settings rows as objects with C1's
          question 3 measured first (structure groups, systems, circuits
          and circuit starts; the circuits' row held 1.1 s at 12 000
          pylons), then question 6's library kinds (12), pins and library
          sets per route, then questions 10, 11, 13 and 14.
      - [ ] C4 Working sets, exports of chosen routes and the work coming
        back (M–L; new questions 1–5 first): picks over any routes, the
        perimeter and full section of item 6, each route on its own
        parameters, the routes met as read-only neighbours, the standalone
        export recorded, the file imported as new branches (one per
        project line) compared with main; network schema 10 (9 is C2's);
        protocol additive.
      - [ ] C5 Scoped checks by route (M): `Neighbourhood` by route, the
        loads of a tower on several routes; phase 10's proof again.
      - [ ] C6 History and versions in one model (M): the log's routes,
        history filtered, a route's tag and rollback, reviews per built
        route.
      - [ ] C7 The network's plugin set (S).
      - [ ] C8 Import into the one model and the migration (L): items 4
        and 7, proven on the synthetic country (147 lines → one model).
      - [ ] C9 The apps and words (M): OHL-Server's Routes, Shared towers
        and Plugins pages and map; OHL-Design's Join a network, Working
        set and Offline working set windows (bringing a file back as
        branches); the `ohl network` options; *project lines* renamed
        *branches*; user guide, help pages, data model.
      - [ ] C10 Scale validation again (S): C1's measures after; a real
        network's migration measured locally only. Measured again here
        (C1's question 3, decided 2026-12-10): the commands C3 made a
        route's against the target of no command holding the authority
        more than 2 s; C11 only if one still misses it.
      - [ ] C11 Bigger than memory (L or more) — only if C1 or C10 miss a
        target (decided: "Measure first"): its own plan first.

      **Reused unchanged**: the store interface and both stores, every
      table, split trees, local validation and the reference index, the
      place index, `drawing_part` and sub-lines, the shared towers' rules,
      working set picking and snapping, branches over working sets,
      offline bundles, the exports' and checks' threads, tiles and the
      idle solve, OIDC, invitations, backups and migrations, the project
      file's schema, `ohl_session::join`, `offline_changes` (the work
      coming back).
  11. **Risks**: one model is **one failure domain** (a command failing
      half-way reads the whole model again; a bad migration touches every
      route — backup first, old models kept, the proof in item 7);
      **routes on the same towers** editing each other's wires (item 5's
      rule, tested); **twins merged that are not one tower**, or **paths
      joined** by a merge (confirmed, listed, NOT ON THE SAFE SIDE said,
      the checks after); **settings changes** holding everyone until C3
      splits them; **library sets** multiplying where pins differ;
      **solves doubled** where routes of different settings meet;
      **the desktop format step** (an older build refuses a file of the
      new version; files of today read as now, tested); **work coming back
      as branches** that pile up unmerged (listed per user, removable);
      **memory** growing with the network (item 8); the old models'
      history continuing only as an archive. **What stays the same**: the
      project file's schema and Join routes, country libraries, rights and
      roles on objects, the shared towers' rules, working sets, offline
      working sets, tiles, the checks' reach and their NOT ALL CHECKED.
  12. **Questions.** The second version's 19, all decided 2026-12-09
      (the user's words above; "yes for the other questions and go ahead"
      for the rest, as recommended):
      1–3. Parameters → **per route** (not a network default with
      differences); owner group, built and protected per route; pins per
      route, routes pinned alike sharing a library set. 4. Structure
      groups, systems, circuits and circuit starts objects of the model →
      yes, after C1 measures a circuit change. 5. A section on routes of
      different parameters → **the safe side by default** (under each,
      the worst kept and named). 6. A section, jumper or spacer on several
      routes edited only with edit on each; stretches where two routes
      share every tower offered to become one route → yes. 7. Exports
      coming back → **as an offline working set, and by default as new
      branches** (one per project line) compared with the existing. 8. The
      perimeter a setting, 100 m by default, never below 100 m, with one
      full section, the larger of it and the reach applying → yes. 9. A
      desktop file → **every route on its own parameters** (a format
      step), with **network-enforced** weather cases, libraries and the
      like. 10. *Line admin* renamed *route admin*, line-scoped
      assignments one per route → yes. 11. `--line` → `--route`, an alias
      for one release → yes. 12. The desktop's words → *project lines*
      renamed *branches*, the menu *Line* kept until the menus' review.
      13. No desktop following a whole model; one history filtered by
      route; undo per user; network tags and rollbacks by network admins,
      a route's by who may edit it → yes. 14. Bigger than memory →
      **measure first**. 15. The plugin set → **one for the network**.
      16. Old models' history an archive, removed only by a network admin
      with a backup → yes. 17. The migration refused while branches,
      offline exports, drafts or two plugin versions are open → yes.
      18. Join routes kept on the desktop → yes. 19. C1 first, a missed
      target asked about before C2 → yes.

      **New questions** (asked 2026-12-09, from the last revision; each
      put to the user before the phase that needs it; the recommendation
      after the arrow):
      1. (C4) A file coming back whose project line does not descend from
         a recorded export of this network (a project made apart, another
         network's) refused, never imported as new routes? → yes: nothing
         to compare it with; new routes come through the import.
      2. (C4) An object added on the desktop with an id the model has
         outside the export renamed `BRANCH-id` (what refers to it
         following), listed? → yes: the join's rule, nothing guessed.
      3. (C4) Library files changed on the desktop left out of the branch
         and listed (an addition made as a library request), rather than
         refusing the whole file? → yes: the routes' work still comes
         back; the libraries are enforced for the network.
      4. (C4) A project line brought back twice refused (naming the branch
         it made), a later state of it imported as a further branch? →
         yes.
      5. (C4) The new branches named `FILE-PROJECTLINE` (a number added
         when taken), owned by the importing user, listed in the history
         window until merged or removed? → yes.
      6. (C3) Enforced for the network by default: which weather cases
         exist, load cases, clearance rules and every library kind that
         feeds a computation (locked, additions by request), and the
         plugin set; not by default: costs, field plans, sheet templates;
         route parameters lockable one by one by a network admin, none
         locked by default? → yes.
      7. (C3) The engine change: the solvers and check windows read a
         section's parameters from its route (the line's when the route
         has none), the line file's version raised once, additively? →
         yes: every file of today reads and solves as now (tested to the
         bit).
      8. (C3) A new route offered a copy of a chosen route's parameters, on
         the server and on the desktop (none copied silently)? → yes.
      **Decision (2026-12-10):** "Yes go ahead but we'll put the structure
      part on hold after that to focus on the line design for a bit" —
      question 7 as recommended; **Decision (2026-12-10):** "Unless it's
      very critical go ahead with recommendations" — questions 6 and 8 as
      recommended. Part 1 built under C3 above; question 6's library kinds
      enforced by default are part 2 (C3's question 12).
- [ ] **Versions per route (plan 2026-12-09)** — a plan, approved
  2026-12-09 (decision at item 13); nothing built yet. Asked (2026-12-09): "i was just thinking
  that the versionning for models should be reworked. it should be per
  Route and then each route might have multipple branches for the work
  being done to it and if it touches multiple routes then one branch
  should have the possibility to be applied to multiple routes. can you
  mak a plan for it. the goal would be to easily see what the work
  implies and also easily give permissions to users on the work."
  ([ADR-0013](docs/adr/0013-country-server.md#versions-per-route-plan-of-2026-12-09-proposed),
  [decisions](docs/development/decisions.md#2026-12-09-plan-written-versions-per-route-o17-not-approved)).
  It extends *One country-wide model* above and reshapes its phases C4, C6,
  C8, C9 and C10 (item 9); it reopens nothing that plan decided except
  its question 13's "one history filtered by route", which this request asks
  to replace (question 1).

  **In short.** Each **route keeps its own history**: its own main, its
  own revisions and tags. Work is done on **branches**; a branch names
  the **routes it covers**, can be **widened** to another route, and
  goes back into the mains of its routes **all at once by default** (one
  change over several routes), route by route where the routes' changes
  do not depend on each other. An object on several routes — a tower at
  a Y connection, a section from one route into another, a circuit — is
  recorded on each of its routes and changed on all of them in one
  change. Every branch has a page **What this branch changes**: routes
  covered and reached, objects added, changed and deleted by kind,
  sections and structures whose results change, checks gone stale or
  failing, library entries, other open branches touching the same
  objects, a map and a before/after — worked out from the branch's own
  logged changes, kept current with each command. **Rights can be given
  on a branch**: who sees it, works on it, reviews it and merges it, a
  protected or built route's checkers approving the part on their route.
  One content store and one operation log stay; no route, branch or
  model is ever copied whole (only changes are kept). Desktop and server
  alike; every file of today keeps opening. Checked against a real
  project of several connected routes and its dated work files (measured
  locally only; its names and counts stay private): the cases it showed
  are in items 3, 4 and 10.

  1. **What exists today** (read from the code of 2026-12-09).
     - *Desktop* (ADR-0010; `ohl_session::versions`, `lines`, `trees`,
       `collab`): one history per project file — revisions of the whole
       line (a flat tree of every object and library file), branches
       (*project lines*) of the whole project, each kept as differences
       from its base revision (schema 6), tags, three-way merges object
       by object and field by field, reviews into a protected branch,
       edit grants by kind, object and area, bundles for offline copies.
     - *Server* (ADR-0013, phases 7, 11, 12): the same per model, trees
       split as a trie by object key (a commit costs what changed); a
       **branch over a working set** (`BranchScope`: its maker, its
       routes, its team) — its commands decided by the rights and by the
       shared towers' rules with its routes as the working set; a commit
       needs edit only on what it records; tags, rollbacks, reviews' merges
       and whole-model branches need the whole model. One protected `main`
       per model; the one country-wide model plans one `main` for the
       network with the log's routes, history filtered by route, a route's
       tag and rollback (C6).
     - What is missing for the request: a route has no main, history or
       tag of its own; a branch reads every other route as at its base (it
       goes stale where it does not work); a branch goes back whole or not
       at all; what a branch implies is seen only as a diff and an
       engineering impact on demand; a branch's team is a list of names,
       not rights (no reviewer or viewer of a branch, no grant to someone
       without rights on the route).
  2. **Options considered.**
     1. *Route views over one history* — the network's one `main` and
        its revisions, each revision noting its routes; a route's history
        a filter, its tag a pair (revision, route). The cheapest (mostly
        C6), but a route has no main of its own, every branch revision
        carries the whole model's tree, other routes stay frozen at a
        branch's base, and an exported route's history cannot be the
        network's.
     2. **Route histories over one content store, changes linked across
        routes** (recommended): what this plan describes.
     3. *One model per route* — rejected: one country-wide model was
        decided (2026-12-09).
  3. **Route histories.**
     - **A route revision** records one route: the trie of its objects
       (its alignments and their points, the structures, sections,
       jumpers, spacers and annotations on it, its parameters — C3 — and
       the systems, circuits, circuit starts and structure groups on it),
       its parents, author and message; its id the hash of these, as
       today, so the server, a replica, an offline copy and an exported
       file make the same id. Library files are named by reference, not
       copied: on a network the route's pins to library releases (phase
       9, C3), on the desktop the revision of the file's **library
       history** (below).
     - **What belongs to which route**: the shared towers' rules of
       today (a tower on the routes it names, its tied alignment points'
       and every alignment within 5 m — counted generously; a section on
       the routes all its towers share; a jumper on its sections'), a
       circuit or system on the routes of its sections, a structure group
       on those of its members. An edit that moves an object onto or off a
       route adds it to or takes it out of that route's history (said in
       the history: "T12 came from route B").
     - **An object on several routes is recorded on each**, with the same
       value at every route's main; a change to it is **one change over
       all its routes** (a property test: for every object, every main
       holding it holds the same hash). Its value is stored once (blobs
       by hash); only the tree entries repeat, some bytes per route.
     - **A change** (`vc_change`): one commit, merge, revert or rollback
       over one or more routes — the route revisions made together, the
       log entries they record, author, time and message. It is the unit
       of atomicity, of audit and of undoing a merge.
     - **The model's own history**: objects on no route (a system or
       structure group with no member yet; objects modelled only for a
       check — a crossed line or road drawn as structures and wires — that
       lie in no route's reach) and, **on the desktop, the library files
       and the file's settings**, in a history of their own (`model`),
       changed by whoever may change them today (network admins on a
       network; on the desktop, library files by designers as today).
     - **Each route's main** is a ref of its own: protected and built per
       route (C3), changed directly where it is not protected (as today)
       or by merges. **Tags per route** ("route B — issued for
       construction"), made by who may edit the route (decided: the
       country-wide model's question 13). **A network snapshot** names
       every route's main at one moment (one row: a list of route
       revisions, hashed) — made only when asked, by network admins
       (network tags, the same question); rolling the network back is
       one change rolling each route back, checked by the shared towers'
       rules. A model-wide revision exists only as such a snapshot.
     - **The operation log stays one** (undo per user and per branch as
       today); each entry notes its routes (from C6) so a route's history
       window shows its edits between revisions.
  4. **Branches — the work — over one or several routes.**
     - **A branch** has a name, a maker, a description, the **routes it
       covers** (where its users edit), the **routes it reaches** (worked
       out: routes of objects it changed that it does not cover — only
       through the shared towers' rules, a change that moves another
       route's wires without breaking them), a **base per route** (the
       route revision it started from), an optional **parent branch**
       (stages), a state (open, in review, partly merged, merged, kept as
       a stage, dropped) and its members (item 6). It replaces
       `BranchScope` and the desktop's project lines.
     - **Stored as today's branches are**: its rows over its bases (what
       it changed, added, a tombstone for what it deleted — schema 6); no
       copy of any route.
     - **What it reads**: its covered and reached routes at their bases
       with its rows; **every other route as that route's main is now**
       (read-only, live — today a branch reads the whole model at its
       base and goes stale where it does not work); an object it did not
       change that lies on a covered and an uncovered route at its base.
     - **Made from** the mains of chosen routes (by default the working
       set's), a route's tag or a network snapshot, or another branch (a
       stage).
     - **Widened**: a route added to those it covers by someone who may
       edit something on that route (today's rule for a branch over a
       working set), its base the route's main then. An edit that would
       change another route's own objects is refused with the offer
       *Widen the branch to route B…* (the rights checked first).
       **Narrowed**: a route it has not changed taken off.
     - **Commit**: one change, a route revision on each covered or reached
       route whose objects changed. **Bring in**: each route's main since
       the branch's base, three-way per route, one change; the bases move
       on.
     - **Merged back**: three-way per route (base: the branch's base on
       that route; ours: the route's main; theirs: the branch), the merge
       engine of today on each route's state, the whole result validated
       as a command is, written as one unit of work — **one change with a
       merge revision on every route** (two parents each). **All at once
       by default.** **Route by route** only for a **merge group** of its
       own: routes are in one group when an object changed by the branch
       lies on both, or one route's changed object refers to the other's
       (a section on route A through a new tower of route B); a partial
       merge whose result does not validate is refused, nothing kept. A
       merged route leaves the branch (its base moves on); the branch
       stays open for the others. A **reached** route gets its revision in
       the same change ("from branch X: T12's arm moved"), its results
       marked stale and its owners told (phase 8); a protected or built
       reached route waits for its approval (item 6).
     - **Other open branches on the same routes** — **overlaps**: two
       branches changing the same object, one deleting what the other
       uses (one reference away), or **objects added or replaced within 1
       m of each other** (two branches replacing the same tower each under
       a new id are not the same key, yet build two towers in one place).
       Kept in an index (object key and tile → branches), updated with
       each command; shown on both branches' pages and **told to the
       second branch's maker at the edit** (question 13), never
       blocking: whoever merges second brings in and settles, as today.
     - **Stages — branches on branches**: a branch made from another
       takes its parent's heads as bases; it brings in from its parent
       and merges into it. Merged into the mains only after its parent, or
       with its parent as one change — never taking the parent's changes
       along silently. A branch can be **kept as a stage**: compared,
       checked and drawn (a temporary by-pass for the building time, a
       circuit taken out of service meanwhile) but never merged; closed
       with a tag when built.
     - **Alternatives**: two branches for the same stretch (a variant of
       a few towers beside the route's larger work) are compared with
       each other (the diff between two branches, and their pages side by
       side); one is merged, the other dropped or brought in.
  5. **What this branch changes — the page.** One page per branch (a
     window in OHL-Design, a page in OHL-Server, `ohl project
     branch-summary` / `ohl network branch-summary` as HTML and JSON):
     1. routes covered and reached, alignments touched, the merge groups;
     2. objects **added, changed, deleted and replaced** by kind (a
        replacement: a new structure standing within 1 m of a deleted one
        and taking over its sections — a rule of the page, not of the
        format);
     3. sections whose wire changes (re-strung, a new wire type or
        tension, a structure moved under them) and the structures whose
        loads change (on those sections, changed themselves, or in a
        changed structure group);
     4. **checks**: from the performed-check reports (`ohl_session::reports`)
        — each check run on main against the same check on the branch:
        stale (objects changed since it ran), passing, failing, newly
        failing; *Run the branch's checks* runs the scoped checks of the
        touched objects (C5);
     5. **library entries** used by changed objects, entries new to the
        network (a library request each; a branch using an entry not yet
        released waits for it — question 12), entries only renamed (the
        same content);
     6. shared towers changed and the routes reached through them, with
        their owners and whether a review is needed;
     7. circuits and conductor paths changed (a circuit over several
        routes named with its routes);
     8. **overlaps** with other open branches (item 4), each with the
        objects;
     9. a **map**: the changed objects by state, reached routes outlined,
        overlaps marked (OHL-Design's plan and 3D, which already draw what
        a line changes; an overlay in OHL-Server's map);
     10. **before and after**: the field-by-field diff and the engineering
        impact (`ohl_session::impact`, budgeted) of today, and *Compare
        with branch…* for an alternative.
     **Worked out from the branch's own rows** — what it changed is
     exactly its rows over its bases (no state compared whole), the
     before read from the base revisions by hash, the routes and
     neighbours from the reference and place indexes. **Kept current**:
     the counts, routes and overlaps updated with each command from what
     it applied (a cost of the objects changed); the engineering impact
     and the checks on demand, kept by the branch's head hashes and marked
     stale by the next command. Filtered by the rights' one function: a
     hidden object counted ("3 objects you have no access to"), never
     named. Targets (measured on the 12 000-pylon synthetic country): the
     page of a branch of 1 000 changed objects in < 50 ms without impact
     or checks; an update < 1 ms a command; the overlap index < 5 ms a
     command.
  6. **Rights on the work.** Phase 7's model kept — roles are sets of
     permissions, assignments user or group × role × scope, default deny,
     a deny above every grant, **one function** (`UserRights::allows`).
     What changes:
     - **A branch as a scope**: `Scope` gains `branch` (alone, or with a
       route, kind or region narrowing it: "the structures of branch X on
       route A"); `Target` gains the branch an object is asked on (main or
       a branch) and `Target::Branch` for the branch's own acts (rename,
       widen, members, submit, merge, drop).
     - **On a route's main**: as today. **On a branch**: a user's
       permissions are (a) those of their assignments scoped to this
       branch, over the objects of the routes they were given on, **on
       this branch only** — never on main or another branch — **capped
       by the rights of whoever gave them**, read at each use (a
       designer's delegate loses what the designer loses; route and
       network admins give without a cap); (b) the maker's own rights;
       (c) route admins' and network admins' rights on their routes. A
       designer of the route who is not a member does not edit someone
       else's branch (as today's team rule). Denies always apply.
     - **Who gives them**: the maker (roles up to their own rights, by
       the cap) and the route admins of the branch's routes. The shipped
       roles serve: *viewer* (see the branch and its page), *designer*
       (work on it), *checker* (review: approve or reject). No new
       permission: merging needs edit on what the merge changes in each
       route's main, or, on a protected or built route, its approval
       (question 11).
     - **Approval per route**: each protected or built route the branch
       covers or reaches needs an approval by someone with *review* on
       that route, never the author (four eyes, as today). Approvals are
       per (branch, route, route head): a later commit lapses only the
       approvals of the routes whose part changed — each route's part is
       its own tree, a shared tower's change in both.
     - **Widened**: the members' grants are **not** extended to the new
       route; the widener is asked, member by member, and a tick needs
       someone who may give rights on that route (on the safe side: a
       contractor given a branch over route A gets nothing on route B by
       it).
     - **Seen**: a branch, its page and its overlaps are seen by whoever
       sees one of its routes (so that overlaps can be seen), its objects
       as far as their rights let (question 10).
     - **Audit**: made, widened, narrowed, members and grants, submitted,
       approved or rejected per route, merged (all or a route), kept as a
       stage, dropped — in the network's audit; on the desktop in the
       review notes and the operation log.
     - **Tests**: property tests over random branches, roles and
       assignments — no command on a branch without its rule; a branch
       grant never allows anything on main or another branch; a widening
       never extends a grant; no outgoing page or message names a hidden
       object. The security review gets a section before real data.
     - **The desktop**: its three roles and edit grants stay; a grant may
       name a branch (`ohl project grant … --branch NAME`); reviews name
       the routes they need approved.
  7. **What users see.**
     - **OHL-Design, Versions menu**: *Working on: branch X (routes A, B)
       · N uncommitted changes*; *Branches…* (each with its routes
       covered and reached, maker, state, overlaps, last change); *New
       branch…* (from the mains of the routes ticked — the working set's
       by default —, a tag or another branch); *Widen to route…*; *What
       this branch changes…*; *Bring in changes…*; *Submit for review…*
       (the routes needing approval and their checkers shown); *Merge…*
       (all at once, or route by route where the groups allow, each with
       the page before); *Members and rights…*; *History…* (by route, by
       change, by branch); *Tags…* per route; the offline copy as now.
       The status bar says the branch and its routes.
     - **OHL-Server**: the Routes page gains each route's history, tags,
       protected and built; a **Branches** page (every branch, its routes,
       maker, state, approvals waiting per route, overlaps; its page; its
       members with "what changes" before saving); the map's overlay of a
       branch's changes; the audit filtered by branch.
     - **Command line**: `ohl project branch NAME --route A --route B`,
       `--widen`, `--narrow`, `branch-summary`, `merge --route`, `ohl
       network branches`, `ohl network rights … --branch`.
  8. **Formats and migration.**
     - **The desktop `.ohl`**: session schema 6 → 7, additive —
       `vc_revision.route` (none: the file's history of before the step),
       `vc_change`, `vc_ref` keyed by route and name, `vc_branch` (routes
       covered, bases, parent, state), approvals per route beside
       `vc_review`, the edit grants' branch. An older build refuses a file
       of schema 7 ("newer than supported"), as at every step; a read-only
       open of an older file upgrades a copy in memory, as today. The
       line file's version step of C3 (routes' own parameters) is apart;
       both are best in the same release.
     - **Route histories derived from the old history** (recommended,
       question 9): every old revision becomes a route revision on each
       route whose objects changed against its first parent (merges with
       their parents mapped), the route trees made from the old trees'
       entries — no object copied, every blob shared; old revision ids
       kept as names (history, diff, *new branch from it*); an old tag a
       tag on each route and a network snapshot of the same name; each
       project line a branch covering every route of the file, its bases
       the derived revisions of its base; reviews kept, needing every
       route. Tested: every old state rebuilt from its route revisions
       equals the old tree, bit for bit; every file of today opens.
     - **A network**: a network schema step (additive) with the same
       tables; the derivation runs in C8's migration (each line's
       history → its routes'), `BranchScope` → branches, teams → branch
       grants with the role *designer*, offline exports recorded by their
       route revisions.
  9. **The country-wide model's phases this changes.** C1, C2, C5, C7 and
     C11 unchanged. **C3**: each route's parameters an object of the
     route (so its history keeps them). **C4** (exports and the work
     coming back): an export records the **route revisions** of its
     routes and the file carries their histories (the ids the
     network's), so the work coming back is branches covering the exported
     routes with those revisions as bases — "one branch per project line"
     (decided) kept, the descent checked route by route; built after R2.
     **C6** (history and versions in one model) **replaced** by R1 and R2
     (its log's routes, history by route, a route's tag and rollback,
     reviews per built route all in them). **C8**: the derivation and the
     branches' migration added (R7). **C9**: the Versions menu and
     OHL-Server's pages as item 7 (R6). **C10**: R8's measures added.
     The order: C1 → C2 → C3 → **R1 → R2 → R3 → R4 → R5** → C4 → C5 → C7
     → C8 with R7 → C9 with R6 → C10 with R8 → C11 if needed.
  10. **The real project's cases** (read-only, locally; the counts
      private), each placed: two Y connections where a route's tower
      carries a branch route's wires (item 3: the tower on both routes;
      a work replacing it covers both — item 4); a substation portal
      ending two routes (a tower shared by them); circuits running on two
      routes (item 3); work files that each change their own route and
      reach one or two others (item 4: covered and reached); a temporary
      by-pass over three routes with a circuit out of service meanwhile
      (item 4: a stage kept, not merged); a variant of a few towers
      beside a route's larger work (item 4: alternatives, overlaps);
      towers replaced by new ids, the same shared tower replaced in two
      works (item 4: overlaps by place; item 5: replacements); crossed
      lines and roads modelled as structures and wires for the clearance
      checks (item 3: the model's history unless within a route's reach;
      question 14); new wire types in every work (item 5: library
      requests; question 12); work files made in another program, each a
      whole dated copy of its route's project rather than a branch of it
      (question 16: imported as branches).
  11. **Phases** (sizes as above; each checked, documented and approved
      before the next):
      - [ ] R0 Decisions (S): the questions below.
      - [ ] R1 Route histories (L): route revisions, changes, the shared
        objects' rule, the model's history, tags per route, network
        snapshots, the log's routes; desktop schema 7 and the derivation;
        both stores; the apps kept working. Tested: old states rebuilt to
        the bit, the shared-object property, every file of today opens.
        Measured: a commit of one route ≤ 0.10 s and of a shared tower
        (two routes) ≤ 0.2 s on the 12 000-pylon synthetic country; a
        desktop file of 1 000 revisions derived in < 30 s; the extra tree
        entries of shared objects counted.
      - [ ] R2 Branches over routes (L): covered and reached, bases per
        route, others read live, widen and narrow, commit, bring in, merge
        all at once and by group, stages and stages kept, alternatives
        compared, the overlap index. Tested: on random edits, a merge over
        routes gives the state today's whole-model merge gives (the
        oracle); nothing stored but rows. Measured: a merge of 100 changes
        over three routes ≤ 0.5 s.
      - [ ] R3 What this branch changes (M): the page from the rows, its
        updates, impact and checks on demand, HTML and JSON; the targets of
        item 5.
      - [ ] R4 Rights on branches (M): the branch scope and target, the
        cap, widening, approvals per route, audit, property tests, the
        security review's section.
      - [ ] R5 On the server (M): the network schema step, protocol
        messages additive, the authority's refs per route, replicas, the
        map overlay; then C4 on route revisions.
      - [ ] R6 The apps (M, with C9): item 7, the user guide, help pages,
        the data model.
      - [ ] R7 The network's migration (M, in C8).
      - [ ] R8 Measured again (S, in C10).
      **Reused unchanged**: the content store (blobs by hash), the trie
      trees, the merge engine on a state, library entry-by-entry merges,
      the shared towers' rules, the reference and place indexes, the
      engineering impact, the performed-check reports, bundles, the
      rights' one function and its filter.
  12. **Risks**: the shared objects' rule is new and central (one change
      over all routes, a property test, every merge validated whole);
      objects drifting between routes by edits (listed in the histories);
      a circuit or structure group on many routes needing edit on each
      (item 3; network admins for network-wide ones); a merge group
      worked out wrongly (a partial merge validated, else refused); a
      branch reading other routes live sees their changes at once (said
      on its page); delegation through the cap read at each use (a cost
      of one more lookup, measured in R4); the desktop format step (older
      builds refuse a file of schema 7).
  13. **Open questions** (asked 2026-12-09; the recommendation after the
      arrow):
      1. Route histories — each route its own main, revisions and tags —
         replace the one history filtered by route of *One country-wide
         model* (its question 13; the log stays one, undo per user)? → yes:
         it is what the request asks, and an exported route then keeps
         the network's revision ids.
      2. An object on several routes (a tower at a connection, a section
         on two routes, a circuit, a system, a structure group) recorded on
         each of its routes and changed in one change over all of them,
         rather than in a separate history of shared objects? → yes: a
         route's state stays one tree; the value is stored once.
      3. Objects of no route, and on the desktop the library files and the
         file's settings, in a model history of their own? → yes.
      4. A branch reads the routes it does not cover as their mains are
         now, not as at its base? → yes: nothing goes stale where the
         branch does not work; bring in for its own routes.
      5. Merged back all at once by default; route by route only for a
         merge group of its own? → yes.
      6. A stage merged into the mains only after its parent or with it as
         one change; a branch may be kept as a stage (never merged, closed
         with a tag)? → yes.
      7. A grant scoped to a branch: work on that branch only, capped by
         the giver's rights read at each use (route and network admins
         uncapped)? → yes.
      8. Widening a branch never extends its members' grants unless
         someone who may give rights on the new route ticks them? → yes.
      9. Route histories derived from the whole old history (desktop files
         and the network's models), rather than started at the step with
         the old history kept as an archive? → derived (continuity; old
         branches merge as before); started at the step only if the
         derivation misses its time target.
      10. A branch and its page seen by whoever sees one of its routes
          (hidden objects counted, not named); no private branches for
          now? → yes: overlaps must be visible to be avoided.
      11. No new permission: merging needs edit on what the merge changes
          in each main, or the route's approval where it is protected or
          built? → yes.
      12. A branch using a library entry not yet released by the network
          merges only after the entry's release (its page says "waiting
          for the library")? → yes: the libraries are enforced for the
          network (the country-wide model's new
          question 6).
      13. Overlaps told to the second branch's maker at the edit, listed on
          both pages, never blocking (no reservation of objects by a
          branch)? → yes; reservations only if asked later.
      14. Objects modelled only for a check (a crossed line or road drawn
          as structures and wires) belong to the route whose reach they lie
          in, else to the model's history, and are counted apart on the
          page? → yes.
      15. The order: R1–R5 after C3 and before C4; C6 replaced; C4 built
          on route revisions? → yes.
      16. A work file made outside OpenOHL — a dated project of a route in
          another program, brought in through an importer — taken in as a
          **branch** over the routes it changes (its base the routes'
          mains at the import, or a tag the user picks; objects matched by
          their ids; never new routes), beside C4's files coming back from
          an export (whose rule — descending from the export, else refused —
          stays)? → yes: designs are still made that way, and their pages
          then show what they imply before anything is merged.

      **Decision (2026-12-09):** "1 yes 2 yes 3 yes 4 yes 5 yes 6 yes 7 yes
      8 yes 9 yes 10 yes 11 yes 12 yes 13 yes 14 yes 15 ok 16 yes" — the
      plan **approved**, questions 1–16 as recommended. Built phase by
      phase in the order of question 15 (after C3; C2 waits for C1's
      questions 1–5). Added the same day: "Also for the "working on" tab
      it should allow to pick routes but not all of a model and the
      calculations are performed on the object of the chosen routes and
      not the whole model. This is in the goal to reduce how many infos
      show on the lists at once for pylons and other things and also limit
      the reach of calculations. Of course circuit dependent calculations
      are done in a different way." — item 14.
  14. **Working on chosen routes** (asked 2026-12-09, above; **built
      2026-12-10 as phase W**, in active development, not approved yet —
      below the questions). *Working on* picks **routes** — one, several, never
      necessarily the whole model; a branch's covered routes by default,
      narrowed or widened by the user (widening the branch itself stays
      item 4's *Widen to route…*).
      - **Lists** (structures, sections, spans, wires, strings, objects,
        result tables, check windows' rows) show only the chosen routes'
        objects; the views draw the other routes faded (a tick hides them).
        A count says how many objects are left out.
      - **Calculations** run on the chosen routes' objects only: sections
        strung, structure loads and checks, clearances, drawings, reports.
        A result says the routes it covers.
      - **Circuit-dependent calculations** (fields, induced voltages,
        phase arrangement, a circuit's loads and losses) run on the whole
        circuit over every route it is on, the other routes' parts read,
        never edited.
      - **Kept on the safe side** (questions 17–18): a check that needs
        what is near — clearances to other wires and objects, crossings,
        fields — reads the objects of the routes not chosen within the
        check's own reach (phase 10's reach, as the server's scoped checks
        do) as read-only context, and says which it read; a shared tower
        on a chosen route carries the loads of the other routes' sections
        hanging on it.
      - The same on the desktop and the server (the server's working set
        by routes, phases 10 and 12, is this on the network). Phase **W**
        (M), after C2 (routes in the model) and before R1, desktop and
        server; measured: list and view times on the 12 000-pylon country
        with one route chosen against all.
      Open questions (asked 2026-12-09; the recommendation after the
      arrow):
      17. Checks needing what is near read the routes not chosen within
          each check's reach, read-only, rather than only the chosen
          routes? → yes: otherwise a clearance to a line next to the
          chosen one would be missed (not on the safe side).
      18. A tower shared with a route not chosen carries that route's
          sections' loads (read, not solved again where their results are
          current)? → yes: the tower's checks must see every wire on it.
      19. Phase W built after C2 and before R1 (it needs routes in the
          model, not route histories)? → yes.
      **Decision (2026-12-10):** "Unless it's very critical go ahead with
      recommendations" — questions 17–19 as recommended. **Built
      2026-12-10** ([Working on chosen routes](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/working-on.md),
      [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/scoped-checks.md#working-on-chosen-routes-on-the-desktop),
      [performance](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#working-on-chosen-routes-phase-w-2026-12-10)):
      OHL-Design's View › Working on picks routes (a tick list; every route
      = the whole line), the tables and check windows' scope menus keep to
      their objects and count the rows left out, the 3D view and the plan
      draw the others faded or hide them (hidden: not clicked either);
      wire clearances read the other routes' sections within the rules'
      reach as targets (findings equal the whole line's, to the bit;
      a wire outside its assumed bound said NOT ON THE SAFE SIDE),
      structure loads at level 2 solve the part the routes' structures
      read, every route's sections on them included (equal to the bit),
      at levels 3 and 4 the whole line; the fields read every wire within
      their distance; each result names its routes. On the network the
      working set of routes and the server's scoped checks (phases 10, 12)
      are this already, tested on one model of the synthetic country. Not
      built: a branch's covered routes as the default (with R2). The
      desktop file format unchanged (the choice is a view setting).
      Open questions (asked 2026-12-10; the recommendation after the
      arrow):
      24. Structure loads at calculation levels 3 and 4 with routes chosen:
          keep solving the whole line (the only part giving the same loads:
          flexible towers couple every section), rather than a part of the
          line around the routes with the difference said? → keep the whole
          line; a part only if measured times on a country make it needed,
          and then said NOT ON THE SAFE SIDE until its difference is bounded.
      25. On the desktop the other routes' sections a shared tower carries
          are solved again with the routes' (the desktop keeps no loads of
          them); on the network they are read from the stored results once
          the route histories (R1–R5) keep them current? → yes.
      26. A check's results run before the choice changed keep their rows
          (each result names the routes it covered) rather than being
          filtered by the new choice; a new run follows the new choice? →
          yes: a result is never changed after its run, only marked out of
          date.
      27. On a country-size desktop line the lists and views stay slow
          where each row or wire looks things up over the whole line
          (measured at 12 000 pylons on one route: the sections' and
          strings' rows 8–16 s, the 3D wires' styles minutes; the whole
          tables 13–146 s): profile them and index those lookups once per
          line version (the app's own code, no core change; the same rows,
          tested equal)? → yes, as a part of its own after phase W, before
          R1: a choice of routes should make the lists quick.
  15. **A branch from an area of work** (asked 2026-12-09: "Also on the
      server I would like to be able to define an area of work to create a
      new branch an it would stop at the nearest tension pylons outside of
      the area for each route included."; planned, not built). *New
      branch from an area…*: the user draws a polygon on the map (OHL-Server's
      map, whose drawn regions exist since stage C, and OHL-Design's plan
      view on a network) or loads one from a GeoJSON file.
      - **Routes included**: every route with a section crossing or lying
        in the area.
      - **The stretch of each route**: from the nearest **tension pylon
        outside the area** before it to the nearest one after it (a
        route's end where there is none) — always whole sections, tension
        to tension, as the export's perimeter rule (*One country-wide
        model*, item 6) keeps them. A branch then covers **stretches of
        routes**, not only whole routes: item 4's covered routes become
        covered stretches (a whole route is the stretch from its one end
        to the other).
      - **Outside its stretches** the branch reads the routes as their
        mains are now (question 4), read-only; an edit there is refused
        with *Widen…* offered — to the next tension pylon, or to a drawn
        area again.
      - **The tension pylons at the ends**: in the branch; an edit that
        moves what hangs on the section beyond (its position, an
        attachment point, a string) widens the stretch to the next tension
        pylon first, asked (question 22).
      - **The area is kept with the branch**: drawn on its page and map;
        lists and calculations of *Working on* (item 14) default to its
        stretches, with question 17's reach read around them.
      - **Rights**: making a branch from an area needs the right to make a
        branch on each stretch included; the area may also be the region
        of the branch's grants (phase 7's region scopes).
      - Phases: in R2 (stretches) and R5/R6 (the server's and the apps'
        windows); measured: an area of 50 km² on the 12 000-pylon country
        worked out in < 1 s.
      - Checked on the real project's temporary by-pass (read-only,
        locally): an area of about 1.3 × 1.3 km gives three routes cut
        into stretches of 4, 3 and 2 spans (the fourth route not
        included) — the routes the work covers by hand, but its overlaps
        with the other works only where they really touch.
      Open questions (asked 2026-12-09; the recommendation after the
      arrow):
      20. A branch covers stretches of routes (tension to tension), not
          only whole routes, its page and overlaps worked out by stretch?
          → yes: two works on one long route then do not overlap where
          they do not touch.
      21. A route included when one of its sections crosses or lies in
          the area (a route only passing near it is read as context, not
          included)? → yes.
      22. An edit at an end tension pylon that changes the section beyond
          widens the stretch to the next tension pylon, asked first, rather
          than being refused? → yes: the section beyond must be strung
          again with the change (on the safe side).
      23. Drawn on both OHL-Server's map and OHL-Design's plan view (on a
          network; on a desktop file the same with its routes)? → yes.
      **Decision (2026-12-10):** "Ok go ahead" (after the by-pass example)
      — questions 20–23 as recommended; questions 17–19 (item 14) taken as
      recommended under the standing direction "Unless it's very critical
      go ahead with recommendations". Built in the order of question 15
      and 19: C2, then W, C3, R1–R5.

Later: point clouds, backgrounds and terrain tiles in PostgreSQL, served
by tile (the merge of twin towers dropped, decided 2026-11-25: twins stay
as they are — replaced on 2026-12-09: in the one country-wide model,
twins are merged with a network admin's confirmation, above). A first usable
milestone (a country in the database, users moving about and editing
their routes, checks on the working set said "neighbours not pulled in")
comes after phase 6 with 7 and 8; phase 10 brings the full checks.

**OHL-Server, an app for admins** (plan of 2026-11-18; asked: "Can we
have the server running in its own app which would allow for the gestion
of the roles and an overview map of the model inside but very simplified
mostly oriented for admin? This is a plan to define and not already start
on"). **Decision (2026-11-28):** ("go with the admin app i'll build a
physical server first before we test it"): the seven questions below
taken as recommended. **Stages A and B built
2026-11-28, in active development, not approved yet**
([OHL-Server](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/user-guide/ohl-server.md),
[the admin messages](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/server-security-review.md#the-admin-messages-2026-11-28));
**Stages C–F started 2026-11-28** (decided: "go with the admin app"),
with questions 1 (an own tile server as a background) and 8 (a
polygon drawn on the map as a scope) of stages A–B taken into C; **built
2026-11-28, in active development, not approved yet**
([the admin messages of C–F](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/server-security-review.md#the-admin-messages-of-stages-c-to-f-2026-11-28)). A third application, for
admins only (no engineering editing, no 3D, no checks run from it), in
two modes: *host* (the server inside the app, for a small office or a
test; closing asks first) and *connect* (to a headless server, the
production way; the app is never needed for the server to run). Its
pages: Overview; a simplified 2D map (routes by voltage, owner or state,
structures as dots past a zoom, shared towers; overlays of assignments,
working sets in use, locks, stale results; no background by default);
Users and groups; Roles (the permission matrix); Assignments (the scope
picked on the map, in a tree or in the library list; "what changes"
before saving); See as user (the server's own filter); Lines (export one
model, import with its report); Libraries (locks, maintainers, requests,
releases); Audit (append-only, to CSV); Operations (backups, the restore
drill, migrations, the log, sessions, settings). It talks to the server's
protocol only, never to the database; every admin action audited. Stages
with the server's phases: A after 5 (the app, both modes, Overview,
Operations, the map), B with 7 (the rights pages, replacing the admin
window planned inside OHL-Design), C with 8, D with 9, E the Lines page,
F with 13.
> **Decision (2026-11-28):** each question (asked 2026-11-18) taken as
> recommended.
> 1. A desktop app or a page in the browser? → a desktop app. 2. Host and
> connect modes, or connect only? → both. 3. Who may open it? → network
> admins, line admins (their lines), library maintainers (their
> libraries). 4. Anything editable on the map? → no, read-only. 5. The
> map's background? → none by default; region outlines the admin
> imports; optionally an own tile server. 6. The admin rights in
> OHL-Design today? → kept for a project hosted from a file; for the
> database server only in OHL-Server. 7. When? → stages A–F with the
> server's phases, A after phase 5.

Built 2026-11-28 (stages A and B, in active development, not approved
yet): the app `apps/server/ohl-server-app` (`ohl-server-app`, window
"OHL-Server"; one boundary, its own integration tests), in host mode
(the server in the app on a PostgreSQL the admin names, with `ohl
network serve`'s connection settings; closing asks first and names who
is connected) and connect mode (an invitation or the OIDC sign-in, the
token in memory only); Overview (version, schema, protocol, uptime,
users, working sets, the queue, the last backup and its age, warnings),
Operations (backups made and drilled, migrations, the log, sessions with
"let go", settings read-only), the map (routes by voltage, owner or
state, shared towers, structures past a zoom, overlays, GeoJSON region
outlines kept on the admin's computer, no background), Users and groups
(invitations expiring, reissue, disable, groups), Roles (the permission
matrix, shipped roles read-only), Assignments (scope in the tree, the
library list or on the map; "what changes" before saving), See as user.
**The server's admin messages** (`ClientMsg::Admin`, additive, protocol 3
kept; every one checked by the rights' one function, every change,
refusal and see-as audited); `ohl network serve --backup-dir`,
`--drill-database`. Measured on the 12 000-pylon synthetic country: see
[performance](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#ohl-server-the-admin-app-2026-11-28).
> **Open questions** (asked 2026-11-28; the recommendation after the arrow)
> 1. A background from an own tile server: not built — tiles
> must be in the network's coordinate system (a WMS-like GetMap URL in
> that system, no third-party default)? → build it in stage C as a URL
> setting of the app, off by default. 2. Reads that change nothing
> (overview, map, sessions, log — refreshed every few seconds) are not
> audited; changes, refusals and every "see as" are? → yes, as built.
> 3. The full restore drill needs an empty drill database
> (`--drill-database`); after a drill it holds the backup and the next
> drill is refused until the IT empties it — should the server empty it
> itself? → no, as built (a wrong setting can never wipe a database).
> 4. Backups from the app go only into the server's own backup folder
> (`--backup-dir`), never a path the app names? → yes, as built.
> 5. A route's voltage and owner on the map are its line's (the highest
> nominal voltage, the first owner given) until routes name their
> systems? → yes, as built. 6. Line admins and library maintainers see
> the Overview's program, uptime and counts of what they see (no names,
> no backups)? → yes, as built. 7. Migrations: the server migrates at its
> start (with a recent backup); the app shows the state and has no
> Migrate button of its own? → yes, as built. 8. Scopes on the map: a
> route, a structure, or the view's rectangle as a region; a drawn
> polygon? → add drawing in stage C if wanted. 9. An invitation made in
> the app is shown once to the network admin, kept nowhere? → yes, as
> built. 10. A library maintainer (review and lock on a library, no
> manage rights) opens the app read-only for now; giving rights on a
> library stays with who manages rights there? → yes, as built; their
> Libraries page comes with stage D.

Built 2026-11-28 (stages C to F, in active development, not approved
yet): admin messages version 2 (additive, protocol 3 kept; the app hides
the new pages on a server of version 1). **C**: the Shared towers page
(towers on two routes or more, their routes and stale marks, who may
edit one; a line's twin towers, shown never merged); on the map a polygon
drawn as an assignment's region (a region whose edges cross refused by
the scope's own check) and an own map server as a background (a
URL template in the network's coordinates, empty and off by default).
**D**: the Libraries page (each kind's lock, maintainers, files, entries,
releases, withdrawn entries; the requests; which lines pin which
release; the use index); maintainers grant, refuse with a reason,
release, withdraw and lock their libraries; Update library pins as a
proposal, then carried out. **E**: the Lines page; one line exported on
the server's exports' thread and fetched in pieces, a project file
uploaded in pieces and imported as a new line with its report, served at
once. **F**: the Audit page (filtered by who, what, scope and when,
paged, to CSV), the OIDC identities on the Users page, explain on the See
as page, network settings changed. A connection let go because its
user's rights changed is joined again at once. Measured on the 12 000-pylon
synthetic country: see
[performance](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#ohl-server-stages-c-to-f-2026-11-28).
> **Open questions** (asked 2026-11-28; the recommendation after the arrow)
> 1. The background is one image of the view from an own server
> (WMS-like, re-asked when the view rests), not a tile pyramid? → yes
> for now; tiles when a real server shows one image is too slow.
> 2. The import runs on the server's authority (it needs the network's
> writer): other users wait for it (seconds for a line)? → yes, as
> built; off the authority needs a second writer, not worth it yet.
> 3. The importer is let go after their own import (their rights
> changed: the file's users join the line) and the app joins again at
> once? → yes, as built (the server's rule kept, not weakened).
> 4. The Audit page for network admins only, reading it not audited, a
> CSV export not audited either? → yes, as built (as `ohl network
> rights audit`); a line admin's audit of their lines later if wanted.
> 5. Who may edit a shared tower is shown to network admins and line
> admins of its line? → yes, as built.
> 6. The admin app's library changes are the maintainers' commands only
> (lock, grant, refuse, release, withdraw, restore): files are put and
> entries asked for in OHL-Design? → yes, as built.
> 7. A refusal of a library request needs a reason in the admin app (the
> store takes an empty note)? → yes, as built; the store may require it
> too.
> 8. The pieces of a file are paced apart (32 a second, 512 KB each: 16
> MB/s per connection), files up to 8 GB, two per connection? → yes, as
> built.
> 9. A region drawn concave is outlined only (filled when convex)? →
> yes, as built (the fill is a sketch).
> 10. Explain and the network settings sit on the See as and Operations
> pages, the identities on the Users page (no page of their own)? → yes,
> as built.

Built 2026-12-08 (the help review's network questions V1-1 to V1-4,
[decisions](docs/development/decisions.md#2026-12-08-built-the-network-windows-questions-of-the-help-review-as-recommended-o17);
in active development, not approved yet): OHL-Design asks before
hosting stops (the Stop hosting window, naming who is connected); the
Roles page on a network lists the user's own assignments (protocol
question `my_rights`, admin messages version 3); a joined copy worked on
offline is kept beside it under a dated name before a join replaces it;
the Working set window's note says what its check windows do not pull
in.

**The plugin set** (decided and built 2026-12-08,
[decisions](docs/development/decisions.md#2026-12-08-decided-and-built-the-plugin-set-o17);
in active development, not approved yet).
> **Decision (2026-12-08):** "Okay start with version check first before
> we can install anything on the server. The server should not allow
> someone with the wrong plugin or plugin versions". And: "Point 3 is
> kept for later" — sandboxed plugins installed by an admin and run on
> the server.

- [x] The required plugin set (name, version, content hash, what names
  it) kept with a served project and with each network line, proposed
  from what the project names, changed only by an admin (OHL-Design's
  People page when hosting, OHL-Server's Plugins page, `ohl network
  plugins`; in the audit); checked at every join (protocol 4, additive;
  admin messages 4): missing, other version or other build refused with
  each plugin listed; a set changed makes who stops matching read-only,
  never disconnected; an edit naming a plugin outside the set refused for
  everyone; an offline working set's return refused when worked on with
  other plugins. [User guide](docs/user-guide/server.md#the-plugin-set).
- [x] *2026-12-09 (question 1, decided as recommended):* `ohl network
  offline-bundle` records the installed plugins the set requires before
  writing the bundle, as OHL-Design does.
- [ ] **Later, its own plan first** (not built): plugins run on the server
  — sandboxed, installed by an admin — so that a network's computations
  can run there with the set's plugins.

### O46. The tests' speed and a flaky PostgreSQL test
**Decision (2026-11-19):** "the server seems to have very long tests can they be
optimised?" **Decided 2026-11-19, first in the
[order](#next-in-order-decided-2026-11-19) with O42; built 2026-11-19, in
active development, not approved yet**
([the test scheme](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/postgresql.md#the-tests),
[timings](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/performance.md#the-tests-of-the-server-the-store-the-session-and-the-command-line-o46-2026-11-19)):
the flake was the writer's lock still held a moment after its connection
closed (1 run in 144 side by side), now waited for; ports made safe; one
cluster per test program, a database per test; the safety-volume test
11.5 s → 5.6 s (its 0.5 m mesh accepted 2026-11-19);
nothing removed or weakened. Decided 2026-11-19: the writer's lock is
released explicitly when its connection's last user goes (a server
started again at once is not refused; built, the wait kept as a safety
net); the server's sub-line test 5.9 s → 0.7 s with O42's lookups.
1. First, the flake: `schema_and_the_writers_lock` failed when other runs
   of the check ran at the same time — the PostgreSQL tests
   (`crates/ohl-store-pg/tests/common/mod.rs`) pick a free port by
   binding and releasing it, so two runs can take the same port or
   connect to the other run's cluster: start again on another port and
   check that the server's data directory is the test's own; proven with
   runs side by side.
2. One PostgreSQL cluster per test binary (started once, a database per
   test, stopped and deleted at the end, also after a failure), the tests
   as isolated and as strict.
3. The slow command-line safety-volume test (about 20 s): cheaper
   without testing less.
4. Every test of the server, the store, the session and the command line
   timed before and after (performance.md). No test removed or weakened.
5. (2026-11-19, with O44 J3–J4) OHL-Structure's quantities panel test
   (`quantities_ui_tests::the_panel_counts_says_and_keeps_the_factor`)
   failed now and then under load with "max_steps exceeded": the panel's
   and the 3D view's background threads each ask for a frame when done,
   which arrived in the middle of a run of frames. It now waits for them
   (their answers taken, two frames in a row) before running to rest,
   with a few more frames allowed for the menu's own run; what it checks
   unchanged. Built, in active development, not approved yet.

### O47. Version management, left from the work plan of 2026-11-10
- Merge plans made in the engine: the app rebuilds the plans for a
  revert, a review into another line and Bring in, and those copies skip
  the libraries check; made in the engine, that is fixed and Bring in
  gets its list of changes; with it "main has K newer" in the menu (the
  count exists). (S–M)
- A tower and its alignment point settled as one choice (a convenience;
  today's behaviour is safe). (M)
- The docs' screenshots of the Versions menu taken again.
> **Open questions (2026-11-10):** The "keep both" choice and servers:
> a shared server updated together with the app, or the app hides the
> choice when the server does not know it?

### O48. Two safety gaps closed: the climbing load on every member, a single subconductor of a bundle broken
2026-11-25. **Built, in active development (not approved yet).** Both
were said NOT ON THE SAFE SIDE before; both now end on the safe side,
measured and documented ([decision log](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/decisions.md),
[safe side](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/safe-side.md)).

1. **The climbing load on every member** (`[analysis] climbing_load`;
   [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/structures-fe.md#optional-checks-redundant-members-force-climbing-load)).
   Before, only members within 30° of the horizontal (our own limit, not
   ASCE 10-97 commentary C2.2's). Now every design-checked member but
   cables, whatever its slope: the vertical load's part across the member
   bends it, its part along it is taken whole in compression and amplifies
   the moment, against first yield; no format change, no setting (nothing
   left out). Measured: on 73 private lattice towers 1 204 more members
   over first yield (all between 30° and 50°), 140 fewer among the flat
   ones (the part across, cos θ); a few milliseconds per tower. Validation
   `structfe-021`.
2. **A single subconductor of a bundle broken** (`subconductors = k` of a
   broken wire, since 2026-11-11, solved with the broken ones gone; the
   tension of the wires left with them hanging was said not checked;
   [theory](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/theory/wirefe.md#some-subconductors-of-a-bundle-broken)).
   Now both readings are solved, each its own case — gone (the larger
   unbalance) and hanging in the spacers of the wires left (the larger
   tension of the wires left, +20 % on the benchmark, and the larger
   vertical loads, +30 %; on the example line made a twin bundle the
   dead-ends pull 10 % more hanging, the suspension structure next to the
   break more along the line gone) — wherever loads are computed; no format change,
   no plugin interface change. Which subconductor breaks does not change
   the loads (one wire per phase, a pinned string), so a case names how
   many, not which. Validation `brokenwire-006`, `007` (hand-checked).
   Still NOT ON THE SAFE SIDE, said in the case's notes: a set hung from
   two strings or more at separate points but modelled as one attachment
   point does not get the couple of the bundle's one-sided pull.

**Open questions** (each with a recommendation):

1. *Climbing, the flat members:* between 0° and 30° the bending is now
   cos θ of what it was (at most 13 % less at 30°), partly made up by the
   part along the member — 140 members of the private towers fell below
   first yield. Keep the exact parts, or take the larger of the old and
   the new check there? **Recommendation:** keep the exact parts — the
   commentary's load is vertical, and the part along the member is now
   counted, which the old check left out.
2. *Climbing, the ends' restraint:* the commentary allows the friction of
   tightened bolts to be counted; it is left out (simply supported:
   conservative), and 3 028 members of the private towers exceed first
   yield, mostly slender angles of 1.5 cm³. Offer the restraint as an
   option? **Recommendation:** not without a source for how much fixity
   tightened bolts give; until then keep simply supported and let the
   user raise the section or turn the check off with reason.
3. *A set on two strings:* a double tension string at two points of the
   structure, modelled as one point, misses the couple of a partial
   break. Give a set two attachment points (each string its own, the
   yoke's statics sharing the pull)? **Recommendation:** yes, as a later
   step of the strings' model (it also gives the strings' sharing in the
   intact cases); until then the note says to add the couple by hand.
4. *Both readings always:* a case with a partial break is solved twice
   (about twice its time). A field to choose one reading? **Recommendation:**
   no — both are needed for the safe side, and the cost is one section
   solve more per such case.
5. *Which subconductor:* not asked, since it gives the same loads in this
   model. Add it only with item 3 (where the side matters).
   **Recommendation:** as said, with item 3.
6. *The codes' plugins:* nothing in the plugin interface changes; a code's
   security case can write `subconductors = k` (format documented). The
   dynamic impact of a subconductor letting go stays the code's factor.
   **Recommendation:** nothing to do now.
> **Comment:**

## Proposed stages (to discuss)

5. **Towards 1.0** — validation report (O11), stable plugin SDK, plugin
   registry, translations (Phase 6 below).
6. **Further ahead** — OHL-Foundations, then OHL-Substations (Further ahead, below).

> **Comment:**

## Detailed record

### Phase 0 — Foundations
*Goal: a project people can contribute to.*

- [x] Choose license (see ADR-0001)
- [x] Choose tech stack: language, 3D engine (ADR-0002) — GUI toolkit deferred to Phase 3
- [x] Define the plugin / extension mechanism (ADR-0003)
- [x] Define the open project file format (ADR-0004)
- [x] Define the collaboration / session model (ADR-0005)
- [x] Define the rendering, LOD & streaming strategy (ADR-0006)
- [x] Cargo workspace layout, CI (clippy, tests, validation cases, docs; macOS, Windows and benchmarks in a full run), started by hand only
- [x] Python bindings skeleton (`ohl-py`, PyO3) and WASM plugin host skeleton
- [x] Performance benchmark harness (criterion) with a regression gate in a full CI run (more than 1.5× slower than the parent commit fails)
- [x] Units system (SI internally, US customary + SI at the I/O boundary)
- [x] Documentation site skeleton (theory manual + API reference)
- [x] Validation/benchmark framework (case format + reference results + tolerance reporting)
- [x] Contribution guide, code of conduct, governance, clean-room policy
- [x] Exit clauses: `ohl_core::budget` (iteration/time limits, cancellation), plugin time & memory limits, validation case time limits, CI job timeouts

**Deliverable:** empty-but-wired repo, CI green, ADRs accepted.

### The engine
*From Phase 2.*

- [x] `ohl-session`: project file (`.ohl`), validated commands, operation log, per-user undo/redo (content-based conflicts), admin rollback, roles, dirty tracking with **incremental re-solving** (`ohl-line::incremental`, `ohl_session::Live`: only the touched sections, identical to a full solve), `.ohl.json` import/export

### Shared user interface
*Added 2026-11-07.*

- [x] `ohl-ui`, one UI crate for OHL-Design and OHL-Structure (decided 2026-11-07; built, in active development (not approved yet)): text sizes and scroll bars, value fields, the UI scale, messages and long errors in a scroll box of one height, notices, long tables drawing only the rows in view, the SVG artwork, the glyph test's helpers; it depends on no model, engine or format crate ([A shared UI crate](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/ui-shared.md))
- [ ] The hotbar's drawing (slots, inventory, drag and drop) with the tools as a trait each application implements, and the check footer (Run/Stop, progress) once OHL-Structure has windows that run

### Plugins and SDK
*From Phases 2 and 4.*

- [x] Exporter/importer plugin interface (first formats: CSV, KML/KMZ; GeoJSON example plugin)
- [x] Design code plugins: NESC (ANSI C2), CSA C22.3, IEC 60826, EN 50341 (+ national NNAs), ASCE MOP 74, GO 95 — each as a separate plugin (a Swiss LeV plugin exists separately, not part of the public code) *(base: `code-plugin` world, `plugins/codes/*`, `ohl code`, Criteria › Design code; each code's method with every value from the user's parameter file — no code tables shipped; security / broken-wire and construction loads, NESC constant k and code-specific wind on structures still to come)*

### Formats and interop
*From Phase 5.*

- [x] Interop plugins: XML (LandXML + open OHL XML schema), KML/KMZ, IFC, Shapefile/GeoJSON/GeoPackage, CSV, XLSX; import of common neutral formats from other tools (DESIGN_GOALS §8) — base, built into `ohl-io` (written from the public specifications, no native GIS library): OHL XML (whole line, lossless, `docs/schema/ohl-line.xsd`), LandXML alignments + CgPoints (export; import of points/alignments), GeoJSON / zipped Shapefile / GeoPackage layers (structures, routes, wires per case with tensions and sag), IFC4 (structures as proxies with stick geometry, spans as cable segments, property sets), XLSX report tables; structures imported from CSV (mapped columns), GeoJSON, Shapefile and LandXML points along a route, into a line or a project as one command. Left for later: shapefile `.prj` / GeoPackage WKT for projected systems, GeoPackage spatial index, IFC georeferencing (`IfcMapConversion`) and solid geometry, curves of LandXML alignments (read as chords); DXF and PDF are written by `ohl drawing`, not as `ohl-io` formats

### Server and version control
*From Phases 3 and 5.*

- [x] **Server mode (pre-alpha)** (`ohl-server`, `ohl serve`, File › Host / Join): host a project, multiple users connect over LAN/Internet (QUIC, TLS pinned by the invitation), live change broadcast to replicas, presence (People page, plan markers), soft locks (Move window), per-user undo, roles & permissions (personal invitations; admins set roles), admin rollback (Edit › History) *(still open: optimistic prediction, chunk-based interest management, a WebSocket fallback for the application, OIDC)*
- [x] Collaboration (base, ADR-0010): edit grants per user or role limited to kinds, objects or a plan polygon, checked by the session for every command (so by the server too); review & approval of branches with protected branches; offline work as a branch carried back in a bundle and merged. Not yet: automatic sync of offline copies, custom roles, area grants drawn in the plan
- [x] **Git-like version control** of projects (base, ADR-0010): content-addressed revisions of the line and its libraries in the project file, history browser (Edit › Versions, `ohl project history`), diff field by field with engineering impact (touched sections solved on both sides: sag, tension, ground clearance), branches, three-way merge by object and field with conflicts settled per key, tags, revert; through the server's operations. Not yet: cherry-pick, visual diff in the views, history export for audit (DESIGN_GOALS §7)
- [x] Web client (WebGPU) joining server sessions — base: `ohl serve --web PORT` / File › Host this project (Web client), HTTPS + WebSocket with the same codes and roles; 3D (WebGPU, Canvas2D fallback), plan and profile of the line with wires solved on the server (one weather case), selection, presence, live operation log; designers move structures. Not yet: terrain/point clouds, weather choice, other edits

### Server and version control — more capabilities
- [ ] **Server**: more editing through the web client (structures, strings, sections), terrain and point clouds in the web client, several projects per server, accounts and roles managed in the app, presence and locks per object, a server log and backups *(the country server and OHL-Server, O17, take most of these)*
- [ ] **Version control**: cherry-pick, visual diffs in the views, history export for audits, revision comparison of results (sag, clearances, loads), automatic sync of offline copies, custom roles, area grants drawn in the plan

### Phase 6 — Ecosystem & 1.0
- [ ] Stable plugin SDK (semantic versioning, compatibility guarantees) — GitHub issue #34
  *(2026-11-07, built, in active development (not approved yet)): the
  versioning rules written down
  ([ADR-0012](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/adr/0012-plugin-interface-versions.md),
  proposed); a compatibility guard (the 0.3 interface frozen and compared
  on every check, one plugin of each world kept as built and loaded by the
  tests); `ohl plugin new` (a plugin of any kind from a template, built
  outside the repository), `ohl plugin check`, `ohl plugin wit`, `ohl
  plugin points`. Still open: 1.0 itself, and how long the host loads the
  previous major version from then.*
- [ ] Plugin registry / index — GitHub issue #34
- [ ] Complete theory manual and validation report — GitHub issue #35 *(2026-11-13: 27 theory pages and 255 validation cases; 2026-11-17: 274 validation cases, a report from `ohl validate --report`; 2026-11-18: 277; 2026-11-29: 321; not complete)*
- [ ] Translations (i18n) *(to answer, from the equivalence review of
  2026-11-14: which languages first — French, German and Italian for
  Switzerland? — and the theory pages too, or only the user interface?)*
- [ ] Public release, governance model, maintainers team
- [ ] The Windows installer (its files and the draft-release workflow,
  2026-11-11, never built or run on Windows;
  [releases](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/releases.md#the-windows-installer)) —
  to decide: the applications without their console window, the icon in
  the executables, *Add the ohl command line to PATH* ticked by default.

### Cross-cutting (every phase)
- Validation cases for every calculation, with references
- Theory documentation written alongside the code
- Performance benchmarks against the targets in DESIGN_GOALS.md (large lines: 500+ structures, LiDAR with 10⁹ points); regressions fail a full CI run
- UX reviews with practising line engineers
- Backwards compatibility of the project file format (versioned schema + migrations)

### Further ahead
*Two further applications on the same engine, added (2026-10-18), in this order. Neither is started.*

1. [ ] **OHL-Foundations** — the foundations of the structures: foundation types per structure (pad and chimney, piles, rock anchors, pole embedment…), their data in their own library files, the loads the structure checks give (level 1 and up) on them, checks by the user's code parameters (uplift, compression, overturning, sliding), bill of materials and costs; the structure's `height_adjust` linked to the foundation's reveal
2. [ ] **OHL-Substations** — substations, where lines end: gantries, busbars and equipment

> **Comment:**
