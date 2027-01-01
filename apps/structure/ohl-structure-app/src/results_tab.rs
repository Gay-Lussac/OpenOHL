// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The FE results panel (Results menu): the cases of the load table
//! solved on the structure standing on the extension chosen (the
//! finite-element model of the line for a placed structure on that
//! extension, and the line's pole check for a structure with a pole —
//! through `ohl_structure_link::analyse_structure`, on a thread of its
//! own, each case under a time budget), and per case the largest
//! displacement, Σ loads against Σ reactions, the reactions, the members'
//! forces and usage and the governing member, the pole check; over the
//! cases the usage per check and the case governing it; in the view the
//! deformed shape and the members coloured by usage. Choosing another
//! extension solves again. A line case whose values lack a wire the line
//! did not solve is marked incomplete ("not checked — incomplete: S12 not
//! solved"), its usage only that of the loads there are. **Structure
//! report…** writes the run as a printable HTML page and the members'
//! results as CSV (`ohl_structure_export::report`).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use eframe::egui;
use ohl_core::budget::{Budget, CancelToken};
use ohl_render::Scene;
use ohl_structure_link::{CaseResult, PoleResult, RunInput, StructureRun, cases_to_run};
use ohl_structure_loads::{LoadCaseRecipe, LoadTable};
use ohl_structures::Detail;

use crate::app::{StructureApp, error_label};
use crate::load_cases_tab::arrow;

/// Most iterations of one case.
const ITERATIONS: u64 = ohl_structure_link::placed_run::ITERATIONS;
/// Longest time one case may take (a solve takes milliseconds).
const CASE_TIME: Duration = ohl_structure_link::placed_run::CASE_TIME;
/// Usage from which a member is near full (the line application's, one
/// constant).
pub use ohl_structure_link::NEAR_FULL;

/// The answer of a run: the cases solved, or why the run could not
/// start (the model does not read, an extension not there).
pub type Run = Result<StructureRun, String>;

/// The state of the FE results panel.
pub struct ResultsTab {
    /// The case to run (empty: every case).
    pub case: String,
    /// The last answer.
    pub results: Option<Run>,
    /// Its checks over the cases and the state of each case
    /// (`ohl_structure_link::state`), worked out once when it came.
    checks: Vec<ohl_structure_link::CheckSummary>,
    pub(crate) case_states: Vec<ohl_structure_link::State>,
    /// Its notes that are red ([`red_notes`]), worked out once when it came.
    red: Vec<String>,
    /// The load table's key it was computed from.
    pub ran_on: u64,
    /// The extension of the last run started (none: as written).
    pub ran_ext: Option<String>,
    /// The end releases and bolt slip of the last run started.
    ran_options: ohl_structure_link::JointOptions,
    /// The table and the recipes of the last run (for the report).
    ran_with: (LoadTable, Vec<LoadCaseRecipe>),
    /// How long the last run took.
    pub took: Option<Duration>,
    /// The case shown (its place in the results).
    pub shown: usize,
    /// The deformed shape drawn.
    pub deformed: bool,
    /// Its scale.
    pub scale: f64,
    /// Reactions drawn.
    pub reactions: bool,
    running: Option<(Instant, Receiver<Run>, CancelToken)>,
    /// How many cases the run going on solves.
    running_cases: usize,
    /// The time one case took in the last run (its setup shared out).
    per_case: Option<Duration>,
    /// The run received, a number of its own in this process (the
    /// members' order kept for the results shown is of one run).
    pub generation: u64,
    /// The end releases and bolt slip for the next run (options of the
    /// analysis, off by default, kept for this session only — stored in no
    /// file; stage 4.4 of the joint details).
    pub joint_options: ohl_structure_link::JointOptions,
}

impl Default for ResultsTab {
    fn default() -> Self {
        Self {
            case: String::new(),
            results: None,
            checks: Vec::new(),
            case_states: Vec::new(),
            red: Vec::new(),
            ran_on: 0,
            ran_ext: None,
            ran_options: Default::default(),
            ran_with: Default::default(),
            took: None,
            shown: 0,
            deformed: true,
            scale: 50.0,
            reactions: true,
            running: None,
            running_cases: 0,
            per_case: None,
            generation: 0,
            joint_options: Default::default(),
        }
    }
}

/// Usage colour of what `governs` says: red above 100 %, orange from
/// 90 %, violet when its check is not on the safe side (part of it not
/// done, 2026-11-08: never green), green below, grey without a capacity.
pub fn usage_colour(usage: Option<f64>, governs: &str) -> [u8; 4] {
    use ohl_structure_link::UsageClass;
    // A usage that is not a number never shows as a pass.
    match usage.map(|u| ohl_structure_link::classify(u, governs)) {
        Some(UsageClass::Over) => [235, 70, 60, 255],
        Some(UsageClass::Near) => [255, 170, 60, 255],
        Some(UsageClass::NotSafe) => NOT_SAFE_COLOUR,
        Some(UsageClass::Pass) => [110, 220, 120, 255],
        None => [150, 150, 160, 255],
    }
}

/// The colour of what a whole result comes to — a case, a check, a joint
/// (`ohl_structure_link::state`; 2026-12-21): red where a part fails,
/// violet where one is marked not on the safe side, grey where a part has
/// no usage, and only else orange from 90 % or green.
pub fn state_colour(s: &ohl_structure_link::State) -> [u8; 4] {
    use ohl_structure_link::Standing;
    match s.standing() {
        Standing::Fails => usage_colour(Some(f64::INFINITY), ""),
        Standing::NotSafe => NOT_SAFE_COLOUR,
        Standing::NotAllChecked => usage_colour(None, ""),
        Standing::Passes => usage_colour(s.usage, ""),
    }
}

/// What each colour of a result says, for its hover text.
pub const STATE_HELP: &str = "The usage is the most used part's; the colour counts every part.\n\n\
     Green: every part is checked and within its capacity (orange from 90 %).\n\
     Violet: NOT ON THE SAFE SIDE \u{2014} part of a check is not done or a load is left out, \
     so the usage can be too low.\n\
     Grey: not all checked \u{2014} a part has no usage (no capacity known, its check off).\n\
     Red: a part is over 100 %, a case did not solve or a joint does not fit.";

/// The hover text of a result's state: its findings, then the colours.
fn state_hover(s: &ohl_structure_link::State) -> String {
    let mut lines = s.lines();
    if lines.len() > STATE_LINES {
        let more = lines.len() - STATE_LINES;
        lines.truncate(STATE_LINES);
        lines.push(format!("and {more} more reason(s)"));
    }
    if lines.is_empty() {
        // (Nothing has a usage: grey, no pass.)
        let none = "No part is compared with a capacity.";
        let all = "Every part checked, none over its capacity.";
        lines.push(if s.usage.is_none() { none } else { all }.into());
    }
    format!("{}\n\n{STATE_HELP}", lines.join("\n"))
}

/// Most reasons in one hover text.
const STATE_LINES: usize = 12;

/// The colour of a usage whose check is not on the safe side.
pub const NOT_SAFE_COLOUR: [u8; 4] = [200, 120, 230, 255];

/// The colour of a joint that does not fit as given (2026-11-19): the
/// failing colour.
pub const DOES_NOT_FIT_COLOUR: [u8; 4] = [235, 70, 60, 255];

/// The colour of a joint that does not fit only where its placements were
/// assumed — "does not fit as assumed — not detailed" (D14, the
/// decision of 2026-11-19): failing too, a colour of its own (orange) to
/// count it apart from a joint that does not fit as given.
pub const DOES_NOT_FIT_ASSUMED_COLOUR: [u8; 4] = [240, 150, 40, 255];

