# Check pages: design guidelines

How every check and calculation window of OHL-Design is laid out, so that
a user can **choose what to compute quickly** and **understand what will
happen before pressing Run** (decided 2026-10-31, after the rework of the
Magnetic and Electric field windows: "it has to be easy and
understandable"). They extend the [desktop app conventions](ui.md) and the
one design of the check windows (2026-10-27, [UI review](ui-review-2026-10-27.md));
the shared code is `crate::check_ui` and `crate::check_help`. A window that
departs from them says why next to the code. Built, in active development,
not approved yet.

## 1. The shape of a check window

- **Two tabs: Setup and Results.** The setup scrolls; the results fill
  their tab. The **Run** footer stays at the bottom, always in reach.
- **The setup in numbered sections, always in this order**:
  1. **What it checks**: one short line, the longer text behind a (?), and
     the **drawings** of how it works. This part stays as it is in every
     window: it is what makes the check understood.
  2. **Scope**: what it is computed for (the weather case or cases, the
     circuits, and the objects: spans, sections, structures).
  3. **What to compute and where**: the outputs (profiles, cuts, volumes,
     points, rows) and their common sizes.
  4. **Model**: the modelling settings, **folded by default** (the
     defaults are sound; a user opens it to change them).
  5. Further sections (views, levels, export) after these.
- **One window, one job**: what belongs to another check links to it
  rather than being repeated.
- **What two windows do alike is written once** (2026-12-25). A window with a
  rule file of its own holds a `check_ui::RulesWindow` (the file read and
  written, presets, Import and Export, **Use local conditions**, what the views
  draw) and gives only its rule type (`check_ui::WindowRule`) and its results;
  a window whose setup is a project setting keeps it by `check_ui::keep`; the
  Save row, the report kept and what changed since are `field_saved`'s
  (`Saving`, `report`, `changed_since_with`), *No run yet* and a run's error
  `check_ui::found`'s; the field windows run by `FieldShared::prepare`
  (`field_common`). What a solve leaves out comes from
  `ohl_clearance::solve_notes` (`of_field` for a field, `Own` for a check that
  measures no clearance below the wires: a note says in which direction it is
  unsafe **there**, never copied from another check), a run's LiDAR and survey
  points from `run_points`.

## 2. Choosing quickly

- **Objects are chosen in a table, never in a small list.** One row per
  object (span, section, structure, circuit, case), its key data in
  columns (a span's length, a structure's type), the table as wide as the
  window and its height dragged by the user (`check_help::list`).
- **Ticks are fast to flip** (`span_pick` for spans; `tick_list` for every
  other list, both since 2026-10-31). Unticked rows are greyed;
  **press on a tick and drag across rows**: every row passed takes the new
  state; shift-click ticks a range; **All**, **None** and **Invert** per
  group; a **filter** box keeps only the rows whose name contains the
  text.
- **The routes worked on first** (since 2026-12-17, `object_list`): the other
  routes' objects folded under *Other routes (n, k ticked)*, with *— not run*
  where the run leaves them out (`check_ui::Others`). The buttons and the count
  are about every row, and how much is ticked on routes not worked on stands
  beside Run (`check_ui::run_words`, `others_beside_run`).
- **Grouped as the line is**: an alignment's spans first, in station
  order, then the others. **Sensible defaults**: what a user usually wants
  is ticked (the alignment's spans), the rest is not; the choice is kept
  in the project.
- **What to compute where is in the same row** as the object it is
  computed on (a span's profile, its cut stations, its volume): no second
  list to keep in step with the first.
- **Places along an object are typed as the user says them**: *mid*,
  *lowest*, *230 m* (from the first structure), shown as small tags with
  × to remove and *+* to add.

## 3. Understanding what will happen

- **Every setting says, beside it, what it changes in the results and
  how long it takes** (measured on this computer where it can be): one
  short line (`check_help::explain`), the longer text behind a (?). The
  drawings follow the values typed.
- **Before Run, a summary**: what will be computed and about how long it
  takes ("4 spans · 3 profiles · 2 cuts · 1 volume — about 25 s"):
  `check_ui::Plan` (its words and how much it computes; the time scaled
  from the window's last run, `Job::estimate`), `check_ui::scope_plan` for
  the checks that solve the line in each case of their rules. When
  Run is greyed, the footer says why and where to fix it.
- **Assumptions are said**, conservative or not, in the setup where they
  are chosen and in the results' notes.
- **While it runs**: a progress bar with the stage and an honest time
  left; Stop always works.

## 4. Results that lead somewhere

- **One list of everything computed** (rows, profiles, cuts, volumes),
  the worst first or in the line's order, the value against the limit
  with its margin, the limit's colour when it fails.
- **Every row leads to what it is about**: a click selects and frames the
  object; **Open cut**, **Show in 3D**, **Show plot** where it applies, and a **3D** tick per drawn output. What the
  screenshots of a report need is two clicks away from the results.
- **The verdict** first, by `check_ui::verdict` with **every note the
  results show**: its colour and its line come from them
  (`ohl_clearance::not_checked::verdict`, 2026-12-29). A note NOT CHECKED or
  NOT ALL CHECKED takes the green away, one that is only NOT ON THE SAFE SIDE
  does not; where nothing was compared with a limit (`Found::Nothing`) it has
  the text's colour, never green. A new window goes into the list of `tests/open_verdicts.rs`,
  which reads the colour painted.
- **Notes** (what was assumed, what was left out) above the table, folded
  but for the red ones (`check_ui::notes_fold`: NOT ON THE SAFE SIDE, NOT
  CHECKED), which are in sight as red headings with their numbers (`check_help::notes`,
  2026-12-29). A heading opens to a short line per note, that to its long
  text: their words come from
  [`ohl_document::notes`](ui-shared.md#short-lines-and-headings);
  an
  **out-of-date banner** when the line changed since the run; **Export
  CSV** of what is shown. A row about a span also writes, only in the
  file, the span's first and last structure in the line's direction
  beside its span column (`From structure`, `To structure`; a row about
  two spans also `Other from structure`, `Other to structure`):
  `ResultTable::span_structures` / `other_span_structures` with
  `Row::export(line.span_structures(…))` — one mechanism for every
  table (`ResultTable::export_cols`), decided 2026-12-02. The full
  report and the command line's CSV of the same check write them too
  (`from_structure`, `to_structure`, `other_from_structure`,
  `other_to_structure`).

## 5. Layout rules

- Label and value grids name their columns (`Grid::num_columns`), so a
  wrapped explanation takes the window's width; explanations are one
  wrapped label with their (?) beside it; nothing overlaps (checked on
  rendered screenshots of the Setup and Results).
- Windows about 860 px wide; lists dragged taller; long errors scroll in a
  fixed box; menus of options stay open while ticked.
- The same words as the [Glossary](../user-guide/glossary.md), the same
  control for the same thing in every window (a weather case picker, a
  span table, a level list).

## 6. Its own page in the user guide, and the help beside each field

Decided 2026-11-12, after the rework of the Vertical clearances window:
"they should always be built like this with a helper page". Every check
window is built like [Vertical clearances](../user-guide/vertical-clearances.md):

- **A user-guide page of its own** (`docs/user-guide/<check>.md`, in the
  book's summary), opened by the window's *user guide* buttons, in plain
  words for a line designer: what the check answers (with its main
  drawing); how it works, step by step, each step with a drawing; the
  window setting by setting, in the window's order — each with its
  default, its effect on the result and its time; a table of **every
  field a rule (or the user) can set**, taken from the code — name in the
  window, name in the file, unit, default, meaning; what is conservative
  and what is not (linked to the theory); the same check without the
  window (the command line). The general pages keep a summary and link
  to it; the theory links back.
- **The Setup** in numbered sections, the rarely used options folded
  under *Model*; units in the labels; every field's hover says what it
  changes in the result.
- **Explanations behind the (?)**: the small grey lines between the
  fields are moved into the (?) help of their field or section ("yes
  move the grey lines into the help"); a field keeps its label, its
  value and at most one short line. **Always visible**: every warning
  and error, every *NOT ON THE SAFE SIDE* note, what blocks Run, and the
  time a setting costs.
- **Reviewed on screenshots**: the Setup steps and the Results rendered
  before and after a rework, compared side by side.
- **What the page holds for each control and result column** (unit,
  default, range, effect illustrated, theory link) is the same for every
  window of the applications: [Help pages](help-pages.md) (decided
  2026-12-06).

## 7. Checking a window against these guidelines

The Setup and Results tabs are rendered by a test with `OHL_RENDER_PNG`
(made as `USER=tester`) and looked at: sections in order, nothing
overlapping, the drawings present, the summary before Run, each result row
leading somewhere.
