// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Project › Structures › **Load cases of every structure by a design
//! code…** (2026-12-23; built, in active development, not approved yet): what
//! OHL-Structure's *Make the load cases…* and *Results › Run* do for one
//! placed structure, for all those worked on, in one table
//! ([`ohl_structure_link::line_cases`] holds what a row says, without any
//! drawing).
//!
//! - **Read** (when a plugin is chosen, on a thread): the line's values once,
//!   the plugin asked what each structure is, the cases kept looked at.
//! - The user **confirms** each kind; the program never does.
//! - **Create** writes the confirmed rows' cases beside the structure files,
//!   the files OHL-Structure reads and writes; in a project as one command
//!   (one undo).
//! - **Run** solves the confirmed rows whose cases are current; it is never
//!   started by itself. Its results are not kept in the project.
//!
//! The line changed since the table was read: said over it, no usage counts,
//! nothing is created or run before it is read again.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use eframe::egui;
use ohl_line::solve::flexible::CalculationLevel;
use ohl_structure_link::SectionLibrary;
use ohl_structure_link::line_cases::{
    Chosen, Estimate, LineRow, LineSummary, Ran, places_of, read_rows, run_rows,
};
use ohl_structure_link::line_inputs::{solved_words, structure_file};
use ohl_structure_link::line_report::LineReport;
use ohl_structure_link::made_cases::{self, MadeCases, Offer, kind_name};
use ohl_structure_link::many_placed::{ManyPlaced, ManyProgress, Place};
use ohl_structure_link::state::Standing;

use crate::app::Ready;
use crate::check_help as help;
use crate::dockable::Panel;
use crate::job::Job;
use crate::menu::error_label;
use crate::model::Model;
use crate::structure_app::LineInputs;

/// The height kept under the table for the row clicked, px.
const DETAIL_HEIGHT: f32 = 130.0;

/// Its page of the user guide.
pub const GUIDE: (&str, &str) = (
    "user-guide/line-made-cases",
    "load-cases-of-every-structure-by-a-design-code",
);

/// The window's title.
pub const TITLE: &str = "Load cases of every structure by a design code";

const INTRO: &str = "Makes the load cases a design code asks for on each structure of the line \
     and checks the structures with them. Confirm what each structure is, then Create, then Run.";

const MORE: &str = "The plugin proposes the kind of each structure from the wires at it. Only you \
     confirm it: a structure that is not confirmed gets no load cases, is not run and is counted \
     as not checked. When the line changes so that the plugin proposes another kind, or other \
     wires hang there, the confirmation is gone and the row says why. The load cases are the same \
     files OHL-Structure makes and reads (Loads \u{203a} Make the load cases\u{2026}): building \
     stages, groups of cases switched off and reliefs taken are entered there, for one structure, \
     and are kept when they are made again here. The usages are worked out on Run only and are \
     not kept in the project.";

/// What the table was read for: another one, and it is read again.
#[derive(Debug, Clone, PartialEq)]
struct Asked {
    /// The plugin (its name, its folder).
    plugin: (String, PathBuf),
    /// The structures ticked (none: those worked on).
    ticks: Option<Vec<String>>,
    /// The routes worked on.
    routes: Option<BTreeSet<String>>,
    /// Checks › Structure loads' local conditions and calculation level.
    local: bool,
    level: CalculationLevel,
}

/// The table as read.
pub struct Table {
    offer: Offer,
    /// The structures with a structure file; the rows start with theirs.
    places: Vec<Place>,
    /// A row per structure; after those of `places`, the ones without.
    pub rows: Vec<LineRow>,
    sections: Arc<SectionLibrary>,
    /// How the line's forces were solved, for the report.
    notes: Vec<String>,
    estimate: Estimate,
    /// The files of each of `places` as read.
    files: Vec<Files>,
}

/// The files of a placed structure the table is read from, as they were.
struct Files {
    /// When each was written: its structure file, the values typed over its
    /// loads, its load cases by a design code.
    written: [Option<std::time::SystemTime>; 3],
    /// The first two in full (written again the same is no change).
    read: [Option<Vec<u8>>; 2],
}

impl Files {
    fn paths(p: &Place) -> [PathBuf; 3] {
        [
            p.file.clone(),
            ohl_structure_link::placed_loads::typed_file(&p.file, Some(p.structure())),
            MadeCases::file_of(&p.file, p.structure()),
        ]
    }

    fn written(paths: &[PathBuf; 3]) -> [Option<std::time::SystemTime>; 3] {
        std::array::from_fn(|k| std::fs::metadata(&paths[k]).and_then(|m| m.modified()).ok())
    }

    fn of(p: &Place) -> Self {
        let paths = Self::paths(p);
        Self {
            written: Self::written(&paths),
            read: std::array::from_fn(|k| std::fs::read(&paths[k]).ok()),
        }
    }
}

/// How often the files of the structures are looked at.
const LOOK: std::time::Duration = std::time::Duration::from_secs(1);

impl Table {
    /// Its structures with their files, ready to be asked and run.
    fn many<'a>(&'a self, host: &'a ohl_plugins::WasmHost) -> ManyPlaced<'a> {
        ManyPlaced::new(self.places.clone(), &self.sections, host, &self.offer)
    }
}

/// What a table is read from (taken on the main thread).
struct Inputs {
    plugin: (String, PathBuf),
    line: LineInputs,
    line_name: String,
    sections: PathBuf,
    /// Each structure with its type and structure file (or why there is
    /// none).
    structures: Vec<(String, String, Result<PathBuf, String>)>,
    /// What the user set in the table before.
    chosen: BTreeMap<String, Chosen>,
    notes: Vec<String>,
}

/// Reads the table of `i`.
///
/// Expected cost: the line's load cases solved once (seconds for a long
/// line), some milliseconds a structure for the plugin, and the first cases
/// of one structure of each kind of body solved for the time of a run.
fn read(i: Inputs) -> Result<Table, String> {
    let host = ohl_structure_link::plugin_check::host()?;
    let (offers, problems) = made_cases::offers(host, std::slice::from_ref(&i.plugin));
    let Some(offer) = offers.into_iter().next() else {
        return Err(problems.into_iter().next().unwrap_or_else(|| {
            format!(
                "{} makes no load cases of structures: choose another design code",
                i.plugin.0
            )
        }));
    };
    let sections = ohl_structure_link::section_library(&i.sections)
        .map_err(|e| format!("the cross-section library: {e}"))?;
    let loads = i.line.compute()?;
    let (places, without) = places_of(&i.line, &loads, &i.line_name, i.structures);
    let mut table = Table {
        offer,
        files: places.iter().map(Files::of).collect(),
        places,
        rows: Vec::new(),
        sections: Arc::new(sections),
        notes: i.notes,
        estimate: Estimate::default(),
    };
    let (mut rows, estimate) = {
        let many = table.many(host);
        let rows = read_rows(&many, &i.chosen);
        let estimate = Estimate::measure(&many, &rows);
        (rows, estimate)
    };
    rows.extend(without);
    (table.rows, table.estimate) = (rows, estimate);
    Ok(table)
}