/// The colour of the status of a joint check's row at an end left for a
/// hand detail (O44 L34, question 72): its usage keeps its own colour.
pub const HAND_COLOUR: [u8; 4] = [110, 170, 235, 255];

/// What a row at an end left for a hand detail means (O44 L34, question
/// 72), the hover of its status and of its count.
pub const HAND_HELP: &str = "At an end the joint layout left for a hand detail: the end is left \
     as it was and the checks read its default drawing, which nobody made. The row keeps its \
     result (a row failing still fails, the joint's usage includes it) and is counted apart. \
     Detail the end (by hand or Design › Lay out joints…) and run again.";

fn rgb(c: [u8; 4]) -> egui::Color32 {
    egui::Color32::from_rgb(c[0], c[1], c[2])
}

fn kn(v: [f64; 3]) -> String {
    format!(
        "{:.2}; {:.2}; {:.2}",
        v[0] / 1000.0,
        v[1] / 1000.0,
        v[2] / 1000.0
    )
}

fn pct(u: Option<f64>) -> String {
    match u {
        None => "—".into(),
        u => ohl_structure_link::percent(u),
    }
}

/// The extension's name in words.
fn extension_text(e: Option<&str>) -> String {
    e.map_or("as written".into(), |e| format!("on extension {e}"))
}

impl ResultsTab {
    /// A run is going on.
    pub fn running(&self) -> bool {
        self.running.is_some()
    }

    /// Starts solving on its own thread (unless one runs).
    pub(crate) fn start(
        &mut self,
        ctx: &egui::Context,
        key: u64,
        extension: Option<String>,
        work: impl FnOnce(&Budget) -> Run + Send + 'static,
    ) {
        if self.running.is_some() {
            return;
        }
        let cancel = CancelToken::new();
        let budget = Budget::new()
            .max_iterations(ITERATIONS)
            .time_limit(CASE_TIME)
            .cancel_token(cancel.clone());
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(work(&budget));
            ctx.request_repaint();
        });
        self.running = Some((Instant::now(), rx, cancel));
        self.ran_on = key;
        self.ran_ext = extension;
        self.ran_options = self.joint_options;
    }

    /// Takes the answer of a run that ended.
    pub fn poll(&mut self) {
        let Some((t, rx, _)) = &self.running else {
            return;
        };
        let r = match rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("the computation stopped".into()),
        };
        self.took = Some(t.elapsed());
        if let Ok(run) = &r
            && !run.cases.is_empty()
        {
            self.per_case = Some(t.elapsed() / run.cases.len() as u32);
        }
        self.running = None;
        self.shown = 0;
        // A scale that shows the largest displacement as about 1 m.
        if let Ok(run) = &r
            && let Some(d) = run
                .cases
                .iter()
                .filter_map(|c| c.fe.as_ref()?.as_ref().ok()?.largest_displacement())
                .map(|d| d.1)
                .reduce(f64::max)
            && d > 1e-9
        {
            let s = 1.0 / d;
            let p = 10f64.powf(s.log10().floor());
            self.scale = (s / p).floor().max(1.0) * p;
        }
        self.red = r.as_ref().map(red_notes).unwrap_or_default();
        (self.checks, self.case_states) = match &r {
            Ok(run) => (
                run.checks(),
                run.cases
                    .iter()
                    .map(ohl_structure_link::case_state)
                    .collect(),
            ),
            Err(_) => Default::default(),
        };
        self.results = Some(r);
        // A count no other run has had (the tab is made anew when a file
        // is opened).
        static RUNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        self.generation = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    }

    /// The height extension of the last run (none: as written).
    pub fn ran_extension(&self) -> Option<&str> {
        self.ran_ext.as_deref()
    }

    /// The run, solved.
    pub fn run(&self) -> Option<&StructureRun> {
        self.results.as_ref()?.as_ref().ok()
    }

    /// The finite-element results of the case shown.
    pub fn shown(&self) -> Option<&CaseResult> {
        self.run()?
            .cases
            .get(self.shown)?
            .fe
            .as_ref()?
            .as_ref()
            .ok()
    }

    /// The result shown is older than the file or the load table (`key`:
    /// the table's as it is now), or was solved with other end releases and
    /// bolt slip than ticked now (2026-12-24: a tick after a run left it as
    /// the answer; both only ever raise a usage).
    pub(crate) fn outdated(&self, key: u64) -> bool {
        self.results.is_some() && (self.ran_on != key || self.ran_options != self.joint_options)
    }

    /// The deformed shape coloured by usage, and the reactions, of the
    /// case shown. Its key changes with what it shows.
    pub fn overlay(&self, drawn: Option<u64>) -> Option<(u64, Option<Scene>)> {
        let r = self.shown()?;
        let mut h = DefaultHasher::new();
        (
            self.ran_on,
            &self.ran_ext,
            self.shown,
            self.deformed,
            self.scale.to_bits(),
            self.reactions,
            self.took,
        )
            .hash(&mut h);
        let key = h.finish();
        if drawn == Some(key) {
            return Some((key, None));
        }
        let scale = if self.deformed { self.scale } else { 0.0 };
        let at = |k: usize| {
            let j = &r.joints[k];
            [0, 1, 2].map(|i| j.point[i] + j.displacement[i] * scale)
        };
        let mut s = Scene::new([0.0; 3]);
        for m in &r.members {
            s.polyline(
                &[at(m.ends[0]), at(m.ends[1])],
                usage_colour(m.usage, &m.governs),
                3.0,
            );
        }
        // The joints: coloured by their joint checks' worst usage — plates
        // and welds (2026-11-04), bolt groups and bearing (2026-11-19) —
        // as the members, all its parts counted: a joint with a part
        // marked not on the safe side is violet, with one not checked grey
        // (2026-12-21; before, green by its most used part alone).
        for (j, state) in ohl_structure_link::joint_states(&r.plates) {
            if let Some(k) = r.joints.iter().position(|x| x.id == j) {
                s.point(at(k), state_colour(&state), 9.0);
            }
        }
        // A joint that does not fit (2026-11-19): failing, whatever its
        // other checks give — as given red, only where its placements were
        // assumed orange (D14).
        for (j, n) in ohl_structure_link::joints_not_fitting_with(&r.plates) {
            if let Some(k) = r.joints.iter().position(|x| x.id == j) {
                let c = if n.assumed {
                    DOES_NOT_FIT_ASSUMED_COLOUR
                } else {
                    DOES_NOT_FIT_COLOUR
                };
                s.point(at(k), c, 9.0);
            }
        }
        if self.reactions {
            let largest = r
                .reactions
                .iter()
                .map(|x| x.force.iter().map(|f| f * f).sum::<f64>().sqrt())
                .fold(0.0, f64::max);
            if largest > 0.0 {
                for x in &r.reactions {
                    if let Some(j) = r.joints.iter().find(|j| j.id == x.joint) {
                        // The largest 4 m long, from the foot down into the ground.
                        let v = x.force.map(|f| -f / largest * 4.0);
                        arrow(&mut s, j.point, v, [90, 200, 255, 255], false);
                    }
                }
            }
        }
        Some((key, Some(s)))
    }
}

/// What the tick "Joint details in the calculation" does to the results.
const JOINT_DETAILS_TIP: &str = "Off (the default): every member is checked in its simple form \
     \u{2014} its ends as its own design data says (eccentric and not restrained where nothing is \
     given, on the safe side), no bolt shear, bearing or net section from the connections, the \
     members running to the joints.\n\nOn (level 4 only: every member end with its joint \
     detail): each end's eccentricity, restraint and bolts come from its connection, and a \
     connection's shift becomes a rigid end offset in the model. A member's usage can go up \
     (bolts, net section, the moment of an offset) or down (an end worked out as concentric or \
     restrained): run again to see.\n\nThe plates', covers' and welds' own checks and the \
     drawings do not depend on this. Stored in the file (joint_details = true).";

