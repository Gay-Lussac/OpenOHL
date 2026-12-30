# Foundations application crates

OHL-Foundations calculates the foundations of a line's structures. It is
in active development and not approved yet. Its crates live in
`apps/foundations/` (workspace members `apps/foundations/*`), apart from
the core and from the structure application.

| Crate | What | Depends on |
|---|---|---|
| `ohl-foundation-model` | The data: the ground at a site (`.ohlgr`), foundation types (`.ohlfo`), the loads of a structure on its foundations (`ohl-support-loads`, JSON), where each value comes from; the one file of several that says an id (`library`) | `ohl-core`. `ohl-app` uses it for the ids and distances of [a structure's foundation and ground](data-model.md#structure-librs-assemblyrs) and the choice made in OHL-Foundations, for nothing else |
| `ohl-foundation-link` | **The boundary**: the one crate that meets OpenOHL. A structure file with its load cases becomes `SupportLoads`; a norm plugin judges the results (`check`). `ohl-app` uses it [to show foundations](#what-ohl-design-shows-of-it) | `ohl-structure-link`, `ohl-plugins`, the model and format crates, the calculator |
| `ohl-foundation-calc` | The calculator: the methods ([theory](../theory/foundations.md)), the results (`ohl-foundation-results`, JSON), the report | the model, `ohl-document` |
| `ohl-foundation-ui` | The panel ([user page](../user-guide/foundations-app.md), [below](#the-panel)): files picked, made and edited, bodies in 3D and in a cut, a run on a thread, the answer; what another program shows of it (`Seen`) | the three above, `ohl-render`, `ohl-ui`; no application |
| `ohl-foundation-app` | The program `ohl-foundations`, **OHL-Foundations** ([user page](../user-guide/foundations-app.md), [below](#the-program)): its window around the panel, the structure read and drawn | `ohl-foundation-ui`, `ohl-structure-edit`, `-loads`, `-link`, `-scene`, `ohl-render`, `ohl-ui`; never `ohl-structure-app` |
| `ohl-foundation-cli` | The command `ohl-foundation` ([user page](../user-guide/foundations.md)) | the three above |

## A calculator; the norms are plugins

Decision (2026-12-22): "the foundation should be mostly a calculator and
norms plugins that check the values but go ahead with recommendations".

- The application gives forces, resistances, settlements and tilts by a
  named published method, and the ratio of resistance to load. It gives
  **no verdict**: a result says "calculated, no design code".
- **No value of a standard** is in these crates: no safety factor, no least
  depth, no typical value of a soil, not as a default nor as an example.
- A norm plugin gives factors and limits and judges. A factor on a ground
  value acts inside the calculation (a smaller angle of friction changes a
  resistance more than in proportion), so the factors come first, then the
  calculation, then the verdict ([below](#the-check-by-a-norm-plugin)).

## The panel

`FoundationPanel` (`ohl-foundation-ui`) is the whole of it with its state. The program
that has the structure open only shows it: each frame it hands over a `Host` (the
structure in words, its feet to draw, how large it is, why it cannot be run, a number
that changes whenever a run would find something else, the feet moved in the line in
words, where a choice is written, `take`: a copy of the structure and its loads) and
draws the `Scene` the panel gives. OHL-Foundations is that program ([below](#the-program)).

- **The same numbers as the command line:** a run calls `support_loads`, `calculate` and
  `check`, a test holds the panel's verdicts against theirs.
- **An answer belongs to a question.** The number of the `Host`, the text of both files,
  the design code, its parameter file and its code make one key. Another key, and the
  answer is out of date; the same again, and it holds again. A run stopped leaves
  nothing.
- **A foot is named with its place** by one function (`ohl_foundation_calc::feet`: `place`, `Places::said`, `Places::cell`): in the
  table, the lists, the Section, the report with its tables (`report::with_places` goes over what was written) and the
  command line. The ids of a plugin's verdicts
  (`Judged::place`) and of the results file stay as they are.
- **A note of the calculation names a field as its page does**, the key in the file behind: *(page Ground layers,
  \*Stiffness, highest\*: \`stiffness_upper\`)*. A test of the fields (`forms`) reads the sources of
  `ohl-foundation-calc` and fails on a name no page has, and on a key alone.
- **What the structure's calculation says of its loads is a list of its own** (`Open::structure`), told by where it stands
  among `SupportLoads::notes`: what a solve on giving feet says comes after `stands::GIVES` and is of the foundation. A
  line's kept results have it with `here`, as their file has three lists.
- **What is open is gathered from everywhere** (`ohl_foundation_link::open`): the loads, the methods, the
  situations, the plugin and its verdicts. Each different thing is one `Point` with its feet and load cases,
  in four lists (`Open`): `gaps`, each with its `Lack` and what to do about it; `here`; `structure`;
  `method`. An
  assumption goes into `here` where its method says it because of the input (`methods::not_safe_here`,
  `Assumption::here`), else into `method`. The panel, the table (`Brief`), the report and the command line
  show this one gathering. The outcome is not made from it. A file has every single entry
  (`Checked::not_judged`, whose elements are written as their words).
- **The bodies** are the model's (`FoundationType::bodies`), tested against the volume of
  concrete that is weighed.
- **The text of a file is the truth** (`doc.rs`). An edit goes into it through `toml_edit`
  (`tree.rs`), and every line it did not change is taken from the text of before, byte for
  byte. The model reads the text; what it does not know stays there. Saved, it is written
  whole or not at all (`ohl_files::write_whole`), and over another program's changes only
  when asked (`ohl_files::write_over`).
- **What the line says goes first** (`of_line.rs`; 2026-12-23). `Host::of_line` gives the
  ids of `Structure::foundation` (line-values file 14); the files beside the structure
  are looked up by the id they say (`ohl_foundation_model::library::the_one`: one, or
  the reason why none). A pick made by hand while it is open stays and is said.
- **One table of fields** (`forms.rs`) says for each key its name, unit, help and what is
  taken without it. A test compares it with the keys the model reads, so a new key cannot
  be left without its field. `edit.rs` draws it, `pages.rs` has saving, leaving and their
  questions.
- **A foundation of beams** (`corner.rs`, `FoundationType::by_its_beams`): `Form` draws the beams first and hides what
  goes with them (`AS_THE_BEAM`); `corner::follow` takes the corner along in the same change of the file. The words come from the
  same table: `ohl_foundation_model::corner::Corners` says corner for pad where something is *shown* (`Places` in the
  results, the report and the command line). Never on what is written, sent to a plugin or found by its id.
- **The type** (`kinds.rs`, `Tied`): `Tied::make` turns the file into another of the three usual types in one edit. The
  program over the 3D view shows `FoundationPanel::types` in a menu and hands the choice to `make_type`.
- **Nothing assumed looks like the user's own:** a new file has headers and no value, a test
  holds that.
- **What cannot be is said by the model** (`FoundationType::problems`,
  `GroundProfile::problems`, each with the way to its value), once for the command line and
  the panel. A value missing hides no other problem: `picked.rs` puts a stand-in for it,
  drops the problems that depend on the stand-in, and shows none of it.
- **A run on changes not saved** is allowed and said in the answer and the report. Refused,
  a try would have to be written over a file that other structures use.
- **The Section** (`section.rs`) cuts the same bodies as the 3D view draws.
- **The time** is measured on the parts of a run (`times.rs`) and corrected by the last
  runs on the computer.
- What was picked and not used is kept in the settings of the program.

## The program

`ohl-foundation-app`, binary `ohl-foundations`. *Decision (2026-12-23):* "I would like to be
able to see the foundations in the structure app but all the designs and calculations should
be made on a separate app".

- **It reads structure files, it writes none.** `opened.rs` holds the file with its load
  table, the line's values and the made load cases, read as OHL-Structure reads them
  (`ohl-structure-loads`). It looks at their times about once a second, reads again what
  changed and raises the number of the `Host`: the answer is out of date.
- **The drawing of the structure is shared**: `ohl-structure-scene` (from `Geometry`), the
  camera, the standard views and the picture in `ohl_ui::view3d`. OHL-Structure uses the same.
- **Starting each other** is `ohl_ui::programs`: the file beside the running one, the build
  compared, the arguments (`--structure`, `--line-values` …), what is said when it is missing.
- **Seen in OHL-Structure**: `ohl_foundation_ui::Seen` picks by the same rules, draws the same
  bodies and says what the panel says. It has no page, no run and no question.
- **Feet moved in the line** (`foot_movements`) are in the solves already
  (`support_loads` takes them); the panel says so beside the loads.

### The table of a line

*Built 2026-12-24, in active development (not approved yet).* [Guide](../user-guide/foundations-of-a-line.md).

- **One file, written by OHL-Design** (`line_foundations.rs`, `ohl_structure_link::line_file`):
  the line solved once, then each structure's values as its own line-values file has them, a
  test compares the two. Written a few dozen structures at a time, read by passing over the
  values, so neither program holds a line of thousands twice.
- **What changed is a fingerprint per part** (`line/look.rs`, `Prints`), taken of the files' text,
  before a run reads them and again once the structure is worked out: a file written meanwhile
  leaves no result, only that. A part without one never matches. The program itself is a part: its
  own file's fingerprint, so another build counts as another program.
- **The line changed** is said by OHL-Design in `<file>.older` while it has the line open. It keeps
  the file newer than the project as long as the line is the same; a project written later by
  anybody else leaves it older, and no result counts.
- **What the structures stand on** changes no load: OHL-Design writes that alone into `<file>.stand-on`
  (`StandOn`, over what the line file says), and only those structures' results count no more.
- **Chosen for the ticked** (`line/choose.rs`): `<file>.choices` (`choice::Choices`, TOML, format
  `ohl-foundation-choices`), one entry per structure with the four keys [below](#the-choice-on-its-way-into-the-line).
  OHL-Design (`stand_on_many.rs`) decides each with `stands_on::take`, makes one `Command::Batch`, deletes the
  file and answers in `<file>.stand-on` (`Answer`: taken, refused with why). The table waits for the
  answer with its `made`; after 8 s without one it deletes the file and says that nothing is changed.
  Measured (2607 invented structures at once, M1 Max, 2026-12-24, `chosen_for_thousands_measured`): taken in
  1.7 s, undone in 0.05 s.
- **A run** (`line/mod.rs`) does for each structure what the panel does (`ohl_foundation_ui::in_brief`),
  four at a time by `many_placed::run_side_by_side`, and keeps its brief only.
- **Results** (`line/kept.rs`) go into a file beside the line with `write_whole`; one that does not
  read is renamed, never overwritten. What they leave open is written once for all structures
  (`said`), each result has the numbers (version 3).
- **The report** (`line/report.rs`) is an `ohl_document::Document`: its own first page, rows and
  what is open (`open::across`: the same thing of several structures once), then the blocks of the
  full reports as the panel makes them (`Shown::report`). A full result is not kept, so those
  structures are run by the table's own run, which hands their documents over. The rows are taken after a
  look at the files that began after the button, so nothing written meanwhile counts.
- **Measured** (2601 invented structures, a library of 3 load cases, M1 Max, 2026-12-24;
  `a_line_of_thousands_measured`): the file written in 2.3 s, 22 MB; read in 6 ms; every
  structure looked at in 0.16 s, again in 0.03 s; a frame of the table 0.6 ms; 1014 structures run
  in 15 s, with the example design code in 19 s (said before: 20 and 25 s). At most 0.5 GB for
  the test, both sides of it.
- **The report measured** (the same test; `how_long_a_report_is`): of the 2601 structures, 1014 of
  them run, 0.2 s, 0.7 MB, 243 printed pages (said before: 254); with 100 full reports 2.4 s with
  their run, 20 MB, 4281 pages (4324). A full report grows with the load cases, 0.65 pages a foot and
  load case, tied feet twice that.

### The choice, on its way into the line

`ohl_foundation_model::choice::Choice`, TOML, `format = "ohl-foundation-choice"`, version 1,
beside the structure file: `<stem>.<placed structure>.foundation-choice.toml`, without the
name for a structure on its own (`ohl_structure_loads::foundation_choice_path`).

| Key | What |
|---|---|
| `structure` | The placed structure's id; none for a structure on its own |
| `made` | When, ms since 1970 |
| `at` | Where the structure stood, m |
| `stands_on` | `foundation`, `ground` (ids), `confirmed` |
| `instead_of` | The same three as the line said when it was chosen |

- **Written** by OHL-Foundations on **Use for …** only, with `write_whole`. Files picked
  elsewhere are copied into `Foundations` and `Grounds` first, never over another file.
- **Taken** by OHL-Design (`structure_app.rs` watches, `stands_on::take` decides,
  `take_choice` makes one edit). Only a file written *after* OHL-Design started the program
  counts. The line must say `instead_of`, or what was taken last from here; else nothing is
  changed and both are said.
- **Undone** in OHL-Design it is not taken again: the file did not change.
- **A structure on its own** has no line: the file is what it stands on, for both programs.
  The project's store does not keep it.

### What comes back to the structure

*In active development.* `Ask::stands` (`ohl_foundation_link::stands`): `moved`, the measured
movements of a structure in no line, and `giving`, the foundation and ground under its feet.
Nothing goes back into the structure's file or the line.

| Crate | What it has |
|---|---|
| `ohl-structure-link::giving` | The trait `GivingGround` (loads on all feet in, their movements out) and the rounds until both agree. It knows no foundation. |
| `analyse_structure_on` | The structure's run with a `GivingGround` per load case. Without one: `analyse_structure_with`, bit for bit (tested) |
| `ohl-foundation-calc::giving` | `Law`: how a foundation moves in a `State` (soft or stiff per foot, beams cracked or not; of tied feet settlement, tilt, shift and the ground under the beams each by itself, `Apart`); `Law::states`: which to solve, of tied feet the ends the search starts from |
| `ohl-foundation-calc::search` | The worst of all 131 072 combinations under tied feet for a structure (`FeetMoved` of `ohl-structure-link`), in proportion, and which to solve in full; `search/full.rs` measures what it leaves |
| `ohl-foundation-calc::on_piles` | A footing on micropiles for that |
| `ohl-foundation-calc::pairs` | Feet tied two by two, each pair as one stiff body beside its springs: `pair-uplift`, `pair-bearing`, `pair-sliding`, `pair-tipping` in `Results::frame`. A plugin that does not ask for all four gives no pass |
| `ohl-foundation-calc::tied` | `Ties`: footings tied by beams for that, each corner of the frame with its own ground |
| `ohl-foundation-link::stands` | Runs the states (of tied feet the ends, then what the search finds per load case), puts their loads beside those on firm feet (`solve` begins with `on giving feet`), and what changed (`OnGiving`) |

- **A verdict can only get worse:** the loads on firm feet stay in the file, and a giving case that
  has no answer lands in `failed`, which a check reads as not judged.
  So does one without a result on firm feet; with some on giving ones it is named "… (on feet that do
  not move)" there, as a file does not take loads and a failure under one name.
- **The rounds:** springs with the ground's present compliance, their ground ends where the ground's law
  puts them. The springs only lead there: made softer or stiffer the answer stays (tested).
- **A foot at its resistance:** `GivingGround::holds` gives the least and the most each foot takes per
  direction (none: no limit, and `Moved::beyond` says what is beyond the law). `Settled::full` has the
  feet that go on moving there, `Settled::first` the first of them and its share of the loads. Only
  cases without a result are solved again so, `Law::moves` and `holds` with each of
  `Sideways::ALL`; before that `carried_up_to` asks statics. They are in `OnGiving::limits` and `fails` and
  one line per load case in `failed`, never in `cases`. *Wish for the plugin interface:* tell the
  plugin that a foot is at its resistance; today it reads the case as failed.
- **Feet tied by beams** move each other (`GivingGround::apart` is false). Their springs alone come to rest slowly;
  `Ahead` begins each round where the ones before say it ends. A footing at its resistance is flat inside the
  frame, pulled (`Corner::holds`) and pressed (`Corner::carries`, lowered in turns by
  `carried::Strength`), so `Law::holds` and `Law::upright` give nothing, and a case without a result is said and not solved
  further. `tied::Ties` keeps each state's beams made ready.
- **Ground that has slipped** (`GroundProfile::strength_left`): `ohl_foundation_calc::slipped` gives the
  foundation and ground with what is left; `calculate`, `with_law` and what a plugin is sent all take
  it from there, once (`taken_times`).
- **Feet on micropiles** (`on_piles::OnPiles`): the pad and its piles of `bending` at their softest
  (`Softest`, beside each the weakest ground of all `Set`s); a stiff one stands still. `Law::holds` gives nothing: beyond what a pile holds there is no result.
- Not built: the line solved on the leaning structure.

### What OHL-Design shows of it

*Built 2026-12-24, in active development (not approved yet).* **OHL-Design calculates no
foundation.** `ohl-app` depends on `ohl-foundation-link` for three things, so that both programs
have the same: the legs' profiles (`profiles`), the quantities (`steel::quantities`) and how much
higher a foot stands down a slope (`steel::feet_higher`, `on_line`). No load, no method and no
plugin of the foundations is called from it; what a foundation does under its loads is worked out
in OHL-Foundations only.

- **3D** (`foundations_under.rs`, `scene::Structures`): the model's `bodies`, each `Shape::faces`
  (the one list of triangles, also OHL-Foundations' own), placed with the structure. Made with the
  structure's near level only, off the window's thread, for the routes worked on. Picked by the ray
  under the pointer (`View3d::foundation_at`): the solids drawn in the last frame, then the ground and the other
  surfaces followed back to the eye (`hidden_by`); it gives way to every line within the snap distance. Pads and
  chimneys are left out of what the view is fitted to.
- **The bill** (`foundation_bill.rs`): made at *Run* on a thread of its own from a copy of what it
  needs. The feet and profiles are read once per type, extension and legs, a foundation is counted once
  per such feet and heights. `Revision` leaves out the files of foundations and grounds and which structure
  stands on which, as they change no result of the line; the bill compares both itself (`StoodOn`).
- **Built with it** (M1 Max, release, 2026-12-24, one build each): `ohl-app` alone again in 440 s,
  423 s before; everything in 568 s, 543 s before; `ohl-design` 119.7 MB, 118.9 MB before.

## Rules of the data

- **Every ground value says where it comes from** (`Origin`: test, ground
  report, records, map, typical value, assumption); the last three have to
  be confirmed at the site, and the program lists them.
- **A value nobody gave is `Missing`**: the calculation that needs it stops
  and names it. Two exceptions, both said in the result: groundwater not
  known is taken at the surface (safe side), and a saturated weight not
  given is taken from the weight above the water, which is less (safe side
  where the ground's weight resists).
- **The steel inside** (`steel`, file version 2) is all optional. `FoundationType::inside` lays it out in
  space from the feet and the `Profiles` (the legs' from the structure, `ohl_foundation_link::profiles`;
  the library's), `Inside::clashes` and `covers` look at it, `quantities` counts it.
  `ohl_foundation_link::steel::SteelInside` is all of that together, for the panel and the report of
  the command line alike.
- **How the leg is held** (`ohl_foundation_calc::hold`): `hold::add` puts it into the `Results` of a
  calculation, apart from it because only its caller knows the profiles. It works on the pieces as
  `Inside` lays them out, so that what is drawn is what is calculated. `plane` is the elastic section
  of concrete that takes no pull, for the base plate and for the sections.
- **What concrete and bars take** (`sections`: `upright`, `pad`, `beams`) looks at the same laid-out bars.
  The ground's methods leave what presses on a pad in `CaseResult.base` (`OnBase`, one a state), the
  frame's in `bent` (`BeamBent`); neither is written to the file. **A method that finds a pressure on a
  pad has to push its `OnBase`**, or the pad's bending does not know of it.
- **`within::add` is the one entry** for command line, panel and check: `hold::add` and
  `sections::add`, then both again on the cases with a foot at its resistance (`OnGiving.at_limit`),
  put behind the judged ones. The ground's results do not change by it.
- **A plugin's outcome and the steel inside** (`parts`): one rule for the leg's hold, chimney, pad, block
  and beams. `Checked.inside` names the parts judged, `Checked.beside` those that are not;
  `check_report::outcome` puts the second into the outcome's line, and they never change the outcome.
  [How a plugin judges them](#what-is-inside-the-concrete-judged).
- **Room for later stages:** a foundation type is one of several shapes, a
  loads file has any number of feet, the ground any number of layers.

## The loads

`ohl_foundation_link::support_loads` runs the structure as OHL-Structure
does (`analyse_structure_with`) and turns its reactions into the loads on
the foundations.

- **Whole load cases.** A structure with second-order effects and members
  that carry tension only answers a combination differently than its parts,
  so reactions are never added up from single actions. A norm plugin will
  name the cases its checks need, with their factors.
- **Every foot of one solve together, never an envelope.** With the joint
  options of level 4, OHL-Structure shows each reaction component by
  component as the larger of two solves. That is no equilibrium and can
  hide an uplift. `CaseResult::reaction_solves` keeps the reactions of
  each solve (with and without the joint options, the estimated
  eccentricities, the foot movements), and each becomes a case of its own.
- **The sign is turned round once**, in `FootLoad::from_reaction`: the file
  gives what the structure does to its foundation, in the structure's axes
  (x right of the line, y ahead, z up). Tested against equilibrium by hand:
  the feet on the side a load comes from are pulled up.
- **A pole** has one foot at its ground line. The pole check gives the size
  of its moment only; `GroundForces` (`ohl-structure-link`) gives the force
  and the moment as vectors, first order and with the check's P-Delta (the
  larger loads the foundation, `design_moment`; the one in balance finds how
  a pole settles, `balanced_moment`), tested against the forces the pole check itself uses.
- **Refused**, with the reason: a structure with members *and* a pole (how
  they share the loads is not known), and a pole on an extension (its lower
  shaft, with its wind and weight, is not in the file).
- **Nothing is dropped:** a case that did not solve stays in the file with
  why, a case with loads missing says which.
- **What of them is from the structure's own weight** (`CaseLoads::of_weight`,
  2026-12-22): a norm may put another factor on that weight than on the rest.
  The same structure is solved under its weight alone, once per factor the load
  cases have on it, with the same joint options, and the forces of that solve are
  the part. `CaseLoads::factored` puts two factors on the two parts. Empty where
  it is not known (a structure solved without its weight, a file written before):
  two different factors are then refused in words, never guessed.
- **NOT ON THE SAFE SIDE** without `Stands::giving`: the structure is solved
  on feet that do not move. A foundation that tilts lets the structure lean,
  and its vertical loads then bend it more. Safe with the feet giving.

## The calculator

`ohl_foundation_calc::calculate` takes a foundation, the ground, the loads and
optionally a largest rotation, and gives `Results`.

- **A method is two parts**: the equations alone, in SI numbers (`broms`,
  `hays`, `ivey`, `sulzberger`, `springs`, `beam`, `bearing`, `downhill`, `uplift`, `group`), tested against published
  examples; and what it takes from the ground, what it assumes and what it
  says (`methods`).
- **`Results` has a list of feet, each a list of methods, each a list of
  cases**, so that footings, frames and piles add entries and change nothing.
  `Kind` says what a method finds; only `Failure` governs, and above every ratio a
  method that finds no equilibrium at all, one of the rotation too
  (`MethodResult::gives_way`). `FootResult::disagree` has the load cases a pole or a
  block holds by one method and not by another, `open_beside` the failure methods without
  an answer.
- **Ground that is not level** (`column`): `GroundProfile::under` gives the ground straight below a
  foot as one whose planes all go along with the surface, its layers keeping their numbers (0 m thick:
  not there); `columns` has one per foot, and every `Site` stands in its own. So no method knows of
  layers that slope. `stand_higher` says how much more a foot stands above its surface. The drawings take the
  heights from `ui::lie`; the Section's ground is in `ui::ground_drawing`.
- **Water that is not the same everywhere:** under a frame `framed::patterns` has it high under some feet and down under the
  others, or, where it stands as high over each underside, at the levels of `Site::levels` between too (`column::in_between`). There the ground is soft or stiff under each foot too (`State::stiff`, `framed::stiff_under`), every way round with the water at its highest under all and down under all, in step with it where it is high under some alone. `water` has what
  is only said: not level under one foundation (`Tilt`), levels in between where they are not calculated, under pressure
  below a tight layer. `Tied::new` reads the beams' forces off a load case and drops what lies along them; the footings' methods then
  go over the cores by footing, method and 16 load cases.
- **Ground that falls away** (`downhill`): the factors alone, with where their sources end (`Falls`).
  `Site::left_beside` puts them on the ground beside at one place, for strength (`carries_beside`) and springs
  (`side`); the methods with one layer divide the loads by the least of them. `Under::ground` gives the
  bearing capacity its slope, `Held` takes the friction from `downhill::rubs`. An `Err` there is a method without a result.
- **The push from uphill** (`uphill`): `calculate_with` puts it on a copy of the loads, calculates with it and without, and keeps
  the worse per method and case. Level ground takes neither copy nor second run. The loads of `Input` stay the
  structure's, so `hold` never sees it; `Results::from_uphill` has it as a load of its own (force, height, way) for what a pad and a
  chimney need for their bending. `Law` adds it to what a structure on giving feet hands over. A plugin finds it named in
  every case's values (`H_g`) and in the measures; its own rules on the loads sent are open.
  What it does to a frame's beams between their footings (`uphill::across`, bounds) goes into the run with the push:
  into every `BeamBent`, twice, pulled and pushed more, and into the largest forces. A slab's chimneys get their part in
  `sections/upright.rs` from `Push::on_a_chimney`; `Push` keeps the factor per load case for that.
- **Boreholes** (`ohl-foundation-model::boreholes`): `GroundProfile::under` gives the column between them,
  so nothing after it knows of them either. `under_of` says beside it how it was taken (`Between`: shares,
  metres outside, how deep was looked, what was open). `ohl_foundation_link::on_line` puts a ground at the
  place its line says (`at_site`): every program and the command line go through it before anything is
  calculated or drawn. A plugin is told every layer of the file by its number, as deep as in the
  structure's middle (`as_in_the_middle`).
- **A pole that bends** (`beam`): `Beam::solve` answers for a force and a moment
  of 1 at the head under a fixed push down; every load and both directions are
  then sums of the two (`Solved::at`). `Beam::solve_yielding` takes the loads
  themselves, since the ground gives way at a limit (`Stretch::limits`); its
  answer is the same pair, on springs as soft as those loads left them, and holds
  for them alone. `Beam::holds` is the load at which all of it gives way. `CaseResult::profile` has the pole by
  depth, `CaseResult::head` the stiffness at the surface, meant for the
  structure's calculation in a later stage; no other method gives either.
- **The pole's bending stiffness** is the foundation's own (`bending_stiffness`)
  or the structure's at its ground line (`PoleInfo::ground_bending_stiffness`,
  carried in the loads file). With neither the method names it as missing.
- **Separate footings** (`footings`): one `Site` per foot (`Site::index`), the same
  methods for each, and `Results::whole` for the structure tipping over with all of
  them. It stands beside the feet and never governs in their place. A footing's
  methods give no `resistance`, which is a horizontal force and a moment; their limit
  is in the values.
- **A footing on micropiles**: `group` has the mechanics alone (a stiff pad, piles as
  springs along their axes, a bed that only presses: `Group::solve` gives every pile's force,
  the pad's share and the horizontal force left over, with a base that slides or one that
  holds), `piled` the piles' strengths and the
  methods. *Ground under the pad* and *Sliding* are the footing's own methods with the pad's
  share as their load (`footings::Pressing`).
- **How footings move** (`movement`, 2026-12-23): `footing-movement` per foot and
  `Results::movement` (`structure-movement`) from the feet's `s`, both `Kind::Rotation`, with a
  ratio only where a rotation limit is given. A pad: the elastic body of `Site::half_space`; its
  gap by `Group::solve` without piles; on piles `Piled::shares` with the load less without it. A
  norm plugin gets the structure's values among those of every foot's `footing-movement`, named
  *the structure: …* (`tan ω`, `Δs`, `Δs/l`, `Δt`): the interface has room for one method of the
  whole structure. In the check these methods count only in a situation with a rotation limit or
  one that names them (`check::passed_over`), so a missing Poisson's ratio opens no other clause.
- **Footings tied by beams** (2026-12-23): `frame` has the mechanics alone (`Frame::solve`: four
  corners with six movements, each beam condensed to its ends, Newton's steps; where those find no
  rest, `by_turns` takes what presses on the bases as given and goes round). `framed` puts it to work:
  one solve per load case and `State`, the shares turned back into loads at the feet
  (`at_foot`), the footings' own methods run on them unchanged, and the worst state of each load case
  kept (`worst`). `Results::frame` has `frame-forces` (`Kind::Forces`: no resistance, no ratio, sent to
  plugins as a comparison) and `frame-bearing`. A slab is a footing with its loads summed
  (`framed::on_one`, `FoundationType::slab_as_footing`); `slab` calculates how it bends (2026-12-30) with `plate`, once for each state of the ground and
  every leg's push and moments of one, added up per load case, and again where it lifts. `sections` adds its bars.
- **Piles that bend** (`bending`): each pile gets its head's stiffness across the axis
  (`Pile::across`) from the bending pole's beam. `bend` goes round: `beam::Yielding::answer`
  (stiffness with the springs as they are), `Group::solve`, `Yielding::soften` (springs as soft
  as the heads now ask), until nothing changes. A state of the pad can so be found where single
  piles have reached what the ground holds beside them, because their heads are moved, not
  pushed.
  `Across::sets` has the piles in the ground below the foot's middle and, where that is another (`Site::whole`), each in the
  ground along its own axis (`Site::beams_along`, `pile_axis::Round::beams`, `Beam::weaker`), one `Set` per way the surface can fall to.
  The load cases go over the cores (`methods::cases_at_once`).
- **The ground beside a footing** (`Site::beside_pad`) gives a force and its height, or
  the reason why it is not counted, which becomes an assumption of the method.
  `CaseResult::ratio_without_beside` keeps the ratio without it.
- **`CaseResult::open`** is a load the method has no answer for (a leg that pulls and does
  not press). It never governs, so the summary and the report say it on their own.
- **A ratio is a number.** The words of a verdict do not occur in the results
  (a test looks for them in the report).
- **Limits of use as data:** `measures` gives the longest edge, the slope and
  the depth over the width. The calculator compares them with nothing; a norm
  plugin does. A limit a method's own source states (how slender a rigid pier
  may be) is said with the method.
- **The validation cases** are in the crate (`benchmarks/`, run by
  `tests/benchmarks.rs`), as the structure application's are: `ohl validate`
  runs the core's calculations only.

## The check by a norm plugin

**The application calculates and states facts. Every factor, what it is put on, every
limit and every reading of a clause is the plugin's.** So no text or comment here says
what a code means by a number; it says where the number was and where it is now.

`ohl_foundation_link::check` judges a calculated foundation by a plugin with the
interface `foundation-check` ([plugins](plugins.md)). Built
2026-12-22, in active development, not approved yet.

1. `Norm::find("plugin/method", folder)` finds the plugin, in `Plugins/` beside the
   foundation file first, then in the user's folder. One that is not there is an
   error; no other is taken in its place.
2. The plugin's `basis` names **situations**: load cases, a factor on each, on the
   structure's own weight apart, factors on values of the ground, a largest rotation.
3. Where the structure is at hand (`check::check`, `Structure`), its made load cases are
   solved again under every factor above 1 the basis puts on them (`made::asked`, once per
   factor). `judge` gets these solves behind the cases sent.
   **The calculator's side puts the factors on** and calculates each situation. Every
   value changed is kept with what it was, by what it was divided and the clause.
4. The plugin's `judge` gets the results and gives verdicts: clause, place, share of
   what is allowed, kept or not, or not to be judged.

- **Three outcomes** (`Outcome`): kept, not kept, not judged. *Kept* needs every
  verdict kept and nothing open. A load case without a result or with loads missing, a
  case the norm asks for and does not find, a situation that could not be calculated,
  a way a footing can fail that was not calculated (a value missing), a foot without a
  verdict, the whole structure without one where it was calculated: each is listed and
  none of them passes.
- **What a plugin passes over is open** (`check::passed_over`), where all its verdicts on
  a place say kept. A footing: every method without an answer for a load, and every one
  with the demand above the resistance, the plugin's own factor on it included. A pole or
  a block, whose methods are several answers to one question: a demand above every one of
  them. One above the lowest only is the plugin's choice, and its verdict has to say why
  in words.
- **What a plugin does not ask for is looked at too** (`check::beside_what_is_asked`): a
  situation can name its methods, and gets those only. A pole or a block without
  equilibrium, or with the demand above the ground in equilibrium, stays open whatever
  the plugin says of another method: that is no choice between answers. Of a footing a
  failure method no situation asks for, where it has no answer or the demand is above it.
  No interface change: the plugin is not told, its "kept" is no pass. *Wish:* a mark on
  the case that no method's ratio stands against.
- **Beams between footings:** a plugin written before there were frames finds the footings it
  knows. The beams it does not judge are listed as every other part inside is, with a line NOT ON THE
  SAFE SIDE: the footings' shares are only right with beams that hold. On the ground a situation has to
  name `frame-bearing` too, else the outcome is no pass: that is ground, not concrete. A slab has a `kind`
  of its own (`slab`), which older plugins refuse.
- **A split that is not there:** a plugin that asks for another factor on the
  structure's own weight, with a loads file that does not say what is from it, gets that
  situation not calculated, with the reason, and the outcome is not judged.
- **Every solve of a load case counts**, also where the plugin names one. Of solves under
  more than the case's loads (what the feet get, divided by the same number) the one that
  belongs to the factor: the first that reaches it (`made::belongs`).
- **A design code's own factor** on the load cases it made (`made::Made`) is taken off the
  loads and handed over as a number (`CaseLoads::own_factor`, `own-factor` in the
  interface). That is a form, no reading: a plugin that wants it on a foundation puts it
  into its `factor` and says why. None: not known, for the plugin to judge.
- **NOT ON THE SAFE SIDE**, said with every such situation: factors are put on what the
  structure gives its feet. Under larger loads a structure with second-order effects
  gives more than in proportion. Safe with load cases that hold the factors already, or
  solved under them too as above; it is then not said.
- The results of the calculator stay what they were, without a verdict; the check stands
  beside them (`checks` in the JSON, a part of its own in the report).
- The example `plugins/examples/foundation-check-example` has invented rules for the tests
  and to start from. It is no norm.

### What is inside the concrete, judged

Built 2026-12-23, in active development (not approved yet). No change of the interface: what a plugin
[gets and says](plugins.md#foundation-check-inside-the-concrete) are its named values, words and method ids.

- **Factors reach the inside as they do the ground.** `check::situation` calculates each situation with
  the factored loads and ground, and then calls `within::add_with` on those results. The push of the
  ground uphill gets its factor there too, also in the load cases with a foot at its resistance, which are
  calculated anew.
- **Only by name.** The methods `hold-…` and `section-…` are calculated and sent for a situation that
  names them. An empty `methods` still means every method *of the ground*, so a plugin written before gets
  what it got and loses no time.
- **A part is judged** where, at every foot, each of its methods is named by the title or the words of a
  verdict of a situation that asked for it (`parts::judged`). Anything less is listed, with what is left.
  A guess would pass over what a plugin never looked at. `hold-face` is a comparison and need not be judged.
- **What a plugin passes over**: a load case such a method has no answer for (`open`) stays *not judged*
  under a "kept", as with the ground's.
- **A foot at its resistance** (`OnGiving.at_limit`): the loads of that solve get the factors of their load
  case and are sent under it, with a note that says which state it was. They are not solved again under the
  factors, which is said like every factor put on what the structure gives.

## The slope as a whole

Built 2026-12-25, in active development (not approved yet). A body of ground slides downhill with the foundation
on it, or right beside it. The calculator finds how many times stronger the ground is than this body needs, F, for the worst body, in
every load case (`ohl_foundation_calc::slope`; [theory](../theory/foundations.md#the-slope-as-a-whole),
[guide](../user-guide/foundations-app.md#the-slope-as-a-whole)). Off by default: it takes seconds to minutes.

| File | What it has |
|---|---|
| `slope.rs` | the results (`Slope`, `OnFoot`, `Outcome`, `Body`), the run on all processors with its budget, the words that stand beside every verdict, the method for a plugin |
| `slope/strips.rs` | the upright strips under each foot, the directions, what stands on a strip, the order of the searches |
| `slope/strips/terrain.rs` | the surface taken from the line's terrain: what is said of it, and where it ends too near |
| `slope/section.rs` | the ground cut along a strip, a body cut into slices |
| `slope/slices.rs` | Spencer's and Bishop's equations for one body |
| `slope/worst.rs` | the search for the worst body of one strip under one load case |
| `slope/said.rs` | its part of the report |

**Where slices end** follows the ground: where the base crosses the
underside of a layer, the water or the edge of a foundation, and at every bend of the surface; between those they are
as even as possible. A weak seam 0.5 m thin, whose values no second source confirms, so that it is in no test:

| Slices | 8 | 12 | 24 | 48 | 96 |
|---|---|---|---|---|---|
| pull counted | 1.266 | 1.266 | 1.266 | 1.266 | 1.266 |
| the head cracked, dry | 1.226 | 1.225 | 1.225 | 1.225 | 1.225 |
| the head cracked, full of water | 1.138 | 1.161 | 1.175 | 1.184 | 1.190 |

With slices of equal width the first row went from 1.22 to 1.24 by their number alone. The last one still falls with
wider slices, because the crack is as deep as whole slices: *conservative*. The search uses 12 slices and the
result 24.

**One strip per foot, none for groups of feet.** Side by side strips are held by nothing between them, so a wide body is a mean
of narrow ones and the weakest of those has the lower F. With one slope of the forces between slices for all of them that is
exact. Spencer's method finds one for each strip, so a test carries it: feet pulled, pressed and pushed unequally, each strip with its own worst
body. Of 60 pairs of loads chosen at random, on a slope with a weak layer and on one of one soil, the wide strip was lower by 0.3 % at most, less than the 0.5 % the
search is stopped at.

**Beside the foundation.** Each foot's strip is searched a second time with nothing on it (`Under::Nothing`): bodies that begin
no farther downhill, and end no farther uphill, than the ground the foot needs goes (`strips::needs`,
[theory](../theory/foundations.md#ground-that-slides-beside-the-foundation)). The lower of the two counts, in the ratio, the headline,
the line's table, the report and the Section. The first version gave a code the F of the body with the foot on it only: at the bank of a
stream among the examples the bank in front of the block slides first, so a limit between the two passed. The search through the structure's middle looks everywhere; where its body
takes ground a foot needs and is lower, it is put into that foot's strip at the same height of the surface
(`found_elsewhere`), else it is only said.

Three faults of the search showed only once bodies without a foundation were looked for in earnest:

- ground not counted on had no strength in them, and gave F ≈ 0 with a body lying in it alone (now `Look::under`);
- a body cracked far down the slope counted as near, by its uncracked beginning (`Look::before`);
- a short bank lay between the steps of the grid (`strips::banks`: a search of its own round each).

Each of the lowest starts now goes down by itself (`worst::Way`), instead of all of them on one grid that follows the lowest. On
the bank of the example all of this takes about twice as long, and F came out lower by up to 1 %.

**Directions.** The fall and every 15° up to 75° to both sides, and for each load case on along the shorter arc to the way it pushes and
one step beyond. On a fall of 4° and one of 25° no direction beyond 75° ever governed (4°: F 3.0 along the fall, 7.9 to 10.4 at 75°,
beyond 90° nothing slides); they are looked at all the same, no bound skips them. On level ground over a weak layer the way
of the push is the worst one, and a test holds that. Under a square pad pushed towards its corner it is the way along a side: the strip is narrower there, so more of the push falls on each metre of it.

**The order**: for each foot the load case that pulls it up most and the one that pushes it downhill most come first, so a search
cut short has seen them. No load case is left out.

**How a plugin gets it.** As one more method at each foot, `slope`, with 1 / F as its ratio and F among its values. The word `slope_method` in
the foundation's shape says that the user asked for it. A situation gets it only by naming it in `methods`, and it is then
searched with that situation's factors. No change of the interface. Where no verdict stands on it:

- F below 1, a search cut short, a value missing or a body without an answer: listed as *not judged*, so the outcome is no "kept";
- F below 1 farther from the feet than counts: the same, also where the code judges the slope, for no method of a foot has it;
- else it is one more part that the outcome's line names as not judged.

**A factor on the weight of the ground** can help or harm, since the same weight drives a body and presses it onto its base.
A situation has one factor for it. The program calculates with that factor and with 1, and the lower F counts, foot by foot and load case by load
case. A code that asks for another factor on weight that drives than on weight that holds cannot say so here: that is said as
NOT ON THE SAFE SIDE.

**Time.** Measured on an invented pylon of four feet on an even slope of three layers, 4 load cases: 16.4 million bodies, 161 s of one core, 20 s on ten
cores busy with other work too (release build without link-time optimisation). It grows with feet × (load cases + 2) × layers: 20 cases about 1 minute, 100 cases
about 5, worked out from that. A short bank in the surface adds one more search of each strip with nothing on it.
Twice that where a layer has both strengths, and as much again for each situation in which a design code asks for it (twice there with a factor on the ground's weight). The
estimate beside **Run** is made of the same numbers and learns from the runs on the computer, also from one cut short after a tenth of it.

**Load cases with the same loads** (`slope::once`): compared bit for bit at every foot and in the weight's part, searched once. The numbers stay those of a run that searches each
(a test compares both to the last digit), also how many bodies were looked at. Measured on an invented
pylon of four feet at a stream bank with 120 load cases, 45 of them with the loads of another: 4 159 searches and 1 767 s of one core, instead of 6 655 and 2 873 s with each
searched by itself, so 38 % less, as many as had the loads of another. Every F, body and note of a load case was the same. The estimate said about 5 and about 7 minutes; on a computer busy
with other work the runs took 3.7 and 8.7 minutes. The fixed limit of 5 minutes that stood here before would have cut the second one short.

**The time limit** follows the estimate: four times it, 5 minutes at least (`slope::allowed`). It is worked out where the loads are known (`slope::Run::slower`), so on
giving feet and in a design code's situations it is of the load cases really searched there. In a run over a line's structures it is as many times longer as structures are worked on side by side.
A limit typed by the user counts as typed.

**On the line's terrain.** OHL-Design hands over a net of heights round each structure (`stands_on::round`, line values
[version 18, since 2026-12-26 19](data-model.md)); `ohl_foundation_link::on_terrain` puts it into the ground as `relief` (`ohl_foundation_model::relief`), which is in no
file. A net and not the triangles: it is of one size, needs no terrain code in the calculator, and its own step is no coarser than the points of a
flown survey. `Strips::new` then gives each strip its own surface and looks all round. Two things that hold for a surface that is typed do not hold here:

- a body found through the structure's middle is not moved to another strip (`found_elsewhere` counts it where it lies, if near enough to the foot);
- the search does not widen past the ends of a strip, and nothing beyond them is level.

The heights are thinned to the bends that matter (0.2 m), else a flown survey's noise would be a thousand small banks.

**Beside the feet.** `Strips::beside_the_feet` makes a strip at each place, `slope::search` looks along them with `worst::GLANCE`, and `Strips::through` cuts the lowest again for each foot
(`Strip::aside`). They hold no foundation and are searched for `Under::Nothing` only. Measured before it was chosen (2026-12-26, [the numbers](../theory/foundations.md#the-slope-on-the-lines-terrain)):
one strip through the steepest place costs 1 % and finds the largest miss, but not where a flatter and higher bank is worse; ways finer than 15° through the feet, eight times as many, found F lower by 6 % at most.

**What was not measured** goes over as `PlacedTerrain::bridged`: the points of the net in triangles with a side longer than 5 m. The triangles are counted once each
(`Terrain::triangles_near_indexed` can visit one several times, the long ones most often), and how far the points lie apart is a median over the net.

Measured on an invented bank with four feet and 4 load cases, on ten cores busy with other work: 49 s from a terrain, 29 s with the surface typed, 19.9 and 11.4 million bodies. At ten
places of flown terrain the ground beside the feet took a quarter more processor time. The estimate takes half a millisecond, as it follows 24 ways through the net; the panel makes it a few times for each picture.

Open: earthquakes; bodies that cut a pole; a hand calculation is still
the only check of loads on the slope, as no published example with two agreeing sources was found.

## A library of foundation parts

Built 2026-12-24, in active development (not approved yet). *Decision (2026-12-24):* to "do the foundation
have libraries? Like for the micropiles, the reinforced steel for the concrete or the concrete types?" and
the proposal of such a library: "Yes please".
**Decision (2026-12-24):** the concrete and reinforcing steel classes of SIA 262 go into the public Swiss
plugin (`plugins/codes/sia263`) as a `.ohlfparts` file, with *Take into the project*.

Concretes, reinforcing steels, micropiles and anchor bolts are entries with an id. A foundation names
the entry instead of repeating its values.

### One file kind with four lists

`.ohlfparts`, format `ohl-foundation-parts`, version 1, TOML, with `[[concrete]]`, `[[reinforcement]]`,
`[[micropile]]` and `[[anchor_bolt]]`. Project kind `foundation-parts`, folder
`structures/FoundationParts`; beside a foundation file: `FoundationParts/`.

One kind and not four, because:

- it is how it is done already: the cross-section library holds sections and materials in one file, the
  parts library four lists;
- a kind has to be known in about ten places (project, command line, session, server, working copies);
  once is less to forget than four times;
- a file can still hold one list only, so concretes and micropiles can be kept apart by whoever wants.

An id is unique over the four lists (letters, digits, `-`, `_`, `.`).

| List | Values |
|---|---|
| all | `id`, `name`, `origin` (where the values come from: `standard`, `maker`, `test`, `typical`, `assumed`, `example`), `source` (required, in words: which document, which date), `note` |
| `concrete` | `class`, `strength` (cylinder), `elasticity`, `density`, `largest_aggregate` |
| `reinforcement` | `grade`, `yield_strength`, `tensile_strength`, `elasticity`, `density`, `diameters` |
| `micropile` | `drill_diameter`; `bar_area`, `bar_outside`, `bar_inside`, `bar_yield`, `bar_tensile`; `casing` (`diameter`, `wall`, `yield`, `threaded`); `elasticity`; `grout_strength`, `grout_elasticity`; `stated_load` |
| `anchor_bolt` | `diameter`, `thread_area`, `grade`, `yield_strength`, `tensile_strength`, `end`, `end_size`, `end_thickness` |

Only `id`, `origin` and `source` have to be there. A value an entry does not have is missing, as in the
foundation itself: it is asked for there, never filled in.

- **The area of a bar is the one of its data sheet**, never worked out from its diameters. Of threaded
  hollow bars it is less: in the published values looked at up to 30 % less than the ring between the
  nominal outer and inner diameters. A micropile with `bar_outside` and without `bar_area` is refused with that
  reason. The diameters are for the drawing.
- **`stated_load`** is a list: `what` (`yield`, `characteristic`, `permitted`), `pull`, `push`,
  `condition` in words, `source`. Sheets give all three kinds, and an approval gives another load for
  another cover of grout. So the kind and the condition stand with the number. It is shown beside the
  calculated one and never takes its place: which of them counts is a design code's to say.
- **`origin = "example"`** marks invented values. Every result with one says so first. `typical` and `assumed`
  are listed as to be confirmed, as with the ground. All three are said as NOT ON THE SAFE SIDE with the entry's
  name (`FoundationType::entries_to_confirm`), so also in the table of a line, and in OHL-Design's table of
  structures, the structure's window and the bill.

### What has its library already

- **Bolts of cleats** are the bolts of the structures: `.ohlb` gives diameter, grade and both strengths.
  The cleat gets a key that names one; there is no second list of them.
- **Stubs and cleats** name a profile of the cross-section library, which says its steel.
- **Base plates, end plates, shear keys**: a key `material` names a material of the same library.

### How a foundation names an entry

One word everywhere, `entry`, in the table whose values it gives:

```toml
version = 3

[concrete]
entry = "example-concrete-30"

[footing.pad_bars]
entry = "example-steel-500"
cover = "50 mm"

[[footing.pile]]
name = "corners"
entry = "example-hollow-bar-40"
length = "9 m"
bond_length = "6 m"
casing = { length = "3 m" }
grout_strength = "25 MPa"   # this foundation's own
```

| Table | From the entry | Stays with the foundation |
|---|---|---|
| `[concrete]` | all its values | |
| bars of chimney, block, pad, beams, pile heads | `grade`, both strengths | number, diameter, spacing, cover, bends |
| `[steel]` | stiffness and density, where the reinforcement and anchor bolt entries used say the same | |
| `[[footing.pile]]` | drill diameter, bar, casing, grout, stiffness, stated loads | name, places, length, bond length, angle, the casing's length, head, load test |
| `base_plate.bolts` | diameter, thread area, grade, strengths, the end | pattern, length in the concrete |

- **An own value wins**, for this foundation, and is said wherever the values are shown: "grout strength
  25 MPa, this foundation's own; the entry says 30 MPa". Values that mean one thing go together: an own
  `bar_diameter` takes the place of the entry's `bar_area` too.
- **The entries' stiffnesses differ** and `[steel]` says none: refused, both named. One number is
  used for all steel in a section, and which one nobody knows.
- **An entry with a casing** and a row that does not say how long it is: refused.
- **A bar diameter that the steel's `diameters` do not hold** is said as a problem; the calculation runs.
- **A name nobody says**, a name in two files, a name of another list ("is an anchor bolt, not a
  concrete"): refused with the name, the files and the place, by the rule of `library::the_one`. The other
  entries of those files still count.
- **Files of today** read as before and give the same numbers. `version = 3` is needed as soon as a name
  stands in the file (`STEEL_SINCE_VERSION` is the pattern), so that an older program refuses it.
  `tensile_strength` of bars and `thread_area` of anchor bolts are new and can be typed as own values too.
- **Not a value of the library:** steel lost to rust over the life. The entry has the new
  bar; the foundation's own `bar_area` and casing wall take the loss off, as today.

### The values are laid in before the file is read

`FoundationType::parse_with(text, &Parts)` puts the entry's values under those typed in the TOML table and
gives the result to the reader of today. Three things follow:

- every check, every calculation and every drawing sees the same foundation as if the values were typed; a
  test compares the results of both, digit for digit;
- required values (a pile's diameter) can come from an entry;
- `FoundationType::parse(text)`, without a library, refuses a text with a name. A caller that forgets the
  library gets an error, never a foundation with values missing.

What was laid in stays with the foundation, not in its file (`FoundationType::taken`): place, entry, file,
version, origin, source, and the own values beside the entry's. Report, panel and plugin read that.

### Every place that follows

| Place | What it needs |
|---|---|
| Calculation | nothing: it sees filled values |
| Out of date | the fingerprint of a foundation becomes its text and the versions (SHA-256 of the values, as on the server) of the entries it names. A changed entry makes the results of the foundations that name it out of date, and no others. Panel, table of a line, OHL-Structure's panel and the file watchers take this one function |
| OHL-Design | the kind in its list of project libraries, 3D and bill by `parse_with`; the bill's steel by the entry's grade. No line is solved again: it belongs to `FOUNDATION_KINDS` |
| Who uses an entry | foundations that name it and the structures on them, on the library's page, before saving and before deleting |
| Table of a line | "changed since: concrete example-concrete-30" as the reason of a row out of date |
| Report | a table *Parts*: place, entry, its values, own values instead, origin, source, file. An example entry is said on the first page |
| Norm plugin | the filled values under the names they have today, so a plugin needs no change. New names beside them: the entry, its origin and source, the tensile strengths, the thread area, the stated loads with their kind and condition. The lists of `foundation-check.wit` are open for that |
| Command line | `FoundationParts/` beside the foundation, or `--parts <file or folder>`; `ohl-foundation parts` lists and checks a library; the kind in `ohl project` |
| Merge of versions | entry by entry, nothing to add |
| Server | entries with versions like every list. New: an entry is used by a structure *through* its foundation; without that step it would look unused, or used by everybody. A withdrawn entry stays for the foundations that name it; one that did not name it before is refused, as an object that starts using a withdrawn wire is |
| Joining projects | entries alike are taken once, new ones added, one with other values under the same id refused until it is settled, all as for wires. The kind joins `REFERENCED_KINDS`, so an entry is looked for in every file |
| One foundation file opened from elsewhere | the entries it names are looked for beside it. Those the project lacks are offered to be taken along; one that differs is shown with both values and nothing is taken by itself. Asked where the foundation is copied beside another structure or saved elsewhere; the one there can be taken, the other brought under another id, or its values written into the copy |
| Passing a foundation on alone | *Write the values in*: names out, values in, and the source as a comment |

### The classes of a standard

They come from the design code's plugin, and **need no change of an interface**. The plugin has a
`.ohlfparts` file in its folder. Installing copies the whole folder and its content hash covers it, so a
server hands it out with the plugin. `ohl_plugins::discover` gives the folder; OHL-Foundations looks there
for files with that ending and lists the entries under the plugin's name, read only. **Take into the
project** copies one with its source and the plugin's name and version. A foundation never names an entry
of a plugin directly: else a project would change with the plugins of the computer it is opened on. A copy
that differs from the plugin's entry of that id by now is marked on the page.

Looked at and not taken: a table in the plugin's manifest (older programs would refuse the plugin, the
manifest refuses what it does not know) and a function of the interface that gives the text (only needed
if classes depend on a plugin's parameters).

For SIA 262:2013 (`plugins/codes/sia263/sia262-concrete.ohlfparts`; the values read in the standard, a
test holds them against its tables) the classes are in 3.1.2.2.1 with table 3 (concrete) and 3.2.2.2 with
table 5 (reinforcing steel), its stiffness in 3.2.2.4. Left out and said in the file: the bars' tensile
strength, of which the table gives a least ratio only, and light concrete. A class of concrete does not say its stiffness: 3.1.2.3.3
makes it depend on the aggregate. Such an entry leaves the stiffness out, and it is asked for. Micropiles
and anchor bolts have no classes there.

### The windows

- **Parts**, a page of OHL-Foundations, laid out like the other libraries: file, Save, New, Export on top;
  left the four lists with a search and the entries of plugins and examples below, grey, with *Take into the
  project*; right the fields of the entry, its origin and source first, who uses it, and a drawing. OHL-Design's
  library menu opens it.
- **The drawing**: a micropile cut across to scale (drilled hole, grout, casing, bar with its bore), an anchor
  bolt from the side with its end. Of concrete and reinforcement none: there is nothing to see.
- **In the foundation's pages** each table above has a row *Entry* on top: a list with names, the origin and
  the main values; *none* is one of them. Below it the entry's values stand grey in their fields. Typing
  makes an own value, marked, with *back to the entry's*.
- **Take these values into a library entry** at the same place: id, name and source are asked for, the entry is
  written, the foundation names it and its own values go. An entry with the same values already there is
  offered instead.
- **Example entries**: a file with one or two of each list, `origin = "example"`, invented, ids starting with
  `example-`. It is offered, never copied into a project by itself.

### Beside the library

- **The thread of an anchor bolt.** Its stress is given beside the shank's, by `thread_area`. Without it 0.6 of the
  shank's area is taken, which follows from the thread's geometry and is
  [on the safe side](../theory/foundations.md#a-base-plate-on-anchor-bolts); no standard's number is in it.
- **Reports of many structures**: *Governing load cases only* for the full reports (`report::LoadCases`; on
  the command line `--governing-only`), the full form staying the one set. A case above the limit, one
  without an answer and every verdict are never left out; a note of a case left out stands with the first
  case it is said of. The folder in a report is written with `~` for the home folder
  (`check_report::without_home`), so that no login name goes out with it.

### Where it is

| What | Where |
|---|---|
| Lists, entries, laying in, fingerprint | `ohl-foundation-model`, `parts.rs` |
| Libraries found, plugin files | `ohl-foundation-link`, `library.rs` |
| The page, the drawing, the row *Entry*, *Make an entry* | `ohl-foundation-ui`, `parts_page.rs`, `parts_drawing.rs`, `edit.rs`, `take_in.rs`, `carry.rs` (entries that go along) |
| Project kind, usage | `ohl-session`, `country.rs`; `ohl-store-pg`, `library.rs`; `ohl-server`, `network_rights.rs`; `ohl-app`, `model.rs` |

### Open

- *Who names it* on the page counts the foundations beside the library, not the structures on them.