/// Which rows are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Show {
    #[default]
    All,
    NotConfirmed,
    Over,
    NotAllChecked,
    OutOfDate,
}

impl Show {
    const ALL: [Show; 5] = [
        Show::All,
        Show::NotConfirmed,
        Show::Over,
        Show::NotAllChecked,
        Show::OutOfDate,
    ];

    fn name(self) -> &'static str {
        match self {
            Show::All => "every structure",
            Show::NotConfirmed => "not confirmed",
            Show::Over => "over 100 %",
            Show::NotAllChecked => "not all checked",
            Show::OutOfDate => "load cases of an older line",
        }
    }

    fn has(self, r: &LineRow, said: &Said) -> bool {
        match self {
            Show::All => true,
            Show::NotConfirmed => !r.confirmed,
            Show::Over => r.result().is_some_and(|x| x.standing == Standing::Fails),
            Show::NotAllChecked => r.result().is_none() || !said.open.is_empty(),
            Show::OutOfDate => said.older.is_some(),
        }
    }
}

/// A row in words, made once per change of the table.
struct Said {
    /// What is not checked in it.
    open: Vec<String>,
    older: Option<String>,
    /// Why it cannot be run.
    not_runnable: Option<&'static str>,
    to_create: bool,
}

/// The table's columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Column {
    Picked,
    Structure,
    Type,
    Kind,
    Why,
    Confirmed,
    Cases,
    Usage,
    Governing,
    Open,
}

const COLUMNS: [(Column, &str, &str); 10] = [
    (
        Column::Picked,
        "",
        "Picked: what the buttons over the table are for",
    ),
    (Column::Structure, "Structure", "The structure in the line"),
    (Column::Type, "Type", "Its structure type (file)"),
    (
        Column::Kind,
        "Kind",
        "What the structure is for the design code: as the plugin proposes it, or as you chose it",
    ),
    (
        Column::Why,
        "Why",
        "The plugin's reason for its proposal; why a confirmation is gone",
    ),
    (
        Column::Confirmed,
        "Confirmed",
        "Your confirmation of the kind; the program never ticks it",
    ),
    (
        Column::Cases,
        "Load cases",
        "How many the design code asks for, and whether they are created",
    ),
    (
        Column::Usage,
        "Usage",
        "The largest usage over its load cases, after Run",
    ),
    (
        Column::Open,
        "Not checked",
        "What is left out or not checked, what is not on the safe side first",
    ),
    (
        Column::Governing,
        "Governing load case",
        "The load case of the largest usage, its clause and what governs there",
    ),
];

/// What runs in the background for some rows, by structure.
type Remade = Receiver<Result<Vec<LineRow>, String>>;

/// A run under way.
struct Running {
    rx: Receiver<Result<Vec<(String, Ran)>, String>>,
    progress: Arc<ManyProgress>,
}

/// The window.
#[derive(Default)]
pub struct LineCasesWindow {
    /// The window is open.
    pub open: bool,
    /// The plugin chosen (its folder); none: that of the Design code window.
    plugin: Option<PathBuf>,
    /// The structures ticked (none: those worked on).
    ticks: Option<Vec<String>>,
    /// The table, read on a thread.
    pub table: Job<Table>,
    /// What it was read for.
    asked: Option<Asked>,
    /// The states of the line it holds for: as read, and after each Create
    /// (its files are the project's too; an undo goes back to one of them).
    good: Vec<crate::revision::Revision>,
    /// The state of the line the last reading was started on.
    started: Option<crate::revision::Revision>,
    /// The files of its structures, last looked at.
    looked: Option<std::time::Instant>,
    /// A structure file or the values typed for a structure are others than
    /// it was read from.
    touched: bool,
    /// What the user set in it, by structure.
    chosen: BTreeMap<String, Chosen>,
    remaking: Option<Remade>,
    running: Option<Running>,
    /// The rows picked.
    picked: BTreeSet<String>,
    show: Show,
    search: String,
    sort: Option<(Column, bool)>,
    /// Counts the changes of the rows.
    changes: u64,
    /// The rows in words, by the changes.
    said: (u64, Vec<Said>),
    status: Option<(String, bool)>,
    /// What a click in the table asked for.
    asks: Vec<Ask>,
}

/// What the window asks the application to do.
#[derive(Debug, Clone, PartialEq)]
enum Ask {
    GoTo(String),
    Edit(String, String),
    Create,
    DesignCode,
    Report,
}

impl LineCasesWindow {
    /// Opens it on the plugin in `dir` (none: as it was).
    pub fn open_on(&mut self, dir: Option<PathBuf>) {
        self.open = true;
        if dir.is_some() {
            self.plugin = dir;
        }
    }

    /// Whether something runs in the background.
    pub fn busy(&self) -> bool {
        self.table.running() || self.remaking.is_some() || self.running.is_some()
    }