/// The option "estimated eccentricities" (O45, decided 2026-11-19): its
/// effect, and its time measured on real towers (the theory page).
const END_RELEASES_TIP: &str = "Off (the default): every frame member's ends rigid at their \
     joints.\n\nOn: a frame end bolted with one bolt is pinned; one with a single row of bolts in \
     one leg of an angle turns freely out of that leg's plane. Read from each end's connection, \
     else from the member's bolts where it is not in line with a member of the same section. \
     Where a joint would then be held by nothing, or the solve finds a mechanism or a buckling \
     mode, the releases are taken back there (said).\n\nThe forces are shared differently, so \
     each case is also solved without it and each member's usage is the larger of the two (said \
     \"without the joint options\" where that solve governs): the option never lowers a usage. \
     Its effect is shown in the case's notes (displacement, forces, usages, time). Kept for this \
     session only, not stored in the file.";

const BOLT_SLIP_TIP: &str = "Off (the default): no slip.\n\nOn: each bolted end slips by its \
     hole clearance (hole minus bolt diameter, from the bolts' data) before its bolts bear; \
     friction not counted (the full slip). The tower deflects more and the forces are shared \
     differently, so each case is also solved without it and each member's usage is the larger \
     of the two (the members the slip relieves checked as without it): the option never lowers \
     a usage. Solved by repeated solves (several times slower). Its effect is shown in the case's \
     notes. Kept for this session only, not stored in the file.";

const ESTIMATED_TIP: &str = "Off (the default): at level 3 the members run to the joints' work \
     points; a member end the joint layout would move sideways is not in the analysis.\n\nOn \
     (level 3, not with the joint details taken): before the cases are solved the joint \
     layout's planner works out, for every member end bolting by one leg onto a member at a \
     joint, the sideways shift it would give (\"estimated\"; the value written where the joint \
     is laid out or a shift is typed); where no layout fits, the shift limit (and a welded \
     plate's offset where one would be needed) as an \"upper bound\". Each becomes a rigid end \
     offset; the cases are solved without them, with them and with the upper bounds the other \
     way, and each member and plate takes its largest usage, so a usage only goes up (the \
     moments of the offsets). Nothing is written into the joints.\n\nTime: the estimates take \
     about as long as a run of Lay out joints without its clash checks (a few seconds on a tower \
     of 2 000 members), and the cases are solved two or three times. Stored in the file (the \
     joint layout's record: estimated_eccentricities = true).";

impl StructureApp {
    /// A run can start: level 3, a case in the load table, none running.
    pub fn can_run_results(&mut self) -> bool {
        let Some(f) = &self.file else {
            return false;
        };
        if !f.structure().detail().is_design() || self.results.running() {
            return false;
        }
        self.loads.refresh(f);
        !self.loads.table().cases().is_empty()
    }

    /// The extension the structure stands on (the one the 3D view shows,
    /// when the structure has it; none: as written).
    pub fn results_extension(&self) -> Option<String> {
        let t = self.file.as_ref()?.structure();
        self.ext.shown.clone().filter(|n| t.extension(n).is_some())
    }

    /// Results › Run (and ▶ Run): solves the case chosen (or every case) of
    /// the load table on the extension chosen, on its own thread; false
    /// when it cannot start.
    pub fn run_results(&mut self, ctx: &egui::Context) -> bool {
        if !self.can_run_results() {
            return false;
        }
        let extension = self.results_extension();
        // The bolts its connections name (`Bolts/` beside it).
        let bolts = self.bolt_library();
        let Some(f) = &self.file else {
            return false;
        };
        // A placed structure: the line's links of its points (sent by
        // OHL-Design) over the type's (decided 2026-11-15); one that cannot
        // be applied refuses the run, said.
        let (structure, text) = match ohl_structure_link::placed_run::with_placed_links(
            f.structure(),
            &f.text(),
            &self.placed_links,
        ) {
            Ok(Some(p)) => p,
            Ok(None) => (f.structure().clone(), f.text()),
            Err(e) => {
                self.message = Some((e, true));
                return false;
            }
        };
        let table = self.loads.table().clone();
        // The recipes and the line cases' wind on the body, the line's
        // pressures written in (surface loads on the extension's piece, the
        // wind on a pole).
        let recipes: Vec<LoadCaseRecipe> = self.loads.run_recipes().to_vec();
        let key = self.loads.key();
        let only = (!self.results.case.is_empty()).then_some(self.results.case.as_str());
        let run = cases_to_run(&table, &recipes, only);
        let dir = f.path().and_then(Path::parent).map(Path::to_path_buf);
        let sections = self.loads.sections.clone();
        // The placed structure's measured foot movements (from the line).
        let feet = self.loads.info.as_ref().and_then(|i| i.feet.clone());
        // Its legs chosen one by one (from the line; decided 2026-12-13).
        let legs = self.loads.info.as_ref().map(|i| i.legs.clone());
        self.results.ran_with = (table.clone(), recipes.clone());
        let ext = extension.clone();
        let joint_options = self.results.joint_options;
        self.results.running_cases = run.len();
        // What the design code's plugin says is left out of its cases; that
        // they are not the line's of now.
        let made = self.loads.made.clone();
        let problem = self.loads.made_problem.clone();
        let of_line = (self.loads.info.as_ref()).map_or_else(Vec::new, |i| i.library_cases.clone());
        self.results.start(ctx, key, extension, move |budget| {
            ohl_structure_link::placed_run::run(
                &RunInput {
                    structure: &structure,
                    text: &text,
                    dir: dir.as_deref(),
                    sections: &sections,
                    table: &table,
                    recipes: &recipes,
                    cases: &run,
                    extension: ext.as_deref(),
                    bolts: Some(&bolts.0),
                    feet: feet.as_ref(),
                    legs: legs.as_ref(),
                },
                budget,
                joint_options,
                made.as_ref(),
                problem.as_deref(),
                &of_line,
            )
        });
        true
    }

