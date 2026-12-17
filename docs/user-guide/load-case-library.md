# The Load cases library

*Built, in active development (not approved yet).* **Project › Structures ›
Load cases…** in OHL-Design (until 2026-11-15 Project › Criteria › Load
cases library) edits the project's **load case file** (`.ohllc`): the
cases the structures are checked in — the weather on the wires, the
wires' condition, broken or removed wires, ice and wind on single spans,
the wind, ice and snow on the structures' own bodies, the load factors
— and **which structures take each case**. The file and its fields are
described in [Load cases and structure loads](loads.md#load-case-files-ohllc);
the loads the cases give, in the [Structure loads window](structure-loads-window.md)
and the [theory of the structure loads](../theory/structure-loads.md).

The page shows the file as a **form** (**Request:** "design it so that
it's easy to understand and use for a human"): the cases on the left,
the case picked on the right in nine plain sections. **Fields (expert)**
shows the same file field by field, comments kept.

![The Load cases page as a floating window on the example line: its Load cases library: user guide button, the file load-cases.ohllc with Save, Browse…, New file… and Export…; Form chosen and Fields (expert); on the left Add, Duplicate, Delete, Rename, Add the default cases… and the cases everyday, wind (picked) and ice; on the right the case "wind": 1 Weather with the weather case high wind and the wires as strung, 2 Wind on the wires as the weather case from the right (90°), 3 Wires removed and wires broken with the spans of S1 and S2 as ticks](../images/loads/load-case-library-1.png)

*The example line's case "wind": sections 1 to 3.*

![The same case further down: 5 Wind on the structures, the weather case's 600 Pa, as the wires from the right (90°), own factor unticked with the transverse factor 1.4 greyed giving 840 Pa on the bodies; 6 Ice and snow on the structures, default (none here), Snow on the structures unticked; 7 Factors with vertical 1, transverse 1.4, longitudinal 1, strength φ 1 and Use local conditions unticked; 8 Tags and description beginning](../images/loads/load-case-library-2.png)

*Sections 5 to 7 (section 4, Ice and wind on single spans, has no rule in this case: **Add a rule** above it).*

![The end of the case: 8 Tags and description (tags example, description high wind, factored), and 9 Applies to with "Taken by 7 of 7 structure(s)", a search field, All, None, Invert and the seven structures ticked, each "in no group: every case", and Add the 0 selected greyed below](../images/loads/load-case-library-3.png)

*Tags, description and **Applies to**: every structure of the example
line takes the case (no group yet).*

![A structure with its loads: the vertical V, transverse T across the line and longitudinal L along it at an attachment point, the factors of section 7 multiplying each component; the wind on the structure body from a direction; a broken span; ice and wind on the spans behind only](../images/loads/load-case-parts.svg)

*What each section of a case acts on.*

## The page's own controls

| Control | What it does |
|---|---|
| file (list) | The load case files of the project (and the one the model reads). [Library editors](desktop-app.md#library-editors) says how files are picked, browsed and made. |
| **Save** | Writes the form to the file — in a project, one change of the project, undone as one. Greyed while nothing changed. |
| **Browse…** / **New file…** / **Export…** | Another file (in a project: copied in), a new empty file, a copy to share. |
| **Form** / **Fields (expert)** | The form below, or the file's fields as written (comments kept). A file written from the form keeps no comments. |
| **Load cases library: user guide ↗** | Opens this page. |

Why the file does not check is said above the case, in a box of its own
height. The form writes the file with OpenOHL's own writer, at the
lowest file version its cases need.

## The cases (left)

| Control | What it does |
|---|---|
| **Add** | A new case *new case*: the first weather case of the project, every factor 1. |
| **Duplicate** | A copy of the case picked, under a new name, after it. |
| **Delete** | Takes the case picked away. Its hover names the structure groups that tick it: deleted, their structures are not checked in it (said in the usage table and the Structures table, never silently). |
| **Rename** | Another name: in a project, in the file, in every structure group ticking it and in its own list (Applies to), one change, undone as one. With unsaved changes on the page, save or discard them first. A file outside a project: the file only. Below the list: **new name**, **OK** (greyed, with why, for an empty or taken name) and **Cancel**. |
| **Add the default cases…** | Lists OpenOHL's [default load cases](loads.md#the-default-load-cases) the file lacks (by name; a case of the same name is never replaced) and the weather cases they need; **Also add the default weather cases they name that the project lacks** (ticked by default) adds those to the weather case file at once — its own change, one undo step, a case of the same name never replaced; **Add N case(s)** puts the load cases in the form (**Save** keeps them), **Cancel** closes the list. Their values are **arbitrary, for checking — not from a design code**. |
| the cases | Click one to show it on the right. A case that does not check is marked ⚠. |

## The case (right), section by section

*Greyed values show what applies* (decided 2026-11-15: "the default
should show what the value is even if greyed out for example the ice
and snow on the structure or the wind factor"). Where a case gives no
value — an *own …* box unticked, a *default* choice, a factor left at 1
— the form shows the value that applies, in grey, with where it comes
from, computed by the same function the loads use. A greyed field is
not editable: tick its *own …* box to give a value, which then starts
from the value shown. Factors and the snow's μ, C_e, C_T are typed over
directly (typing the default back gives none again).

### 1 Weather

| Control | Unit | Default | Allowed | What it does — what changes | Theory |
|---|---|---|---|---|---|
| **Weather case** | a weather case | the first of the project (Add) | the project's weather cases (a case naming another says so in red) | The temperature, wind and ice **on the wires** in this case. More wind or ice: larger transverse and vertical loads at every attachment. | [Weather loads](../theory/sagtension.md#weather-loads) |
| **Wires** | condition | *as strung* (said in grey) | as strung, after creep, after the heaviest load, the one that sags more | The wires' length in this case. As strung: the shortest wire, the **highest tensions** — the largest longitudinal and angle loads; after creep or load: lower tensions, larger sags. | [Non-linear stress-strain and creep](../theory/sagtension.md#non-linear-stress-strain-and-creep) |

### 2 Wind on the wires

Shown only when the weather case has wind.

| Control | Unit | Default | Allowed | What it does — what changes | Theory |
|---|---|---|---|---|---|
| **as the weather case** / **from the left** / **from the right** | side | as the weather case (with its direction, e.g. *from the right (90°)*) | | The side the wind on the wires comes from (`wind_from`). At a line angle the side matters: the wind adds to the wires' pull across the structure on one side and subtracts on the other — give both sides as two cases. | [Wind on the line](../theory/wind.md#where-the-wind-comes-from) |
| *The wires: …* (grey) | | | | The direction the wires take in the case: the case's own direction (`wind_direction`, edited in Fields (expert); it replaces the side) or a set of directions (`wind_directions`). | [Structure loads: the wind's direction](../theory/structure-loads.md#the-winds-direction) |

### 3 Wires removed and wires broken

Per section of the line (open when the line has four or fewer, else
click its name).

| Control | Unit | Default | Allowed | What it does — what changes | Theory |
|---|---|---|---|---|---|
| **+ section…** (a line of more than 40 sections, or with routes chosen in Versions › Working on…; since 2026-12-17) | a section of the line, with its first and last pylon; those of the routes worked on first, the rest under **Other routes** | — | — | Lists the section below, with the ticks of the next rows. Those the case removes or breaks are listed already. On a smaller line every section is listed. |
| **S… removed (not strung)** | tick | off | not with a broken span of that section (greyed) | A construction state: every span of the section left out — it puts no load anywhere. The structures lose its pull on one side: unbalanced longitudinal and torsional loads. | [Broken and removed wires](../theory/structure-loads.md#broken-and-removed-wires) |
| **S… every span broken, one at a time** | tick | off | one section per case | Every span of the section broken in turn, each a case of its own (its cost in the hover: one solve per span); the structure loads keep the worst. | [Broken and removed wires](../theory/structure-loads.md#broken-and-removed-wires) |
| **S… span n (T…–T…) broken** | tick per span | off | several together | A real break: the section is solved with that span's wire gone, the strings at its ends swinging to the spans left. The structures next to it take the residual pull from one side. | [Broken and removed wires](../theory/structure-loads.md#broken-and-removed-wires) |
| set checked | a set | the first | the section's sets (when it has several) | Which wire of a bundle or set is broken. | — |
| **subconductors broken** (?) (a bundle's broken spans) | subconductors | all (the whole phase; nothing written) | all, or 1 to the bundle's number less one; a number the bundle cannot have (from the file, or the bundle made smaller) is said in red — the case fails | How many subconductors of the bundle break in the spans ticked (`subconductors = k`, [file version 5](loads.md#a-broken-wire-casebroken)). All: the whole phase, the larger unbalance on the structures. Fewer: the wires left keep pulling; the case is solved in **both readings**, each its own case — the broken ones gone from the span (the larger unbalance along the line) and hanging in the spacers of the wires left (the larger tension of the wires left and the larger vertical loads) — and every check takes both. Which subconductor breaks does not change the loads, so only how many is asked. NOT ON THE SAFE SIDE, said in the case's notes: a set hung from two strings or more at separate points but modelled as one attachment point does not get the couple of the bundle's one-sided pull — add it by hand there. Cost: one more solve of the section per such case. | [Some subconductors of a bundle broken](../theory/wirefe.md#some-subconductors-of-a-bundle-broken) |

![Section 3 of a case on the example line with S1 made a twin bundle: S1 span 2 (T2–T3) broken ticked, and under the spans subconductors broken (?) with 1 chosen](../images/loads/load-case-subconductors.png)

*A twin bundle's span broken: one subconductor of two.*

### 4 Ice and wind on single spans

The case's rules (`[[case.spans]]`, [file version 8](loads.md#version-8-ice-and-wind-on-single-spans-casespans)):
unbalanced ice and wind — the spans behind or ahead of each structure
(or some of its wires) take their own share of the weather case's ice
and wind, or an added weight. Each structure is solved with the rules
relative to itself. **The first rule taking a span of a wire gives it**;
the spans no rule takes keep the weather case. No rule: every span the
weather case.

| Control (one row per rule) | Unit | Default | Allowed | What it does — what changes | Theory |
|---|---|---|---|---|---|
| **spans behind** / **spans ahead** / **spans both sides** | | spans behind (a first rule), spans ahead (the next) | | The spans the rule acts on, relative to the structure whose loads are computed (behind: towards the line's start). | [Ice and wind on single spans](../theory/structure-loads.md#ice-and-wind-on-single-spans) |
| **all** / **next to it** | tick, number | all | 1 and up (whole) | Every span on that side (the sections through the structure at level 2; on along the route through the strain structures at levels 3 and 4), or how many next to it. | same |
| **every wire** / **phases** / **earth wires** | | every wire | | Phases: wires whose conductor path has an electrical system; earth wires: those without. | same |
| **either side** / **left of the centre** / **right of the centre** | | either side | | Only the wires attached on that side of the structure's centre line (looking ahead; within 1 cm: neither) — a code's "cross-arms on one side": torsion. | same |
| **ice ×** / **wind ×** | — | 1 (grey) | 0 – 10 | The share of the weather case's ice and wind on those spans. Lower on one side than the other: a longitudinal load (unbalanced ice), at one side of the centre also torsion. | same |
| **+ own weight ×** | — | 0 (grey) | 0 – 10 | An added vertical load per metre, this times the wire's own weight (an overload proportional to the weight). | same |
| **only sets** | text | every set | the structure's sets, by commas | The rule only for the wire points of these sets. | same |
| **only circuit** | text | every circuit | a circuit's name | The rule only for the wires of this circuit. | same |
| **Delete rule** | | | | Takes the rule away. | |
| *the rule in words* (grey) | | | | e.g. *back spans, wires left: ice × 1, wind × 1*. | |
| **Add a rule** | | | | A new row: spans behind (ahead when there is a rule already), all, every wire, either side, ice × 1, wind × 1. | |
| **both ways** | tick | ticked | | The case solved twice, the second time with behind and ahead (left and right) swapped (`mirror`), the worst kept: the rule need not guess which side governs. | same |

Below, in grey: how many cases it is solved as and its time on the line
open, e.g. *Solved as 2 case(s); each takes 3 line solves at calculation
level 2 (3 at level 3 and 4: one per structure) instead of one. Time:
about 6 times a uniform case's* (measured: [Version 8: measured
times](loads.md#version-8-measured-times)).

### 5 Wind on the structures

The wind on the structures' own bodies (wind bands, members with
profiles, poles). The wires keep the weather case's wind.

| Control | Unit | Default | Allowed | What it does — what changes | Theory |
|---|---|---|---|---|---|
| **off** / **the weather case's** / **own pressure** | Pa | the weather case's (its pressure in grey) | own pressure 0 and up | The wind pressure on the bodies. Off: no body wind (the wires' wind still acts). | [Wind on the structures](../theory/structure-loads.md#wind-on-the-structures) |
| **Direction**: **as the wires** / **from the left** / **from the right** / **from ahead** / **from behind** / **at an angle** (degrees) | ° | as the wires (shown: *as the wires: from the right (90°)*) | 0 – 360, 0° from ahead, 90° from the right, clockwise | Where the body wind comes from: across the line loads the structure transversely, along it longitudinally. *As the wires*: the case's wind direction, else the weather case's at an angle, else across from the side (decided 2026-11-15: never a fixed side). An angle from an older file is shown converted and kept as read until changed. | [Wind on the line](../theory/wind.md#where-the-wind-comes-from) |
| **own factor** × | — | the transverse factor (grey, e.g. *× 1.4 (the transverse factor)*) | 0 – 100 | The factor on the body wind (`wind_factor`). Beside it in grey: the design pressure on the bodies (*= 840 Pa on the bodies*). | [Load factors](../theory/structure-loads.md#load-factors) |

### 6 Ice and snow on the structures

Weight on the structures' members (ice all round each member, snow on
its plan) and on poles (ice). The wires' ice is the weather case's.

| Control | Unit | Default | Allowed | What it does — what changes | Theory |
|---|---|---|---|---|---|
| **Ice**: **default** / **none** / **the structures' local ice** / **the wires' ice** / **a thickness** | mm | default | a thickness 0 and up | Default: each structure's local ice when the case takes the local conditions and its weather case has ice, else none. None: not even the local ice. The wires' ice: the weather case's thickness (file version 6). What applies is shown in grey (*default: each structure's local ice — T3 20.0 mm …* or *default: none here — the case does not take the local conditions*). More ice: more vertical load and more wind area on the members. | [Ice and snow on the structures](../theory/structure-loads.md#ice-and-snow-on-the-structures) |
| **factor on the thickness** | — | 1 (*× 1 (none given: 1)*) | 0 – 100 | Multiplies the thickness, any of the choices above. | same |
| **own density** | kg/m³ | the weather case's (*913 kg/m³ (the weather case's)*) | above 0 | The ice's density; when neither gives one the form says a density is needed (none is made up). | same |
| **Snow on the structures** | tick | off | | Snow on each structure's horizontal surfaces: q = μ · C_e · C_T · s_k, s_k each structure's snow on the ground (Structures table). Shown per structure in grey (*T3 s_k 2.00 kN/m², q 1.60 kN/m²*). | same |
| **μ**, **C_e**, **C_T** | — | 0.8, 1.0, 1.0 (grey) | 0 and up | The shape, exposure and thermal coefficients (SIA 261:2014, 5.3.4, 5.2.4 and 5.2.5, cited in the hover). μ = 0.8 for a pylon's horizontal surfaces is an **assumption** the engineer is to confirm. | same |

### 7 Factors

| Control | Unit | Default | Allowed | What it does — what changes | Theory |
|---|---|---|---|---|---|
| **vertical ×** | — | 1 (grey) | 0 – 100 | Multiplies the **whole vertical component** of every load at the points: the wires' and strings' weight with their ice (an uplift is made larger too). | [Load factors](../theory/structure-loads.md#load-factors) |
| **transverse ×** | — | 1 (grey) | 0 – 100 | Multiplies the whole component across the line: the wind on wires and strings **and** the wires' pull across the structure at a line angle (on the safe side against a factor on the wind alone; see the mark below). | same |
| **longitudinal ×** | — | 1 (grey) | 0 – 100 | Multiplies the whole component along the line (unbalanced pulls, broken wires, wind along the line). | same |
| **strength φ** | — | 1 (grey) | above 0 – 100 | The resistance factor of the capacity checks in this case: the allowable loads, the members' and the pole's capacity × φ (not the allowable spans: they are the type's design spans). Lower: higher usages. | same |
| **Use local conditions** | tick | off | | The case takes the structures' local conditions (`use_local`): the spans' local wind and ice for strength, each structure's wind factor on its body once, its local ice — what it takes and its cost in the hover ([one rule](loads.md#use-local-conditions-one-rule)). | [Local conditions](../theory/structure-loads.md#local-conditions) |

### 8 Tags and description

| Control | Unit | Default | What it does |
|---|---|---|---|
| **Tags** | text, by commas | empty | What the case stands for (a code clause, a limit state). No effect on the loads. |
| **Description** | text | empty | Free text: what the case is for. No effect on the loads. |

### 9 Applies to

The ninth section. *Built, in
active development, not approved yet* (decided 2026-11-15: "manual
should always be available where load cases rules are defined and on
which pylon they apply with a list of them. Not per type but per
position: if 2 pylons are the same type they can still get different
load cases based on the location").

- **The summary**: *Taken by 5 of 8 structure(s): T1, T2, …* — or, in the
  warning colour, *No structure takes this case: it gives no loads and no
  check anywhere* (a case naming nothing is said, never silent).
- **The list**: every structure of the line, in the line's order, one
  row each — its id, its station on its alignment, its type, and **how
  it gets the case**:

| The row says | Meaning |
|---|---|
| `in no group: every case` | in no [structure group](load-cases-per-group.md): it takes every case of the library |
| `group angle by rule (line angle 10–30°)` | a group ticking the case holds it by a rule of the group (type, line angle, station, dead end, ground elevation) |
| `group crossing (picked)` | a group ticking the case holds it picked by hand |
| `picked here` | picked in the case's **own list** (below): it takes the case on top of its groups' cases |
| `excluded here (else: …)` | excluded in the case's own list: it does **not** take the case, whatever its groups give; *else* says how it would get it |
| `not taken: its groups suspension do not tick it` | it is in groups, none of which gives the case |

| Control | What it does |
|---|---|
| tick per structure | Ticked when the structure takes the case. **Tick** one that does not: it is **picked** in the case's own list and takes the case on top of its groups' cases. **Untick** one that does: picked here only — taken out of the own list; through a group or in no group — **excluded** in the own list (exactly this case leaves it; its groups unchanged). The status line says how it took the case, e.g. *T5 excluded here (it took it: group angle by rule (line angle 10–30°)) — change the rule in Load cases per group, or keep the exclusion*. |
| **search** | Filters the rows by id, station, type or the *how* text (type `rule` or a group's name). |
| **All** / **None** / **Invert** | Act on the rows shown. A press dragged across rows gives them one state; shift-click a range. |
| **Add the N selected** / **Remove the N selected** | The same for the structures selected in the Structures table or a view (Shift or Cmd/Ctrl + click for several). |
| *Its own list: …* (grey) | e.g. *2 picked here (T2, T4), 1 excluded (T5) — also in Project › Structures › Load cases per group as "wind (own list)"*. |

Each change is **one step of Edit › Undo**, a change of the line (not of
the `.ohllc` file: no Save needed); nothing is solved again (the case is
solved once for the whole line). A case added on the page but not saved
yet cannot be given to structures (*Save the file first*). A library file
that is not the one the line uses shows no list. Read-only, the list is
greyed. **Two structures of the same type** take different cases simply
by ticking one and not the other: the per-type rule of a group is only an
optional automatic helper ([Load cases per group](load-cases-per-group.md#5-rules-optional)).

## Good to know

- **No design code is built in.** The default cases' values are
  arbitrary values for checking. A design-code plugin writes a code's
  combinations and partial factors as load cases from your parameter
  file ([The Design code window](design-codes.md#the-design-code-window));
  the factors come from the standard you hold.
- **The factors act on whole components**, never on the wind or the ice
  alone: the transverse factor on the wind **and** the wires' pull across
  at a line angle, the vertical on the ice **and** the self-weight. Where
  a code's factor on each action in a component is at most the case's,
  that is on the safe side. **NOT ON THE SAFE SIDE** otherwise: *left
  out* — the wires solved under the factored actions; *why it can be
  unsafe* — where a code factors the tension (or what drives it) more
  than the component factor, a component can be larger than shown; *what
  makes it safe* — component factors at least the largest of the code's
  factors in that component, or the factored ice and wind put into the
  weather case itself with the factors at 1
  ([theory](../theory/structure-loads.md#load-factors)).
- **A structure in no group takes every case.** A group ticking no case
  leaves its structures with none — listed as not checked, never as
  passing.