    /// What changed since the table was read (none: it holds, or there is
    /// none), for its report.
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        self.outdated(model, self.asked.as_ref())
    }

    /// The table as a report (none: not read yet); `stale`:
    /// [`LineCasesWindow::out_of_date`].
    pub fn report<'a>(&'a self, stale: Option<&'a str>) -> Option<LineReport<'a>> {
        match &self.table.result {
            Some(Ok(t)) => Some(LineReport {
                rows: &t.rows,
                offer: &t.offer,
                outdated: stale,
                notes: &t.notes,
            }),
            _ => None,
        }
    }

    /// Counts the tables read and the changes made in them.
    pub fn runs(&self) -> (u64, u64) {
        (self.table.generation, self.changes)
    }

    fn changed(&mut self) {
        self.changes += 1;
    }

    fn rows(&self) -> &[LineRow] {
        match &self.table.result {
            Some(Ok(t)) => &t.rows,
            _ => &[],
        }
    }

    /// Reads the table for `asked`, what the user set in it kept.
    fn start(&mut self, asked: Asked, model: &Model, ctx: &egui::Context) {
        if self.table.must_wait(model) {
            return;
        }
        let ids = match &asked.ticks {
            Some(t) => t.clone(),
            None => worked_ids(model),
        };
        let types = model.types.as_ref().map(|(t, _)| t);
        let structures = (ids.into_iter())
            .filter(|id| model.line.structure(id).is_some())
            .map(|id| {
                let (t, file) = structure_file(&model.line, types, &id);
                (id, t, file)
            })
            .collect();
        let inputs = Inputs {
            plugin: asked.plugin.clone(),
            line: crate::structure_app::inputs_of(model, asked.local, asked.level),
            line_name: crate::structure_app::line_name(model),
            sections: model.sections_folder(),
            structures,
            chosen: self.chosen.clone(),
            notes: (model.line.reference_note().into_iter())
                .chain(crate::structure_app::models_file_note(model))
                .chain([solved_words(asked.level, asked.local)])
                .collect(),
        };
        self.asked = Some(asked);
        self.touched = false;
        self.status = None;
        let now = model.revision();
        self.started = Some(now);
        // (Compared by itself, [`Self::outdated`]: its own changes of the line
        // leave the table as it is.)
        let nothing = crate::revision::Asked::nothing();
        self.table.start_at(ctx, now, nothing, move || read(inputs));
    }

    /// Takes the answers that came.
    fn poll(&mut self) {
        let before = self.table.generation;
        self.table.poll();
        if self.table.generation != before {
            self.good = self.started.into_iter().collect();
            let ids: BTreeSet<String> = self.rows().iter().map(|r| r.structure.clone()).collect();
            self.picked.retain(|p| ids.contains(p));
            self.changed();
        }
        if let Some(rx) = self.remaking.take() {
            match rx.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => self.remaking = Some(rx),
                Ok(Ok(new)) => {
                    if let Some(Ok(t)) = &mut self.table.result {
                        for n in new {
                            if let Some(r) = t.rows.iter_mut().find(|r| r.structure == n.structure)
                            {
                                *r = n;
                            }
                        }
                    }
                    self.changed();
                }
                Ok(Err(e)) => self.status = Some((e, true)),
                Err(_) => self.status = Some(("the plugin's run stopped".into(), true)),
            }
        }
        if let Some(run) = self.running.take() {
            match run.rx.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => self.running = Some(run),
                Ok(Ok(ran)) => {
                    let stopped = run.progress.stopped();
                    let now = run.progress.now();
                    if let Some(Ok(t)) = &mut self.table.result {
                        for (id, ran) in ran {
                            if let Some(r) = t.rows.iter_mut().find(|r| r.structure == id) {
                                r.ran = ran;
                            }
                        }
                    }
                    self.status = Some((
                        format!(
                            "{} of {} structures run in {:.1} s{}",
                            now.done,
                            now.of,
                            now.seconds,
                            if stopped {
                                ": stopped, the others are not run"
                            } else {
                                ""
                            }
                        ),
                        false,
                    ));
                    self.changed();
                }
                Ok(Err(e)) => self.status = Some((e, true)),
                Err(_) => self.status = Some(("the run broke off".into(), true)),
            }
        }
    }

    /// Looks at the structures' files now and then: load cases written or
    /// taken away elsewhere (OHL-Structure, an undo) are read again, another
    /// structure file or other typed values make the table out of date.
    fn look_at_files(&mut self) {
        if self.busy() || self.looked.is_some_and(|t| t.elapsed() < LOOK) {
            return;
        }
        self.looked = Some(std::time::Instant::now());
        let Some(Ok(t)) = &mut self.table.result else {
            return;
        };
        let mut changed = false;
        for ((p, f), r) in t.places.iter().zip(&mut t.files).zip(&mut t.rows) {
            let paths = Files::paths(p);
            let now = Files::written(&paths);
            if now == f.written {
                continue;
            }
            for k in 0..2 {
                if now[k] != f.written[k] && std::fs::read(&paths[k]).ok() != f.read[k] {
                    self.touched = true;
                }
            }
            if now[2] != f.written[2] {
                let (kept, problem) = match MadeCases::of_placed(&p.file, p.structure()) {
                    Ok(m) => (m, None),
                    Err(e) => (None, Some(e)),
                };
                if (&kept, &problem) != (&r.kept, &r.kept_problem) {
                    (r.kept, r.kept_problem, r.ran) = (kept, problem, Ran::No);
                    changed = true;
                }
            }
            f.written = now;
        }
        if changed {
            self.changed();
        }
    }

    /// The structures `ids` asked again with what is set in them.
    fn ask_again(&mut self, ids: &[String], ctx: &egui::Context) {
        let Some(Ok(t)) = &self.table.result else {
            return;
        };
        let places: Vec<Place> = (t.places.iter())
            .filter(|p| ids.iter().any(|i| i == p.structure()))
            .cloned()
            .collect();
        let (offer, sections, chosen) = (t.offer.clone(), t.sections.clone(), self.chosen.clone());
        self.remaking = Some(on_thread(ctx, move || {
            let host = ohl_structure_link::plugin_check::host()?;
            let many = ManyPlaced::new(places, &sections, host, &offer);
            Ok(read_rows(&many, &chosen))
        }));
    }

    /// Gives the structures `ids` the kind `kind`: chosen by the user, to be
    /// confirmed on its own.
    fn set_kind(&mut self, ids: &[String], kind: &str, ctx: &egui::Context) {
        let mut asked = Vec::new();
        for r in self.rows() {
            if ids.contains(&r.structure) && r.can_choose() && r.entries.kind != kind {
                asked.push((
                    r.structure.clone(),
                    Chosen {
                        kind: kind.to_owned(),
                        confirmed: false,
                        now: r.now.clone(),
                    },
                ));
            }
        }
        if asked.is_empty() {
            return;
        }
        let ids: Vec<String> = asked.iter().map(|(id, _)| id.clone()).collect();
        self.chosen.extend(asked);
        self.ask_again(&ids, ctx);
    }

    /// Confirms the kinds of the structures `ids`, or takes it back.
    fn confirm(&mut self, ids: &[String], on: bool) {
        let mut set = Vec::new();
        if let Some(Ok(t)) = &mut self.table.result {
            for r in t.rows.iter_mut().filter(|r| ids.contains(&r.structure)) {
                r.confirm(on);
                set.push((r.structure.clone(), r.chosen()));
            }
        }
        self.chosen.extend(set);
        self.changed();
    }

    /// Runs every row that can be run.
    fn run(&mut self, ctx: &egui::Context) {
        let Some(Ok(t)) = &mut self.table.result else {
            return;
        };
        let which: Vec<usize> = (t.rows.iter().enumerate())
            .filter(|(_, r)| r.not_runnable().is_none())
            .map(|(k, _)| k)
            .collect();
        if which.is_empty() {
            return;
        }
        let work = which.iter().map(|&k| t.estimate.of(&t.rows[k])).collect();
        let progress = Arc::new(ManyProgress::new(work));
        for &k in &which {
            t.rows[k].ran = Ran::No;
        }
        let mut rows = t.rows.clone();
        let (places, sections, offer) = (t.places.clone(), t.sections.clone(), t.offer.clone());
        let p = progress.clone();
        let rx = on_thread(ctx, move || {
            let host = ohl_structure_link::plugin_check::host()?;
            let many = ManyPlaced::new(places, &sections, host, &offer);
            run_rows(&many, &mut rows, &which, &p);
            Ok((which.iter())
                .map(|&k| (rows[k].structure.clone(), rows[k].ran.clone()))
                .collect())
        });
        self.running = Some(Running { rx, progress });
        self.status = None;
        self.changed();
    }

    /// The rows in words, made again when they changed.
    fn said(&mut self) -> &[Said] {
        if self.said.0 != self.changes || self.said.1.len() != self.rows().len() {
            let said = (self.rows().iter())
                .map(|r| Said {
                    open: r.open(),
                    older: r.older(),
                    not_runnable: r.not_runnable(),
                    to_create: r.to_create(),
                })
                .collect();
            self.said = (self.changes, said);
        }
        &self.said.1
    }

    /// Why the table is not of the line as it is (none: it is).
    fn outdated(&self, model: &Model, asked: Option<&Asked>) -> Option<String> {
        if !matches!(self.table.result, Some(Ok(_))) {
            return None;
        }
        let now = model.revision();
        let uses = crate::revision::Uses::LINE;
        if let Some(what) = self.good.last().and_then(|g| g.changed(&now, uses))
            && !(self.good.iter()).any(|g| g.changed(&now, uses).is_none())
        {
            return Some(what);
        }
        if self.touched {
            return Some("a structure file or the loads typed for a structure".into());
        }
        (asked != self.asked.as_ref()).then(|| "what the table is of".into())
    }
}