    /// How long a run of `n` cases takes, from the first of them (`recipes`)
    /// solved, to be worked out on a thread. None: nothing to solve here.
    pub(crate) fn short_run(
        &self,
        recipes: Vec<LoadCaseRecipe>,
    ) -> Option<impl FnOnce(usize) -> Option<Duration> + Send + 'static> {
        let f = self.file.as_ref()?;
        if !f.structure().detail().is_design() || recipes.is_empty() {
            return None;
        }
        let (structure, text) = (f.structure().clone(), f.text());
        let dir = f.path().and_then(Path::parent).map(Path::to_path_buf);
        let sections = self.loads.sections.clone();
        let line = self.loads.line.clone();
        let extension = self.results_extension();
        Some(move |n: usize| {
            let dir = dir.as_deref();
            let areas = ohl_structure_link::SectionAreas::new(&structure, &text, dir, &sections);
            let time = |k: usize| {
                let some = &recipes[..k];
                let start = Instant::now();
                let table =
                    ohl_structure_loads::evaluate_with_areas(some, &structure, &line, &areas);
                ohl_structure_link::analyse_structure(
                    &RunInput {
                        structure: &structure,
                        text: &text,
                        dir,
                        sections: &sections,
                        table: &table,
                        recipes: some,
                        cases: &cases_to_run(&table, some, None),
                        extension: extension.as_deref(),
                        bolts: None,
                        feet: None,
                        legs: None,
                    },
                    &Budget::new()
                        .max_iterations(ITERATIONS)
                        .time_limit(CASE_TIME),
                )
                .ok()?;
                Some(start.elapsed())
            };
            let k = recipes.len();
            let (one, few) = (time(1)?, time(k)?);
            let each = few.saturating_sub(one) / (k.max(2) - 1) as u32;
            Some(one + each * n.saturating_sub(1) as u32)
        })
    }

    /// The load table and recipes of the last run (the joint layout's
    /// usage before and after takes its cases).
    pub fn ran_with_of(&self) -> (LoadTable, Vec<LoadCaseRecipe>) {
        self.results.ran_with.clone()
    }

    /// Results › Cancel: stops the run going on.
    pub fn cancel_results(&mut self) {
        if let Some((_, _, cancel)) = &self.results.running {
            cancel.cancel();
        }
    }

    /// A report can be written: a run solved, of the file and table as
    /// they are.
    pub fn can_write_report(&self) -> bool {
        self.results.run().is_some()
            && !self.results.running()
            && !self.results.outdated(self.loads.key())
    }

    /// Results › Structure report…: asks where, then writes the report.
    pub(crate) fn report_dialog(&mut self) {
        let stem = self
            .file
            .as_ref()
            .and_then(|f| f.path())
            .and_then(Path::file_stem)
            .map_or("structure".into(), |n| n.to_string_lossy().into_owned());
        if let Some(out) = rfd::FileDialog::new()
            .add_filter("HTML", &["html"])
            .set_file_name(format!("{stem}-report.html"))
            .save_file()
        {
            self.message = Some(match self.write_report(&out.with_extension("html")) {
                Ok(m) => (m, false),
                Err(e) => (format!("report: {e}"), true),
            });
        }
    }

    /// Writes the report of the last run to `out` (HTML) and the members'
    /// results beside it (`<stem>.members.csv`); what was written, or why
    /// not.
    pub fn write_report(&mut self, out: &Path) -> Result<String, String> {
        let f = self.file.as_ref().ok_or("no structure open")?;
        if !self.can_write_report() {
            return Err(
                "no results of the file and the load table as they are: run the cases first".into(),
            );
        }
        let run = self.results.run().ok_or("no results")?;
        // The weight and quantities of a tower with joint details, when
        // the run did not count them (stage 4.6).
        let mut run = run.clone();
        ohl_structure_export::report::with_quantities(
            &mut run,
            f.structure(),
            f.text_ref(),
            &self.loads.sections,
            f.path().and_then(Path::parent),
        );
        let run = &run;
        let (table, recipes) = &self.results.ran_with;
        let incomplete: Vec<(String, String)> = run
            .cases
            .iter()
            .filter_map(|c| Some((c.name.clone(), self.loads.incomplete(&c.name)?)))
            .collect();
        let file = f.path().map_or(String::new(), |p| p.display().to_string());
        let sections_from = self
            .loads
            .sections_note
            .as_ref()
            .map_or("none".to_owned(), |(n, _)| n.clone());
        let software = format!("{} {}", crate::APP_NAME, crate::VERSION);
        let date = ohl_structure_export::report::today();
        let html =
            ohl_structure_export::report::report_html(&ohl_structure_export::report::ReportInput {
                structure: f.structure(),
                text: f.text_ref(),
                file: &file,
                sections_from: &sections_from,
                table,
                recipes,
                run,
                incomplete: &incomplete,
                software: &software,
                date: Some(&date),
            });
        let csv_path = out.with_extension("members.csv");
        let io = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
        std::fs::write(out, html).map_err(|e| io(out, e))?;
        std::fs::write(&csv_path, ohl_structure_export::report::members_csv(run))
            .map_err(|e| io(&csv_path, e))?;
        Ok(format!(
            "report written: {}, {}",
            out.display(),
            csv_path.display()
        ))
    }

    /// The FE results panel.
    pub fn results_ui(&mut self, ui: &mut egui::Ui) {
        self.results.poll();
        let Some(f) = &self.file else {
            return;
        };
        let t = f.structure().clone();
        if !t.detail().is_design() {
            ui.label(
                "Results need level 3: every member with a cross-section and a supported joint (or a \
                 model = \"….ohlfe\" file), or a pole the pole check can read. What is still \
                 missing is listed in the header.",
            );
            return;
        }
        self.loads.refresh(f);
        let table = self.loads.table().clone();
        let key = self.loads.key();
        let cases: Vec<String> = table.cases().into_iter().map(str::to_owned).collect();
        if !self.results.case.is_empty() && !cases.contains(&self.results.case) {
            self.results.case.clear();
        }
        let ctx = ui.ctx().clone();
        let mut run_now = false;
        let mut report = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Case:");
            let text = if self.results.case.is_empty() {
                "every case".to_owned()
            } else {
                self.results.case.clone()
            };
            egui::ComboBox::from_id_salt("results-case")
                .selected_text(text)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.results.case, String::new(), "every case");
                    for c in &cases {
                        ui.selectable_value(&mut self.results.case, c.clone(), c);
                    }
                });
            if !t.extensions.is_empty() {
                ui.label("Extension:").on_hover_text(
                    "The structure solved standing on this extension (its piece and legs, as \
                     the line's model of a placed structure); the 3D view shows the same. \
                     Choosing another solves again.",
                );
                let mut chosen = self.ext.shown.clone().filter(|n| t.extension(n).is_some());
                egui::ComboBox::from_id_salt("results-extension")
                    .selected_text(chosen.as_deref().unwrap_or("as written"))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut chosen, None, "as written");
                        for e in &t.extensions {
                            ui.selectable_value(
                                &mut chosen,
                                Some(e.name.clone()),
                                format!("{} (+{} m)", e.name, e.dz.si()),
                            );
                        }
                    });
                self.ext.shown = chosen;
            }
            let running = self.results.running();
            if ui
                .add_enabled(!running && !cases.is_empty(), egui::Button::new("▶ Run"))
                .on_hover_text(format!(
                    "Solve with the finite-element model and the pole check (each case at most \
                     {} s and {ITERATIONS} iterations)",
                    CASE_TIME.as_secs()
                ))
                .on_disabled_hover_text("No case in the load table, or a run is going on")
                .clicked()
            {
                run_now = true;
            }
            if let Some((started, _, cancel)) = &self.results.running {
                ui.spinner();
                let so_far = started.elapsed().as_secs_f64();
                let n = self.results.running_cases;
                match self.results.per_case {
                    Some(each) => {
                        let about = each.as_secs_f64() * n as f64;
                        ui.add(
                            egui::ProgressBar::new((so_far / about.max(0.01)).min(0.98) as f32)
                                .desired_width(120.0)
                                .text(format!("{so_far:.1} of about {about:.1} s")),
                        )
                        .on_hover_text(format!("{n} case(s), as long each as in the last run"));
                    }
                    None => {
                        ui.label(format!("solving {n} case(s)… {so_far:.1} s"));
                    }
                }
                if ui.button("Cancel").clicked() {
                    cancel.cancel();
                }
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            } else if let Some(took) = self.results.took {
                ui.label(
                    egui::RichText::new(format!("solved in {:.0} ms", took.as_secs_f64() * 1e3))
                        .weak(),
                );
            }
            report = ui
                .add_enabled(self.can_write_report(), egui::Button::new("Report…"))
                .on_hover_text(
                    "The structure report of these results: a printable HTML page and the \
                     members' results as CSV",
                )
                .on_disabled_hover_text("Run the cases first (results of the file as it is)")
                .clicked();
        });
        // The joints in the calculation (decided 2026-11-11): a lattice's,
        // honoured at level 4 only.
        let mut joints: Option<bool> = None;
        if t.model.is_none() && t.pole.is_none() && !t.members.is_empty() {
            ui.horizontal_wrapped(|ui| {
                let level4 = t.detail() == Detail::Joints;
                let mut on = t.joint_details == Some(true);
                let r = ui
                    .add_enabled(
                        level4 || on,
                        egui::Checkbox::new(&mut on, "Joint details in the calculation"),
                    )
                    .on_hover_text(JOINT_DETAILS_TIP)
                    .on_disabled_hover_text(format!(
                        "Needs level 4: {} member end(s) have no joint detail yet \
                         (Design \u{203a} Joint details). Until then the \
                         members are checked in the simple form.",
                        t.ends_without_joint_details().len()
                    ));
                if r.changed() {
                    joints = Some(on);
                }
                match (on, level4) {
                    (true, false) => {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            "not applied: the structure is level 3, not 4 — members checked in \
                             the simple form",
                        );
                    }
                    (true, true) => {
                        ui.label(egui::RichText::new("joint details taken").weak());
                    }
                    (false, _) if !t.connections.is_empty() => {
                        ui.label(
                            egui::RichText::new(
                                "members checked in the simple form; joint details not taken",
                            )
                            .weak(),
                        );
                    }
                    (false, _) => {}
                }
            });
        }
        // The estimated eccentricities (O45 A2): an option at level 3.
        let mut estimated: Option<bool> = None;
        if t.model.is_none() && t.pole.is_none() && !t.members.is_empty() {
            ui.horizontal_wrapped(|ui| {
                let taken = t.joint_details_taken();
                let mut on = ohl_structure_link::eccentricities::option_on(&t);
                let r = ui
                    .add_enabled(
                        !taken || on,
                        egui::Checkbox::new(&mut on, "Estimated eccentricities"),
                    )
                    .on_hover_text(ESTIMATED_TIP)
                    .on_disabled_hover_text(
                        "The joint details are taken (level 4): each end's own shift from its \
                         connection. The estimates are for level 3.",
                    );
                if r.changed() {
                    estimated = Some(on);
                }
                let last = match &self.results.results {
                    Some(Ok(run)) => run.estimates.as_ref(),
                    _ => None,
                };
                match (on, taken, last) {
                    (true, true, _) => {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            "not used: the joint details are taken (level 4)",
                        );
                    }
                    (true, false, Some(u)) => {
                        use ohl_structure_link::eccentricities::Source;
                        ui.label(
                            egui::RichText::new(format!(
                                "last run: {} end(s) with an offset, upper bound at {}, {} \
                                 of unknown sign in their own checks; estimated in {:.1} s, the \
                                 cases solved {}\u{00d7} in {:.1} s",
                                u.offsets,
                                u.estimates.count(Source::UpperBound),
                                u.sign_free,
                                u.estimates.seconds,
                                u.solves,
                                u.solve_seconds
                            ))
                            .weak(),
                        );
                    }
                    (true, false, None) => {
                        ui.label(egui::RichText::new("run to see their effect and time").weak());
                    }
                    (false, _, _) => {}
                }
            });
        }
        // End releases and bolt slip (stage 4.4): options of the run, for
        // this session only.
        if t.model.is_none() && t.pole.is_none() && !t.members.is_empty() {
            ui.horizontal_wrapped(|ui| {
                let o = &mut self.results.joint_options;
                ui.checkbox(&mut o.end_releases, "End releases from the bolts")
                    .on_hover_text(END_RELEASES_TIP);
                ui.checkbox(&mut o.bolt_slip, "Bolt slip")
                    .on_hover_text(BOLT_SLIP_TIP);
                if o.any() {
                    ui.label(
                        egui::RichText::new(
                            "this session only; each case also solved without them, each \
                             member's usage the larger of the two",
                        )
                        .weak(),
                    );
                }
            });
        }
        if let Some(on) = estimated
            && let Some(f) = self.file.as_mut()
        {
            let what = if on {
                "Estimated eccentricities on"
            } else {
                "Estimated eccentricities off"
            };
            f.edit(what, |doc, _| {
                ohl_structure_link::eccentricities::set_option(doc, on);
            });
        }
        if let Some(on) = joints
            && let Some(f) = self.file.as_mut()
        {
            let what = if on {
                "Joint details in the calculation"
            } else {
                "Members in the simple form"
            };
            f.edit(what, |doc, _| {
                ohl_structure_edit::connection_edits::set_joint_details(doc, on);
            });
        }
        // Another extension chosen: solve again.
        if self.results.results.is_some()
            && !self.results.running()
            && self.results.ran_ext != self.results_extension()
        {
            run_now = true;
        }
        if run_now {
            self.run_results(&ctx);
        }
        if report {
            self.report_dialog();
        }
        let stale = self.results.outdated(key);
        // A result older than the file is never green (2026-12-21).
        let now = |s: &ohl_structure_link::State| {
            if stale {
                s.clone().outdated()
            } else {
                s.clone()
            }
        };
        if stale {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "The file, the load table or the ticks above changed since: run again for \
                 results of them.",
            );
        }
        let run = match &self.results.results {
            None => {
                ui.label(
                    "Run solves the cases of the load table (Loads › Load table) on the \
                     structure's finite-element model, and with the pole check for a pole: a \
                     value typed there counts, rows without a value are left out. Each case runs \
                     under a time budget; Cancel stops it.",
                );
                return;
            }
            Some(Err(e)) => {
                error_label(ui, format!("not solved: {e}"));
                return;
            }
            Some(Ok(v)) => v.clone(),
        };
        ui.strong(format!(
            "Solved {}{}",
            extension_text(run.extension.as_deref()),
            if run.extension.is_some() {
                format!(" (the structure {} m higher)", run.dz)
            } else {
                String::new()
            }
        ));
        run_notes(ui, &self.results.red, &run.notes);
        // What a green result does not say (2026-12-21): folded to one
        // line, the list the report has.
        let gaps = ohl_structure_link::not_covered::not_covered(&t, &run, &self.results.ran_with.1);
        if !gaps.is_empty() {
            egui::CollapsingHeader::new(format!("Not covered by this run ({})", gaps.len()))
                .id_salt("results-not-covered")
                .show(ui, |ui| {
                    for g in &gaps {
                        ui.horizontal_wrapped(|ui| {
                            ui.strong(format!("{}:", g.what));
                            ui.label(&g.words);
                        });
                    }
                })
                .header_response
                .on_hover_text(
                    "What a full design needs beyond these results: parts the program does not \
                     check for this structure, extensions not solved, kinds of load case the \
                     table has none of. Click to open.",
                );
        }
        // Not a line's loads: said, wherever they are used (2026-12-21).
        let by_hand =
            ohl_structure_loads::typed_by_hand(self.loads.table(), self.loads.run_recipes());
        if !by_hand.is_empty() {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!(
                    "Loads {}: {}",
                    ohl_structure_loads::TYPED_BY_HAND,
                    by_hand.join("; ")
                ),
            )
            .on_hover_text(
                "The forces at the points of these cases were typed (Loads without a line, the \
                 Load case editor or the load table). In a line, open the structure from there: \
                 the line's own load cases take their place",
            );
        }
        // Per check: the largest usage and its case.
        egui::Grid::new("results-checks")
            .striped(true)
            .show(ui, |ui| {
                for h in ["check", "usage", "governing case", "what governs"] {
                    crate::style::header(ui, h, "");
                }
                ui.end_row();
                for s in &self.results.checks {
                    let state = now(&s.state);
                    ui.label(match s.check {
                        "members" => "members (FE)",
                        "plates" => "joints (plates, bolts)",
                        _ => "pole",
                    });
                    ui.colored_label(rgb(state_colour(&state)), pct(s.usage))
                        .on_hover_text(state_hover(&state));
                    ui.label(&s.case);
                    let plain = ui.visuals().text_color();
                    reason_ui(ui, &format!("{} governs", s.check), &s.governs, plain);
                    ui.end_row();
                    // Why it is not green: what its parts are marked with,
                    // equal ones once with their count (2026-12-21).
                    if !state.passes() {
                        for _ in 0..3 {
                            ui.label("");
                        }
                        why_ui(ui, s.check, &state);
                        ui.end_row();
                    }
                    if !s.failed.is_empty() {
                        ui.label("");
                        ui.colored_label(ui.visuals().error_fg_color, "not solved");
                        ui.label(
                            s.failed
                                .iter()
                                .map(|(c, _)| c.as_str())
                                .collect::<Vec<_>>()
                                .join(", "),
                        );
                        ui.label("");
                        ui.end_row();
                    }
                    // (O44 L34, question 72) The joints' rows at ends left
                    // for a hand detail, counted apart; their results are
                    // in the rows (the usage above included).
                    if s.hand.rows > 0 {
                        ui.label("  at ends left for a hand detail");
                        let u = s.hand.largest.as_ref().map(|l| l.0);
                        ui.colored_label(rgb(HAND_COLOUR), pct(u));
                        ui.label(s.hand.largest.as_ref().map_or("", |l| l.1.as_str()));
                        ui.colored_label(rgb(HAND_COLOUR), s.hand.words())
                            .on_hover_text(HAND_HELP);
                        ui.end_row();
                    }
                }
            });
        // Members over 100 %: what does it in seconds, where it is read
        // (2026-12-21: a person set ninety cross-sections by hand).
        let over = run
            .checks()
            .iter()
            .any(|s| s.check == "members" && s.usage.is_some_and(|u| u.is_nan() || u > 1.0));
        if over
            && ui
                .button("Choose the members…")
                .on_hover_text(
                    "The lightest cross-section per group that passes these load cases; nothing \
                     is written before Apply",
                )
                .clicked()
        {
            self.open_sizing_window();
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Shown:");
            let names: Vec<&str> = run.cases.iter().map(|c| c.name.as_str()).collect();
            let k = self.results.shown.min(names.len().saturating_sub(1));
            egui::ComboBox::from_id_salt("results-shown")
                .selected_text(names.get(k).copied().unwrap_or(""))
                .show_ui(ui, |ui| {
                    for (i, n) in names.iter().enumerate() {
                        ui.selectable_value(&mut self.results.shown, i, *n);
                    }
                });
            ui.checkbox(&mut self.results.deformed, "Deformed ×");
            ui.add(
                egui::DragValue::new(&mut self.results.scale)
                    .range(1.0..=100_000.0)
                    .speed(1.0),
            )
            .on_hover_text("The displacements drawn this many times larger");
            ui.checkbox(&mut self.results.reactions, "Reactions")
                .on_hover_text(
                    "Drawn as the loads on the foundations (arrows into the ground), the largest 4 m",
                );
        });
        // Every case at a glance: its usage over the checks, or why not
        // solved.
        egui::ScrollArea::vertical()
            .id_salt("results-cases")
            .max_height(if run.cases.len() > 12 { 160.0 } else { 70.0 })
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for (k, c) in run.cases.iter().enumerate() {
                    // A made case that repeats another with its pulls in
                    // another direction is shown on the other's line.
                    if self.loads.twin_of(&run, k).is_some() {
                        continue;
                    }
                    let incomplete = self.loads.incomplete(&c.name);
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(self.results.shown == k, c.name.as_str())
                            .clicked()
                        {
                            self.results.shown = k;
                        }
                        if let Some(text) = &incomplete {
                            // The usage of loads lacking a wire: not a pass.
                            ui.colored_label(
                                crate::load_cases_tab::INCOMPLETE,
                                format!("not checked — {text}"),
                            );
                        }
                        let mut parts = Vec::new();
                        match &c.fe {
                            Some(Ok(r)) => parts.push(match r.governing() {
                                Some(g) => format!("{} — member {}", pct(g.usage), g.id),
                                None => "no member has a capacity".into(),
                            }),
                            Some(Err(e)) => parts.push(format!("members: {e}")),
                            None => {}
                        }
                        match &c.pole {
                            Some(Ok(p)) => parts.push(format!("pole {}", pct(Some(p.usage)))),
                            Some(Err(e)) => parts.push(format!("pole: {e}")),
                            None => {}
                        }
                        let text = parts.join(" · ");
                        if incomplete.is_some() {
                            ui.weak(format!("({text} of the loads there are)"));
                        } else {
                            let Some(state) = self.results.case_states.get(k).map(now) else {
                                return;
                            };
                            let text = if state.passes() {
                                text
                            } else {
                                format!("{text} — {}", state.words())
                            };
                            ui.colored_label(rgb(state_colour(&state)), text)
                                .on_hover_text(state_hover(&state));
                        }
                        for (j, t) in run.cases.iter().enumerate() {
                            if self.loads.twin_of(&run, j) != Some(k) {
                                continue;
                            }
                            let Some(state) = self.results.case_states.get(j).map(now) else {
                                continue;
                            };
                            let text =
                                egui::RichText::new(format!("its twin {}", pct(state.usage)))
                                    .color(rgb(state_colour(&state)));
                            if ui
                                .selectable_label(self.results.shown == j, text)
                                .on_hover_text(format!("{}\n\n{}", t.name, state_hover(&state)))
                                .clicked()
                            {
                                self.results.shown = j;
                            }
                        }
                    });
                }
            });
        ui.separator();
        let Some(c) = run
            .cases
            .get(self.results.shown.min(run.cases.len().saturating_sub(1)))
        else {
            return;
        };
        if let Some(text) = self.loads.incomplete(&c.name) {
            ui.colored_label(
                crate::load_cases_tab::INCOMPLETE,
                format!(
                    "{}: {text} — the line's forces lack that wire: the results are \
                     incomplete (too low), not checked",
                    c.name
                ),
            );
        }
        let mut frame = None;
        egui::ScrollArea::vertical()
            .id_salt("case-results")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                if let Some(p) = &c.pole {
                    match p {
                        Ok(p) => pole_ui(ui, p),
                        Err(e) => {
                            error_label(ui, format!("{}: pole check: {e}", c.name));
                        }
                    }
                }
                match &c.fe {
                    Some(Ok(r)) => {
                        frame = offset_moments_ui(ui, r, &t);
                        case_ui(ui, r, (self.results.generation, self.results.shown));
                    }
                    Some(Err(e)) => {
                        error_label(ui, format!("{}: {e}", c.name));
                    }
                    None => {}
                }
            });
        if let Some(joint) = frame {
            self.make_frame_joint(&joint);
        }
    }
}

/// The moment of each attachment point's offset in one case (a rigid link
/// from its joint, 2026-10-21): applied at the joint where a frame member
/// meets it; left out where only trusses do, with the offer to make it a
/// frame joint (the joint returned when that is clicked).
fn offset_moments_ui(
    ui: &mut egui::Ui,
    r: &CaseResult,
    t: &ohl_structures::StructureType,
) -> Option<String> {
    if r.points.is_empty() {
        return None;
    }
    let mut frame = None;
    egui::CollapsingHeader::new(format!("Offset moments ({})", r.points.len()))
        .id_salt("offset-moments")
        .default_open(true)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(
                    "The moment r × F of each attachment point at an offset from its joint (a \
                     rigid link), kN·m, structure axes",
                )
                .small()
                .weak(),
            );
            egui::Grid::new("offset-moments-grid")
                .striped(true)
                .show(ui, |ui| {
                    for h in ["point", "joint", "Mx", "My", "Mz", "|M|", "at the joint"] {
                        crate::style::header(ui, h, "");
                    }
                    ui.end_row();
                    for p in &r.points {
                        let joint = t.point_link(&p.label).map(|(j, _)| j.to_owned());
                        ui.label(&p.label);
                        ui.label(joint.as_deref().unwrap_or("—"));
                        for m in p.moment {
                            ui.monospace(format!("{:8.2}", m / 1000.0));
                        }
                        ui.monospace(format!("{:8.2}", p.size() / 1000.0));
                        if p.applied {
                            ui.colored_label(crate::app::ok_color(ui), "applied");
                        } else {
                            ui.horizontal(|ui| {
                                ui.colored_label(ui.visuals().warn_fg_color, "left out")
                                    .on_hover_text(p.note.as_deref().unwrap_or(
                                        "no member that is always a frame meets the joint (trusses or tension-only members only): they cannot carry a moment",
                                    ));
                                if let Some(j) = &joint
                                    && ui
                                        .small_button("Make it a frame joint")
                                        .on_hover_text(
                                            "The members meeting the joint made frames (one \
                                             undo step): they then carry the moment; their \
                                             sections need iy, iz and torsion",
                                        )
                                        .clicked()
                                {
                                    frame = Some(j.clone());
                                }
                            });
                        }
                        ui.end_row();
                    }
                });
        });
    frame
}