/// What Checks › Structure loads says when structures among `ids` have load
/// cases by a design code: they are not in its usage (none: none have).
pub fn not_in_structure_loads(model: &Model, ids: &[String]) -> Option<String> {
    let (types, _) = model.types.as_ref()?;
    let n = (ids.iter())
        .filter(|id| {
            let t = (model.line.structure(id)).and_then(|s| s.structure_type.as_deref());
            t.and_then(|t| types.path(t))
                .is_some_and(|f| MadeCases::file_of(f, id).is_file())
        })
        .count();
    (n > 0).then(|| {
        format!(
            "{n} of the structures {} load cases by a design code, which are not in these \
             results: Project \u{203a} Structures \u{203a} Load cases of every structure by a \
             design code\u{2026}",
            if n == 1 { "has" } else { "have" }
        )
    })
}

/// The structures of the routes worked on, else the line's, in its order.
fn worked_ids(model: &Model) -> Vec<String> {
    let on = model.scope();
    (model.line.structures.iter())
        .filter(|s| on.as_ref().is_none_or(|o| o.structures.contains(&s.id)))
        .map(|s| s.id.clone())
        .collect()
}

fn on_thread<T: Send + 'static>(
    ctx: &egui::Context,
    work: impl FnOnce() -> T + Send + 'static,
) -> Receiver<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let _ = tx.send(work());
        ctx.request_repaint();
    });
    rx
}

/// Writes the load cases of every confirmed row whose file is not theirs:
/// into the project as one command (one undo), else beside the structure
/// files. What was done, in words.
pub fn create(r: &mut Ready) -> Result<String, String> {
    let mut files = Vec::new();
    let mut cases = 0;
    for row in r.line_cases.rows().iter().filter(|r| r.to_create()) {
        let Ok(m) = &row.made else { continue };
        cases += m.cases.len();
        let at = ohl_structure_loads::made_cases_path(&row.file, &row.structure);
        files.push((row.structure.clone(), at, m.to_toml()?));
    }
    if files.is_empty() {
        return Err("nothing to create: no confirmed structure without its load cases".into());
    }
    let shipped = ohl_core::files::shipped_library("structures");
    if files.iter().any(|(_, at, _)| at.starts_with(&shipped)) {
        return Err(
            "the structure types are those shipped with the program: nothing is written there. \
             Import them into the project first (Project \u{203a} Structures \u{203a} Structure \
             library)"
                .into(),
        );
    }
    let of = |n: usize, one: &str, more: &str| format!("{n} {}", if n == 1 { one } else { more });
    let what = format!(
        "load cases by a design code of {}: {}",
        of(files.len(), "structure", "structures"),
        of(cases, "case", "cases")
    );
    let in_project = match (&r.model.library_dir, &r.model.editing) {
        (Some(work), Ok(_)) => files.iter().all(|(_, at, _)| at.starts_with(work)),
        (Some(_), Err(why)) => return Err(format!("the project cannot be written: {why}")),
        (None, _) => false,
    };
    if in_project {
        let puts: Vec<(String, String, String)> = files
            .iter()
            .map(|(_, at, text)| {
                let name = at
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                ("loads".to_owned(), name, text.clone())
            })
            .collect();
        let e = r.model.editing.as_ref().map_err(Clone::clone)?;
        let commands = (e.session.library_puts(&e.user, &puts)).map_err(|e| e.to_string())?;
        let command = ohl_session::Command::Batch { commands };
        let done = r.perform(crate::edit::Action::Command {
            what: what.clone(),
            command,
        });
        if !done {
            return Err(match &r.status {
                Some((e, _)) => e.clone(),
                None => "the project did not take them".into(),
            });
        }
    } else {
        for (n, (_, at, text)) in files.iter().enumerate() {
            ohl_structure_edit::write_whole(at, text.as_bytes()).map_err(|e| {
                format!(
                    "{n} of {} written, then: {}: {e}",
                    files.len(),
                    at.display()
                )
            })?;
        }
    }
    // The table is of the line as it is with them.
    let now = r.model.revision();
    let w = &mut r.line_cases;
    if let Some(Ok(t)) = &mut w.table.result {
        for (id, _, text) in &files {
            if let Some(row) = t.rows.iter_mut().find(|r| r.structure == *id) {
                row.kept = Some(MadeCases::parse(text)?);
                row.kept_problem = None;
                row.ran = Ran::No;
            }
        }
    }
    w.good.push(now);
    if let Some(Ok(t)) = &mut w.table.result {
        // (Seen as written: taken away by an undo within the second, the
        // next look must find a difference.)
        for (p, f) in t.places.iter().zip(&mut t.files) {
            f.written[2] = Files::written(&Files::paths(p))[2];
        }
    }
    w.changed();
    Ok(format!("{what} created"))
}