/// One case's pole check.
fn pole_ui(ui: &mut egui::Ui, p: &PoleResult) {
    egui::CollapsingHeader::new(format!("Pole check — {}", pct(Some(p.usage))))
        .id_salt("pole-check")
        .default_open(true)
        .show(ui, |ui| {
            egui::Grid::new("pole-grid").num_columns(2).show(ui, |ui| {
                ui.strong("usage");
                let class = rgb(usage_colour(Some(p.usage), &p.governs));
                reason_ui(ui, "the pole", &p.governs, class);
                ui.end_row();
                ui.strong("ground moment");
                ui.label(format!(
                    "{:.1} kN·m (of it wind {:.1} kN·m), first order",
                    p.ground_moment / 1000.0,
                    p.wind_moment / 1000.0
                ));
                ui.end_row();
                ui.strong("P-Delta");
                ui.label(if p.p_delta {
                    format!(
                        "× {:.3} on the first-order moment {:.1} m above the ground",
                        p.amplification, p.height
                    )
                } else {
                    "not computed (the pole gives no modulus)".to_owned()
                });
                ui.end_row();
                ui.strong("wind on the pole (x; y)");
                ui.label(format!("{:.0}; {:.0} Pa", p.wind[0], p.wind[1]));
                ui.end_row();
            });
            crate::notes::show_warnings(ui, "pole-notes", 120.0, &p.notes);
        });
}

/// The widest a text of the results stands beside others, px.
const TEXT_WIDTH: std::ops::RangeInclusive<f32> = 160.0..=460.0;

/// `short` in the width there is; a click opens the `whole` text under it
/// ([`ohl_ui::notes::opening`]).
fn short_ui(ui: &mut egui::Ui, id: &str, short: &str, whole: &[String], colour: egui::Color32) {
    ui.scope(|ui| {
        let (least, most) = (*TEXT_WIDTH.start(), *TEXT_WIDTH.end());
        ui.set_max_width(ui.available_width().clamp(least, most));
        ohl_ui::notes::opening(ui, ("results", id), short, whole, colour);
    });
}

/// What governs, in a person's words in the width there is
/// ([`crate::design_steps::plain_reason`]), red where the check's own say that
/// something is not checked or not on the safe side, else in the colour
/// `other`; a click opens the check's own words (2026-12-29: they stood on the
/// hover, or ran out of the window).
fn reason_ui(ui: &mut egui::Ui, id: &str, governs: &str, other: egui::Color32) {
    let plain = bracket_closed(crate::design_steps::plain_reason(governs));
    let warns = |t: &str| crate::notes::tone(t) == ohl_ui::notes::Tone::Red;
    let text = match (warns(governs), warns(&plain)) {
        (true, false) if governs.contains(ohl_structure_link::state::NOT_SAFE_NOTE) => {
            format!("{plain}. NOT ON THE SAFE SIDE: see the whole text")
        }
        (true, false) => format!("{plain}. NOT CHECKED: see the whole text"),
        _ => plain,
    };
    let colour = crate::notes::red_or(ui, governs, other);
    short_ui(ui, id, &text, &[governs.to_owned()], colour);
}

/// `words` cut inside a bracket, the bracket closed over what is left out.
fn bracket_closed(words: String) -> String {
    let n = |c| words.matches(c).count();
    match n('(') > n(')') {
        true => format!("{} …)", words.trim_end_matches('…').trim_end()),
        false => words,
    }
}

/// Why a result does not pass: how many parts are in which state and the
/// first reason in short; a click opens every reason whole.
fn why_ui(ui: &mut egui::Ui, id: &str, state: &ohl_structure_link::State) {
    let mut short = state.words();
    if let Some(f) = state.findings.first() {
        short.push_str(&format!(": {}", ohl_document::notes::short(&f.why)));
    }
    let red = ui.visuals().error_fg_color;
    short_ui(ui, id, &short, &state.lines(), red);
}

/// The notes of `run` and of its cases that say something is not on the safe
/// side, not checked or over a limit ([`crate::notes::boxed`]), each once.
fn red_notes(run: &StructureRun) -> Vec<String> {
    let fe = |c: &ohl_structure_link::StructureCase| match &c.fe {
        Some(Ok(r)) => r.notes.clone(),
        _ => Vec::new(),
    };
    let pole = |c: &ohl_structure_link::StructureCase| match &c.pole {
        Some(Ok(p)) => p.notes.clone(),
        _ => Vec::new(),
    };
    let of_cases = run.cases.iter().flat_map(|c| [fe(c), pole(c)].concat());
    let mut seen = std::collections::HashSet::new();
    (run.notes.iter().cloned().chain(of_cases))
        .filter(|n| crate::notes::boxed(n) == ohl_ui::notes::Tone::Red && seen.insert(n.clone()))
        .collect()
}

/// The notes under the head line of the results: how many are not checked and
/// not on the safe side, whatever the usages say, then the red ones of the
/// run and of all its cases (`red`) and the `others` of the run, under their
/// headings.
fn run_notes(ui: &mut egui::Ui, red: &[String], others: &[String]) {
    if let Some(counts) = ohl_document::notes::counts(red) {
        let words = format!("{counts}, whatever the usages say: see below");
        ui.colored_label(ui.visuals().error_fg_color, words);
    }
    let others = (others.iter()).filter(|n| !red.contains(n));
    let all = red.iter().chain(others).map(|n| field_named(n));
    crate::notes::show_warnings(ui, "run-notes", 220.0, all);
}

/// A note of the calculation with the field of this window it asks for, in
/// place of the line of the file (2026-12-21).
fn field_named(note: &str) -> String {
    note.replace(
        "give [analysis] dead_load_factor",
        "give a dead-load factor (Design › Member cross-sections, first row)",
    )
}

/// The members' places in `r`, most used first; a usage that is not a
/// number first of all (`ohl_structure_link::usage_order`).
fn members_order(r: &CaseResult) -> Vec<usize> {
    let mut order: Vec<usize> = (0..r.members.len()).collect();
    order.sort_by(|&a, &b| {
        let u = |k: usize| r.members[k].usage.unwrap_or(-1.0);
        ohl_structure_link::usage_order(u(b), u(a))
    });
    order
}