/// The window, when open; what is under way goes on when it is closed.
pub fn window(ctx: &egui::Context, r: &mut Ready, plugins: &crate::plugins::Plugins) {
    r.line_cases.poll();
    if r.line_cases.open || r.reports.open {
        r.line_cases.look_at_files();
    }
    if !r.line_cases.open {
        return;
    }
    let choices: Vec<crate::codes::Choice> = crate::codes::choices(plugins)
        .into_iter()
        .filter(|c| c.problem.is_none())
        .collect();
    let w = &mut r.line_cases;
    if w.plugin.is_none() {
        w.plugin = r.design_code.plugin.clone().or(match choices.as_slice() {
            [one] => Some(one.dir.clone()),
            _ => None,
        });
    }
    let chosen = choices.iter().find(|c| Some(&c.dir) == w.plugin.as_ref());
    let asked = chosen.map(|c| Asked {
        plugin: (c.name.clone(), c.dir.clone()),
        ticks: w.ticks.clone(),
        routes: r.model.working_on().cloned(),
        local: r.loads.local,
        level: r.loads.level_for(&r.model.line),
    });
    // Read by itself once; after that when the user says so.
    if w.asked.is_none()
        && !w.busy()
        && let Some(a) = &asked
    {
        w.start(a.clone(), &r.model, ctx);
    }
    let mut open = true;
    help::window(
        ctx,
        Panel::LineCases,
        TITLE,
        [1180.0, 760.0],
        &mut open,
        |ui| w.ui(ui, &r.model, &r.selection, &choices, asked.as_ref()),
    );
    w.open = open;
    if w.busy() {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    for ask in std::mem::take(&mut w.asks) {
        match ask {
            Ask::GoTo(id) => r.go_to_structure(&id),
            Ask::Edit(structure_type, id) => r.edit_in_structure_app(&structure_type, Some(&id)),
            Ask::DesignCode => {
                r.design_code.open = true;
                if r.design_code.plugin.is_none() {
                    r.design_code.plugin.clone_from(&r.line_cases.plugin);
                }
            }
            Ask::Report => {
                r.reports.show(&r.model, r.case);
                r.reports.kind = crate::reports::Kind::DesignCode;
                r.reports.start_when_shown = true;
            }
            Ask::Create => {
                r.line_cases.status = Some(match create(r) {
                    Ok(m) => (m, false),
                    Err(e) => (e, true),
                });
            }
        }
    }
}

impl LineCasesWindow {
    fn ui(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        selection: &crate::selection::Selection,
        choices: &[crate::codes::Choice],
        asked: Option<&Asked>,
    ) {
        let outdated = self.outdated(model, asked);
        // (Down to the footer; the table in it scrolls on its own.)
        let room = help::room(ui, "line-cases");
        let body = egui::ScrollArea::vertical()
            .id_salt("line-cases-body")
            .auto_shrink([false, false])
            .max_height(room);
        let below = ui.cursor().top() + room;
        body.show(ui, |ui| {
            crate::tool_ui::intro(ui, INTRO, MORE, GUIDE);
            self.scope_ui(ui, model, choices);
            if let Some(what) = &outdated
                && again_banner(ui, what, !self.busy())
                && let Some(a) = asked
            {
                self.start(a.clone(), model, ui.ctx());
            }
            if self.table.running() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    let s = self.table.elapsed().map_or(0.0, |t| t.as_secs_f64());
                    ui.label(format!(
                        "Solving the line in its load cases and asking the design code about \
                         every structure\u{2026} {s:.0} s"
                    ));
                });
            }
            match &self.table.result {
                Some(Ok(_)) => self.table_ui(ui, selection, outdated.is_some(), below),
                Some(Err(e)) if !self.table.running() => {
                    error_label(ui, e.as_str());
                    ui.horizontal(|ui| {
                        self.design_code_button(ui);
                        if ui.button("Read again").clicked()
                            && let Some(a) = asked
                        {
                            self.start(a.clone(), model, ui.ctx());
                        }
                    });
                }
                _ => {}
            }
        });
        help::footer(ui, "line-cases", |ui| {
            self.footer_ui(ui, outdated.is_some())
        });
    }

    fn design_code_button(&mut self, ui: &mut egui::Ui) {
        if ui
            .button("Design code\u{2026}")
            .on_hover_text(
                "Project \u{203a} Criteria \u{203a} Design code\u{2026}: Generate adds the weather \
                 cases and load cases of the code to the line",
            )
            .clicked()
        {
            self.asks.push(Ask::DesignCode);
        }
    }

    /// The design code and the structures.
    fn scope_ui(&mut self, ui: &mut egui::Ui, model: &Model, choices: &[crate::codes::Choice]) {
        ui.horizontal_wrapped(|ui| {
            ui.strong("1 Design code");
            if choices.is_empty() {
                ui.label(
                    "No design-code plugin in use: install one or add its folder (File \u{203a} \
                     Plugins \u{203a} Plugin manager).",
                );
                return;
            }
            let name = choices
                .iter()
                .find(|c| Some(&c.dir) == self.plugin.as_ref())
                .map_or("\u{2014} choose a code \u{2014}", |c| c.name.as_str());
            egui::ComboBox::from_id_salt("line-cases-plugin")
                .selected_text(name)
                .width(260.0)
                .show_ui(ui, |ui| {
                    for c in choices {
                        ui.selectable_value(&mut self.plugin, Some(c.dir.clone()), &c.name)
                            .on_hover_text(&c.description);
                    }
                });
            self.design_code_button(ui);
            if let Some(Ok(t)) = &self.table.result {
                ui.label(
                    egui::RichText::new(format!(
                        "{}, {}",
                        t.offer.offered.code,
                        t.offer.by.words()
                    ))
                    .small()
                    .weak(),
                );
            }
        });
        let words = match &self.ticks {
            Some(t) => format!("{} ticked", t.len()),
            None => match model.work_routes_words() {
                Some(r) => format!("those worked on: {r}"),
                None => "the whole line".into(),
            },
        };
        egui::CollapsingHeader::new(format!("2 Structures ({words})"))
            .id_salt("line-cases-structures")
            .show(ui, |ui| {
                let rows = model.object_rows(crate::object_list::Kind::Structures);
                let how = crate::tick_list::How {
                    note: crate::check_ui::RUN_TOO,
                    bare: false,
                    untouched: crate::tick_list::Untouched::Worked,
                };
                crate::tick_list::object_ticks(
                    ui,
                    "line-cases-structures",
                    &rows,
                    how,
                    &mut self.ticks,
                    160.0,
                );
            });
    }

    /// The head line, what holds for many rows, the picks, the table and the
    /// row looked at.
    fn table_ui(
        &mut self,
        ui: &mut egui::Ui,
        selection: &crate::selection::Selection,
        outdated: bool,
        bottom: f32,
    ) {
        self.said();
        let Some(Ok(t)) = &self.table.result else {
            return;
        };
        let summary = LineSummary::of(&t.rows, outdated);
        let words = summary.words();
        let colour = if summary.over > 0 {
            ui.visuals().error_fg_color
        } else if summary.all_checked() {
            ui.visuals().text_color()
        } else {
            crate::check_help::note_colour(ui, &words)
        };
        ui.add_space(4.0);
        ui.colored_label(colour, egui::RichText::new(words).strong());
        if let Some(l) = summary.largest_words() {
            ui.label(l);
        }
        // Why cases could not be made, the same words once.
        let mut why: Vec<(&str, usize)> = Vec::new();
        for r in &t.rows {
            if let Err(e) = &r.made {
                match why.iter_mut().find(|(w, _)| w == e) {
                    Some((_, n)) => *n += 1,
                    None => why.push((e, 1)),
                }
            }
        }
        why.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let lines: Vec<String> = (why.iter().take(3))
            .map(|(w, n)| format!("No load cases for {n} of {} structures: {w}", t.rows.len()))
            .collect();
        let kinds: Vec<(String, String)> = (t.offer.offered.kinds.iter())
            .map(|k| (k.id.clone(), k.name.clone()))
            .collect();
        for l in &lines {
            error_label(ui, l.as_str());
        }
        let shown = self.shown();
        self.picks_ui(ui, &shown, &kinds, outdated);
        let height = (bottom - ui.cursor().top() - DETAIL_HEIGHT - 12.0).max(120.0);
        self.rows_ui(ui, &shown, &kinds, selection, outdated, height);
        self.detail_ui(ui, selection);
    }

    /// The rows shown, in order.
    fn shown(&self) -> Vec<usize> {
        let q = self.search.trim().to_lowercase();
        let rows = self.rows();
        let said = &self.said.1;
        let mut out: Vec<usize> = (0..rows.len())
            .filter(|&k| self.show.has(&rows[k], &said[k]))
            .filter(|&k| {
                let r = &rows[k];
                q.is_empty()
                    || r.structure.to_lowercase().contains(&q)
                    || r.structure_type.to_lowercase().contains(&q)
                    || r.result()
                        .is_some_and(|x| x.case.to_lowercase().contains(&q))
            })
            .collect();
        if let Some((c, asc)) = self.sort {
            let text = |k: usize| match c {
                Column::Structure => rows[k].structure.clone(),
                Column::Type => rows[k].structure_type.clone(),
                Column::Kind => rows[k].entries.kind.clone(),
                Column::Why => rows[k].why(),
                Column::Governing => rows[k].result().map_or(String::new(), |r| r.case.clone()),
                Column::Open => said[k].open.first().cloned().unwrap_or_default(),
                _ => String::new(),
            };
            let number = |k: usize| match c {
                Column::Picked => f64::from(u8::from(!self.picked.contains(&rows[k].structure))),
                Column::Confirmed => f64::from(u8::from(rows[k].confirmed)),
                Column::Cases => rows[k].made.as_ref().map_or(0.0, |m| m.cases.len() as f64),
                Column::Usage => match &rows[k].ran {
                    Ran::Done(r) => r.usage.unwrap_or(-1.0),
                    _ => -1.0,
                },
                Column::Open => said[k].open.len() as f64,
                _ => 0.0,
            };
            out.sort_by(|&a, &b| {
                let o = number(a)
                    .total_cmp(&number(b))
                    .then_with(|| text(a).cmp(&text(b)));
                if asc { o } else { o.reverse() }
            });
        }
        out
    }

    /// The filter and what is done to the rows picked.
    fn picks_ui(
        &mut self,
        ui: &mut egui::Ui,
        shown: &[usize],
        kinds: &[(String, String)],
        outdated: bool,
    ) {
        let busy = self.busy();
        ui.horizontal_wrapped(|ui| {
            ui.label("Show");
            egui::ComboBox::from_id_salt("line-cases-show")
                .selected_text(self.show.name())
                .show_ui(ui, |ui| {
                    for s in Show::ALL {
                        ui.selectable_value(&mut self.show, s, s.name());
                    }
                });
            let label = ui.label("Search");
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("structure, type, load case")
                    .desired_width(150.0),
            )
            .labelled_by(label.id);
            ui.label(
                egui::RichText::new(format!("{} of {} shown", shown.len(), self.rows().len()))
                    .small()
                    .weak(),
            );
            ui.separator();
            let ids = |rows: &[LineRow]| -> Vec<String> {
                shown.iter().map(|&k| rows[k].structure.clone()).collect()
            };
            if ui
                .button("Pick those shown")
                .on_hover_text("Picks every row shown; it confirms nothing")
                .clicked()
            {
                let all = ids(self.rows());
                self.picked.extend(all);
            }
            if ui
                .add_enabled(!self.picked.is_empty(), egui::Button::new("Pick none"))
                .clicked()
            {
                self.picked.clear();
            }
            let n = self.picked.len();
            let on = n > 0 && !busy && !outdated;
            let picked: Vec<String> = self.picked.iter().cloned().collect();
            let mut kind = None;
            ohl_ui::in_row::whole_enabled(ui, "kind-of-picked", on, |ui| {
                egui::ComboBox::from_id_salt("line-cases-kind-of-picked")
                    .selected_text(format!("Kind of the {n} picked\u{2026}"))
                    .show_ui(ui, |ui| {
                        for (id, name) in kinds {
                            if ui.selectable_label(false, name).clicked() {
                                kind = Some(id.clone());
                            }
                        }
                    });
            });
            if let Some(k) = kind {
                self.set_kind(&picked, &k, ui.ctx());
            }
            if ui
                .add_enabled(on, egui::Button::new(format!("Confirm the {n} picked")))
                .on_hover_text(
                    "Confirms the kind shown in each row picked. Look at them first: the kind \
                     decides which load cases the code asks for",
                )
                .on_disabled_hover_text(if outdated {
                    "Read the table again first"
                } else {
                    "Pick rows first (the tick at the left of a row)"
                })
                .clicked()
            {
                self.confirm(&picked, true);
            }
            if ui
                .add_enabled(on, egui::Button::new("Take it back"))
                .on_hover_text("The rows picked are not confirmed any more")
                .clicked()
            {
                self.confirm(&picked, false);
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn rows_ui(
        &mut self,
        ui: &mut egui::Ui,
        shown: &[usize],
        kinds: &[(String, String)],
        selection: &crate::selection::Selection,
        outdated: bool,
        height: f32,
    ) {
        let free = !self.busy() && !outdated;
        let mut confirm = None;
        let mut kind = None;
        egui::ScrollArea::both()
            .id_salt("line-cases-table")
            .auto_shrink([false, false])
            .max_height(height)
            .show(ui, |ui| {
                let mut table = crate::rows_in_view::Table::new(ui, "line-cases", COLUMNS.len())
                    .spacing(help::GRID_SPACING[0], help::GRID_SPACING[1])
                    .resizable(ui, "line-cases");
                table.header_cells(ui, |c| {
                    for (column, head, tip) in COLUMNS {
                        c.cell(|ui| {
                            let arrow = match self.sort {
                                Some((s, up)) if s == column => {
                                    if up {
                                        " \u{23f6}"
                                    } else {
                                        " \u{23f7}"
                                    }
                                }
                                _ => "",
                            };
                            let text = if head.is_empty() { "\u{2714}" } else { head };
                            let text = egui::RichText::new(format!("{text}{arrow}")).strong();
                            if ui
                                .add(egui::Label::new(text).sense(egui::Sense::click()))
                                .on_hover_text(format!(
                                    "{tip}\n\nClick to sort by this column (again: the other way)"
                                ))
                                .clicked()
                            {
                                self.sort = match self.sort {
                                    Some((s, true)) if s == column => Some((column, false)),
                                    Some((s, false)) if s == column => None,
                                    _ => Some((column, true)),
                                };
                            }
                        });
                    }
                });
                let rows = match &self.table.result {
                    Some(Ok(t)) => &t.rows[..],
                    _ => &[],
                };
                let said = &self.said.1;
                let (picked, asks) = (&mut self.picked, &mut self.asks);
                table.rows(ui, shown.len(), None, |c, i| {
                    let (r, s) = (&rows[shown[i]], &said[shown[i]]);
                    let selected = matches!(selection,
                        crate::selection::Selection::Structure(id) if *id == r.structure);
                    if selected {
                        let rect = c.ui.max_rect();
                        let fill = c.ui.visuals().selection.bg_fill.gamma_multiply(0.4);
                        c.ui.painter().rect_filled(rect, 2.0, fill);
                    }
                    let mut text = |c: &mut ohl_ui::rows::Cells<'_>,
                                    text: egui::RichText,
                                    hover: String| {
                        let resp = c.cell(|ui| {
                            ui.add(egui::Label::new(text).sense(egui::Sense::click()))
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                        });
                        let resp = resp.on_hover_text(if hover.is_empty() {
                            CLICK.to_owned()
                        } else {
                            format!("{hover}\n\n{CLICK}")
                        });
                        if resp.double_clicked() {
                            if !r.structure_type.is_empty() {
                                asks.push(Ask::Edit(r.structure_type.clone(), r.structure.clone()));
                            }
                        } else if resp.clicked() {
                            asks.push(Ask::GoTo(r.structure.clone()));
                        }
                    };
                    let warn = c.ui.visuals().warn_fg_color;
                    let bad = c.ui.visuals().error_fg_color;
                    // (One height for all, whatever is in the cells.)
                    let height = c.ui.spacing().interact_size.y;
                    c.ui.set_min_height(height);
                    // Picked.
                    let mut on = picked.contains(&r.structure);
                    let tick = c.cell(|ui| {
                        ui.checkbox(&mut on, "")
                            .on_hover_text(format!("Pick {}", r.structure))
                    });
                    if tick.changed() {
                        if on {
                            picked.insert(r.structure.clone());
                        } else {
                            picked.remove(&r.structure);
                        }
                    }
                    text(c, r.structure.as_str().into(), String::new());
                    text(c, r.structure_type.as_str().into(), String::new());
                    // The kind.
                    let own = (r.proposal.as_ref())
                        .is_ok_and(|p| p.kind != r.entries.kind && !r.entries.kind.is_empty());
                    let name = kinds
                        .iter()
                        .find(|(id, _)| *id == r.entries.kind)
                        .map_or("\u{2013}", |(_, n)| n.as_str());
                    c.cell(|ui| {
                        ui.add_enabled_ui(free && r.can_choose(), |ui| {
                            egui::ComboBox::from_id_salt(("line-cases-kind", &r.structure))
                                .selected_text(if own {
                                    format!("{name} (yours)")
                                } else {
                                    name.to_owned()
                                })
                                .width(150.0)
                                .show_ui(ui, |ui| {
                                    for (id, n) in kinds {
                                        let is = *id == r.entries.kind;
                                        if ui.selectable_label(is, n).clicked() && !is {
                                            kind = Some((r.structure.clone(), id.clone()));
                                        }
                                    }
                                });
                        });
                    });
                    let why = r.why();
                    let short = clipped(&why, 40);
                    text(
                        c,
                        if r.lapsed.is_some() {
                            egui::RichText::new(short).color(warn)
                        } else {
                            short.into()
                        },
                        why,
                    );
                    // Confirmed.
                    let mut on = r.confirmed;
                    let tick = c.cell(|ui| {
                        ui.add_enabled(
                            free && r.made.is_ok(),
                            egui::Checkbox::new(&mut on, if r.confirmed { "" } else { "no" }),
                        )
                        .on_hover_text(format!("Confirms that {} is: {name}", r.structure))
                    });
                    if tick.changed() {
                        confirm = Some((r.structure.clone(), on));
                    }
                    // Its load cases.
                    let (cases, hover, mark) = cases_words(r, s);
                    text(
                        c,
                        if mark {
                            egui::RichText::new(cases).color(warn)
                        } else {
                            cases.into()
                        },
                        hover,
                    );
                    // The usage.
                    let (usage, colour, hover) = match &r.ran {
                        Ran::No => ("\u{2013}".to_owned(), None, String::new()),
                        Ran::Failed(e) => ("failed".to_owned(), Some(bad), e.clone()),
                        Ran::Done(x) => (
                            ohl_structure_link::percent(x.usage),
                            match x.standing {
                                Standing::Fails => Some(bad),
                                Standing::Passes if s.open.is_empty() && !outdated => None,
                                _ => Some(warn),
                            },
                            format!(
                                "{}{}",
                                if s.open.is_empty() && x.standing == Standing::Passes {
                                    "Passes"
                                } else {
                                    "Not a pass: see Not checked"
                                },
                                if outdated {
                                    ". Out of date: the line changed since"
                                } else {
                                    ""
                                }
                            ),
                        ),
                    };
                    let usage = if outdated && r.result().is_some() {
                        format!("{usage} (out of date)")
                    } else {
                        usage
                    };
                    let mut t = egui::RichText::new(usage);
                    if let Some(x) = colour {
                        t = t.color(x);
                    }
                    text(c, t, hover);
                    let open = match s.open.as_slice() {
                        [] => String::new(),
                        [one] => clipped(one, 52),
                        [first, rest @ ..] => {
                            format!("(1 of {}) {}", rest.len() + 1, clipped(first, 44))
                        }
                    };
                    let hover = (s.open.iter().take(6).map(String::as_str))
                        .collect::<Vec<_>>()
                        .join("\n\n");
                    // (Red where any of them says it, the clipped ones too.)
                    let open = egui::RichText::new(open);
                    let open = match s.open.iter().any(|o| ohl_document::is_warning(o)) {
                        true => open.color(bad),
                        false => open.color(warn),
                    };
                    text(c, open, hover);
                    let governing = governing_of(r);
                    text(c, clipped(&governing, 60).into(), governing);
                });
            });
        if let Some((id, k)) = kind {
            self.set_kind(&[id], &k, ui.ctx());
        }
        if let Some((id, on)) = confirm {
            self.confirm(&[id], on);
        }
    }

    /// The structure selected, in full.
    fn detail_ui(&self, ui: &mut egui::Ui, selection: &crate::selection::Selection) {
        ui.separator();
        let crate::selection::Selection::Structure(id) = selection else {
            ui.label(egui::RichText::new("Click a row for all that is said of it.").weak());
            return;
        };
        let (Some(k), Some(Ok(t))) = (
            self.rows().iter().position(|r| r.structure == *id),
            &self.table.result,
        ) else {
            ui.label(egui::RichText::new(format!("{id} is not in this table.")).weak());
            return;
        };
        let (r, s) = (&t.rows[k], &self.said.1[k]);
        egui::ScrollArea::vertical()
            .id_salt("line-cases-detail")
            .auto_shrink([false, false])
            .max_height(DETAIL_HEIGHT - 12.0)
            .show(ui, |ui| {
                let kind = kind_name(&t.offer.offered, &r.entries.kind);
                ui.strong(format!("{id}: {kind}"));
                ui.label(r.why());
                let e = &r.entries;
                let name = |list: &[ohl_plugins::structure_load_cases::Choice], id: &str| {
                    (list.iter().find(|c| c.id == id)).map_or(id.to_owned(), |c| c.name.clone())
                };
                let mut entered: Vec<String> = Vec::new();
                if !e.stages.is_empty() {
                    let names: Vec<String> = (e.stages.iter())
                        .map(|s| {
                            format!(
                                "{} (strings of the wires not strung yet {})",
                                s.name,
                                s.strings.words()
                            )
                        })
                        .collect();
                    entered.push(format!("building stages: {}", names.join(", ")));
                }
                for g in &e.groups_off {
                    entered.push(format!(
                        "switched off: {}",
                        name(&t.offer.offered.groups, g)
                    ));
                }
                for o in &e.options {
                    entered.push(format!("taken: {}", name(&t.offer.offered.options, o)));
                }
                if !entered.is_empty() {
                    ui.label(format!(
                        "Entered in OHL-Structure for it, kept: {}.",
                        entered.join("; ")
                    ));
                }
                if let Some(x) = r.result() {
                    ui.label(format!(
                        "Usage {}: {}",
                        ohl_structure_link::percent(x.usage),
                        governing_of(r)
                    ));
                }
                if let Some(why) = s.not_runnable {
                    ui.label(format!("Not run: {why}."));
                }
                for o in &s.open {
                    let colour = crate::check_help::note_colour(ui, o);
                    ui.colored_label(colour, format!("\u{2022} {o}"));
                }
                if s.open.is_empty() && r.result().is_some() {
                    ui.label("Everything of it is checked.");
                }
            });
    }

    /// Create, Run with its estimate, or Stop with how far it is.
    fn footer_ui(&mut self, ui: &mut egui::Ui, outdated: bool) {
        if let Some(run) = &self.running {
            let now = run.progress.now();
            ui.add(
                egui::ProgressBar::new(now.share as f32)
                    .desired_width(160.0)
                    .show_percentage(),
            );
            ui.label(format!(
                "{} of {} structures, {:.0} s{}",
                now.done,
                now.of,
                now.seconds,
                now.left.map_or(String::new(), |l| format!(
                    ", about {} left",
                    crate::check_ui::left_text(l)
                ))
            ));
            if help::stop_button(ui, "Stop: what is done stays, the others are not run") {
                run.progress.stop();
            }
            return;
        }
        self.said();
        let said = &self.said.1;
        let create = said.iter().filter(|s| s.to_create).count();
        let runs: Vec<usize> = (0..said.len())
            .filter(|&k| said[k].not_runnable.is_none())
            .collect();
        let why = if self.busy() {
            Some("Something is being worked out")
        } else if outdated {
            Some("The line changed: read the table again first")
        } else {
            None
        };
        if ui
            .add_enabled(
                create > 0 && why.is_none(),
                egui::Button::new(format!("Create ({create})")),
            )
            .on_hover_text(
                "Writes the load cases of every confirmed structure that does not have them yet, \
                 beside its structure file: OHL-Structure shows and runs the same ones. One Undo \
                 takes them all back in a project",
            )
            .on_disabled_hover_text(
                why.unwrap_or("No confirmed structure is without its load cases: confirm a kind"),
            )
            .clicked()
        {
            self.asks.push(Ask::Create);
        }
        let run = ui
            .add_enabled(
                !runs.is_empty() && why.is_none(),
                egui::Button::new(format!("Run ({})", runs.len())),
            )
            .on_hover_text(
                "Checks every confirmed structure that has its load cases and a body to check, as \
                 Results \u{203a} Run of OHL-Structure does",
            )
            .on_disabled_hover_text(
                why.unwrap_or("No confirmed structure has its load cases: press Create"),
            )
            .clicked();
        if let (Some(Ok(t)), false) = (&self.table.result, runs.is_empty()) {
            let rows = || runs.iter().map(|&k| &t.rows[k]);
            let cases: usize = rows()
                .map(|r| r.kept.as_ref().map_or(0, |m| m.cases.len()))
                .sum();
            let gb = Estimate::bytes(rows()) / 1e9;
            ui.label(
                egui::RichText::new(format!(
                    "{} structures, {cases} load cases: about {}{}{}",
                    runs.len(),
                    crate::check_ui::left_text(t.estimate.seconds(rows()).max(1.0)),
                    t.estimate.guess_words(rows()),
                    if gb > 0.0 {
                        format!(", {gb:.1} GB of memory")
                    } else {
                        String::new()
                    }
                ))
                .small()
                .weak(),
            )
            .on_hover_text(
                "From the first load cases of the structure with the most members of each kind \
                 of body, solved when the table was read",
            );
        }
        if ui
            .add_enabled(
                !said.is_empty() && !self.busy(),
                egui::Button::new("Report\u{2026}"),
            )
            .on_hover_text(
                "The table as a printable page or CSV (Plans & sheets \u{203a} Reports\u{2026})",
            )
            .clicked()
        {
            self.asks.push(Ask::Report);
        }
        if let Some((m, error)) = &self.status {
            if *error {
                error_label(ui, m.as_str());
            } else {
                ui.label(m);
            }
        }
        if run {
            self.run(ui.ctx());
        }
    }
}

/// What a click on a row does.
const CLICK: &str = "Click: selects the structure in every view. Double-click: opens it in \
     OHL-Structure";

/// Where a row's largest usage is: the load case, its clause, what governs
/// (empty: not run).
fn governing_of(r: &LineRow) -> String {
    r.result().map_or_else(String::new, |x| {
        let clause = if x.clause.is_empty() {
            String::new()
        } else {
            format!(" [{}]", x.clause)
        };
        format!("{}{clause}: {}", x.case, x.governs)
    })
}

/// The cell of a row's load cases: its words, those on hover, whether it is
/// marked.
fn cases_words(r: &LineRow, s: &Said) -> (String, String, bool) {
    let Ok(made) = &r.made else {
        return ("none".into(), String::new(), true);
    };
    let n = made.cases.len();
    match (&r.kept, &s.older) {
        (None, _) => (
            format!("{n}, not created"),
            "The design code asks for these; Create writes them".into(),
            true,
        ),
        (Some(k), Some(why)) => (
            format!("{} ➡ {n}, {}", k.cases.len(), clipped(why, 40)),
            format!(
                "{} are kept: {why}. The design code asks for {n} now; Create replaces them",
                k.cases.len()
            ),
            true,
        ),
        (Some(_), None) => (
            n.to_string(),
            "Created, as the design code makes them now".into(),
            false,
        ),
    }
}

/// `text` in one line of at most `n` characters.
fn clipped(text: &str, n: usize) -> String {
    let one: String = text.lines().next().unwrap_or_default().to_owned();
    if one.chars().count() <= n {
        one
    } else {
        one.chars().take(n - 1).collect::<String>() + "\u{2026}"
    }
}

/// The banner of a table that is not of the line as it is; true: read again.
fn again_banner(ui: &mut egui::Ui, what: &str, can: bool) -> bool {
    let warn = ui.visuals().warn_fg_color;
    let mut again = false;
    egui::Frame::new()
        .fill(warn.gamma_multiply(0.12))
        .stroke(egui::Stroke::new(1.0, warn.gamma_multiply(0.6)))
        .inner_margin(egui::Margin::symmetric(6, 4))
        .corner_radius(3.0)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    warn,
                    egui::RichText::new(format!(
                        "Out of date: {what} changed since the table was read. No usage in it \
                         counts."
                    ))
                    .strong(),
                );
                again = ui
                    .add_enabled(can, egui::Button::new("Read again"))
                    .on_hover_text(
                        "Solves the line and asks the design code again; what you confirmed \
                         stays where it still holds",
                    )
                    .clicked();
            });
        });
    again
}

#[cfg(test)]
#[path = "tests/line_cases_window.rs"]
mod window_tests;