/// One case's finite-element results. `shown`: (the run's number, the
/// case's place), what the members' order is kept for.
fn case_ui(ui: &mut egui::Ui, r: &CaseResult, shown: (u64, usize)) {
    egui::Grid::new("case-summary")
        .num_columns(2)
        .show(ui, |ui| {
            ui.strong("governing");
            match r.governing() {
                // (The usage in the colour of its class, what governs in
                // that of a note.)
                Some(g) => {
                    let class = rgb(usage_colour(g.usage, &g.governs));
                    ui.horizontal(|ui| {
                        ui.colored_label(
                            class,
                            format!("member {} — {}", g.id, pct(g.usage.or(Some(0.0)))),
                        );
                        reason_ui(ui, "governing", &g.governs, class);
                    });
                }
                None => {
                    ui.label("no member has a capacity");
                }
            };
            ui.end_row();
            // The joints that do not fit, counted apart (2026-11-19): as
            // given, and only as assumed — not detailed (D14).
            let misfit = ohl_structure_link::joints_not_fitting_with(&r.plates);
            if !misfit.is_empty() {
                let assumed = misfit.values().filter(|m| m.assumed).count();
                let given = misfit.len() - assumed;
                ui.strong("joints that do not fit");
                ui.horizontal_wrapped(|ui| {
                    if given > 0 {
                        ui.colored_label(rgb(DOES_NOT_FIT_COLOUR), format!("{given} as given"));
                    }
                    if assumed > 0 {
                        ui.colored_label(
                            rgb(DOES_NOT_FIT_ASSUMED_COLOUR),
                            format!("{assumed} as assumed — not detailed"),
                        );
                    }
                })
                .response
                .on_hover_text(
                    "Failing, without a usage. \"As assumed — not detailed\": they do not fit only \
                     where the placements were assumed (not given, not laid out by the joint \
                     layout).",
                );
                ui.end_row();
            }
            // (O44 L34, question 72) The rows at ends left for a hand
            // detail, counted apart.
            let hand = ohl_structure_link::hand_rows::hand_count([("", r.plates.as_slice())]);
            if hand.rows > 0 {
                ui.strong("rows at ends left for a hand detail");
                ui.colored_label(rgb(HAND_COLOUR), hand.words())
                    .on_hover_text(HAND_HELP);
                ui.end_row();
            }
            ui.strong("largest displacement");
            ui.label(r.largest_displacement().map_or("—".into(), |(j, d)| {
                format!("{:.1} mm at joint {j}", d * 1e3)
            }));
            ui.end_row();
            ui.strong("Σ loads (x; y; z up)")
                .on_hover_text("The table's loads and the self-weight, kN, structure axes");
            ui.label(format!("{} kN", kn(r.load_sum)));
            ui.end_row();
            ui.strong("Σ reactions");
            ui.label(format!("{} kN", kn(r.reaction_sum)));
            ui.end_row();
            let scale = r.load_sum.iter().map(|x| x.abs()).fold(1.0, f64::max);
            let ok = r.imbalance() <= 1e-6 * scale;
            ui.strong("equilibrium");
            ui.colored_label(
                if ok {
                    crate::app::ok_color(ui)
                } else {
                    ui.visuals().error_fg_color
                },
                format!("out of balance {:.3} N", r.imbalance()),
            );
            ui.end_row();
            ui.strong("solver");
            ui.label(format!(
                "{}, {} iteration(s), residual {:.1e}",
                if r.nonlinear {
                    "P-Delta"
                } else {
                    "first order"
                },
                r.iterations,
                r.residual
            ));
            ui.end_row();
        });
    let notes = r.notes.iter().map(|n| field_named(n));
    crate::notes::show_warnings(ui, "case-notes", 150.0, notes);
    egui::CollapsingHeader::new(format!("Reactions ({})", r.reactions.len()))
        .id_salt("reactions")
        .default_open(true)
        .show(ui, |ui| {
            egui::Grid::new("reactions-grid")
                .striped(true)
                .show(ui, |ui| {
                    for h in ["joint", "Fx [kN]", "Fy [kN]", "Fz [kN]", "M [kN·m]"] {
                        crate::style::header(ui, h, "");
                    }
                    ui.end_row();
                    for x in &r.reactions {
                        ui.label(&x.joint);
                        for f in x.force {
                            crate::style::num_label(ui, format!("{:.2}", f / 1000.0));
                        }
                        let m = x.moment.iter().map(|v| v * v).sum::<f64>().sqrt();
                        crate::style::num_label(ui, format!("{:.2}", m / 1000.0));
                        ui.end_row();
                    }
                });
        });
    egui::CollapsingHeader::new(format!("Members ({}), most used first", r.members.len()))
        .id_salt("members")
        .default_open(true)
        .show(ui, |ui| {
            // Most used first, a usage that is not a number first of all
            // (never hidden at the end): sorted once per run and case
            // shown (kept in egui's memory, performance review
            // 2026-10-26); only the rows in view drawn.
            let order: std::sync::Arc<Vec<usize>> = ui.data_mut(|d| {
                d.get_temp_mut_or_insert_with(egui::Id::new(("members-order", shown)), || {
                    std::sync::Arc::new(members_order(r))
                })
                .clone()
            });
            let mut table = crate::rows::Table::new(ui, "members-results", 4);
            table.header(
                ui,
                &[
                    ("member", ""),
                    ("axial [kN]", ""),
                    ("usage [%]", ""),
                    ("governs", ""),
                ],
            );
            table.rows(ui, order.len(), None, |c, i| {
                let m = &r.members[order[i]];
                c.cell(|ui| match &m.eccentric {
                    // Eccentric ends (connection shifts): marked, the
                    // words on hover (also in what governs).
                    Some(e) => ui.label(format!("{} (eccentric)", m.id)).on_hover_text(e),
                    None => ui.label(&m.id),
                });
                c.cell(|ui| {
                    crate::style::num_label(
                        ui,
                        format!(
                            "{:.2}{}",
                            m.axial / 1000.0,
                            if m.slack {
                                " slack"
                            } else if m.bowed {
                                " bowed"
                            } else {
                                ""
                            }
                        ),
                    )
                });
                c.cell(|ui| {
                    crate::style::num(ui, |ui| {
                        ui.colored_label(
                            rgb(usage_colour(m.usage, &m.governs)),
                            m.usage
                                .map_or("—".into(), |u| ohl_document::limit::percent(u, 0)),
                        )
                    })
                });
                c.cell(|ui| crate::notes::label(ui, &m.governs));
            });
        });
    // The optional climbing check (decided 2026-11-15): a list of its own —
    // the climbing load alone, the same in every case, not in the usage.
    if !r.climbing.is_empty() {
        egui::CollapsingHeader::new(format!(
            "Climbing ({}), alone — not a load case, most used first",
            r.climbing.len()
        ))
        .id_salt("climbing")
        .default_open(false)
        .show(ui, |ui| {
            let mut order: Vec<usize> = (0..r.climbing.len()).collect();
            order.sort_by(|&a, &b| {
                ohl_structure_link::usage_order(
                    r.climbing[b].usage.unwrap_or(f64::NAN),
                    r.climbing[a].usage.unwrap_or(f64::NAN),
                )
            });
            let mut table = crate::rows::Table::new(ui, "climbing-results", 3);
            table.header(ui, &[("member", ""), ("usage [%]", ""), ("check", "")]);
            table.rows(ui, order.len(), None, |c, i| {
                let m = &r.climbing[order[i]];
                c.cell(|ui| ui.label(&m.member));
                c.cell(|ui| {
                    crate::style::num(ui, |ui| {
                        ui.colored_label(
                            rgb(usage_colour(m.usage, &m.words)),
                            m.usage
                                .map_or("—".into(), |u| ohl_document::limit::percent(u, 0)),
                        )
                    })
                });
                c.cell(|ui| crate::notes::label(ui, &m.words));
            });
        });
    }
}
