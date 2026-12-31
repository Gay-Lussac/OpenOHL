// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Project › Structures › **Foundations of every structure…** (2026-12-24;
//! built, in active development, not approved yet): the structures worked on,
//! or all of the line, handed to OHL-Foundations in one file
//! ([`ohl_structure_link::line_file`]) that shows them in one table.
//!
//! - The line, with routes worked on what their structures' loads need of it,
//!   is solved once in its load cases, as **Load cases of every
//!   structure by a design code…** does, on a thread, with its time said
//!   before; the file is then written and OHL-Foundations opened on it.
//! - **While both are open the file is watched**: with the line another one it
//!   says so ([`older_path`]) and no result of the table counts. Back to the
//!   line it was written from (an undo), and they count again. As long as the
//!   line is the same the file is kept newer than the project's: a project
//!   written with nobody watching makes the table out of date.
//! - **Where only what the structures stand on is another one**, their loads
//!   are the same: it is written beside the file ([`StandOn`]) and the table
//!   goes on. What was chosen there for the ticked structures is taken as one
//!   edit ([`Ready::take_choices`]).
//! - Foundations and grounds saved in OHL-Foundations are kept in the project,
//!   as those of one structure opened there are.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Instant, SystemTime};

use eframe::egui;
use ohl_foundation_model::choice::Choices;
use ohl_line::solve::flexible::CalculationLevel;
use ohl_structure_link::line_file::{
    Answer, LINE_FILE_SUFFIX, LineHead, StandOn, Wanted, choices_path, older_path, write,
    written_since,
};
use ohl_structure_link::line_inputs::{LineInputs, solved_words, structure_file};
use ohl_ui::programs::{FOUNDATIONS, Handed, Started};

use crate::app::Ready;
use crate::check_help as help;
use crate::dockable::Panel;
use crate::job::Job;
use crate::menu::error_label;
use crate::model::Model;
use crate::revision::{Revision, Uses};
use crate::structure_app::{POLL, foundation_folders, foundations_signature, inputs_of, line_name};

/// Its page of the user guide.
pub const GUIDE: (&str, &str) = (
    "user-guide/foundations-of-a-line",
    "open-the-table-from-ohl-design",
);

/// The window's title.
pub const TITLE: &str = "Foundations of every structure";

const INTRO: &str = "Opens OHL-Foundations on a table of the line's structures: what each stands \
     on, how its foundation came out last, and whether that still counts.";

const MORE: &str = "The line is solved once in its load cases, then each structure's loads, its \
     foundation, its ground and the terrain there are written to one file for OHL-Foundations. The \
     line itself is not changed by that. Which foundation and which ground a structure has is chosen \
     here, in its window (Foundation), or in the table for the ticked structures: then it is one edit \
     here, to be undone here. While both programs are open the table follows that. Another change of \
     the line is said in the table and its results count no more, until it is opened again from here.";

/// What the line's file says, as far as it is asked here: another one, and
/// the table is of an older line.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Of {
    line: Revision,
    /// What the structures stand on.
    foundations: u64,
    local: bool,
    level: CalculationLevel,
}

impl Of {
    /// What is another one in `now`, in words, but for what the structures
    /// stand on (none: nothing).
    fn changed(&self, now: &Of) -> Option<String> {
        self.line.changed(&now.line, Uses::LINE_GROUND).or_else(|| {
            if (self.local, self.level) != (now.local, now.level) {
                Some("Checks \u{203a} Structure loads: the local conditions or the level".into())
            } else {
                None
            }
        })
    }
}

/// How far a run is.
#[derive(Default)]
struct Progress {
    /// Structures whose terrain is looked at.
    terrain: AtomicUsize,
    /// Structures written (0: the line is being solved).
    written: AtomicUsize,
}

/// A file written.
pub struct Made {
    pub file: PathBuf,
    pub structures: usize,
    of: Of,
    line: String,
}

/// The file OHL-Foundations has open.
struct Watched {
    file: PathBuf,
    of: Of,
    line: String,
    /// The line's own file or project.
    source: PathBuf,
    /// The folders of the foundations and grounds, and what was in them.
    folders: ([PathBuf; 3], u64),
    /// Whether the line is the one it was written from.
    same: bool,
    /// What came of the last choices of the table, and whether that is not
    /// said there yet.
    answer: (Option<Answer>, bool),
    looked: Instant,
}

/// The window.
#[derive(Default)]
pub struct LineFoundations {
    pub open: bool,
    /// The whole line, though some routes only are worked on.
    whole: bool,
    /// The time of one load case, measured, s.
    one_case: Job<f64>,
    /// The line it was measured on, and the structures of the routes worked
    /// on (none: all).
    measured: Option<(Revision, Option<BTreeSet<String>>)>,
    pub making: Job<Made>,
    /// The answers of `making` taken.
    taken: u64,
    progress: Arc<Progress>,
    /// How many structures it writes.
    writes: usize,
    watched: Option<Watched>,
    /// The library's folders OHL-Foundations was opened on, what was in them
    /// and when they were looked at.
    parts: Option<([PathBuf; 3], u64, Instant)>,
    pub started: Started,
    /// How many load cases the line has, by its state.
    cases: Option<(Revision, usize)>,
    /// What the structures stand on as a number, by the line's version.
    stands: std::cell::Cell<Option<(u64, u64)>>,
    status: Option<(String, bool)>,
}

/// The structures handed over, counted.
struct Counts {
    ids: Vec<String>,
    /// With a foundation and a ground both named.
    named: usize,
    /// Of these with the ground confirmed where they stand.
    confirmed: usize,
    no_file: usize,
}

impl LineFoundations {
    fn state(&self, model: &Model, local: bool, level: CalculationLevel) -> Of {
        let version = model.line_version;
        let foundations = match self.stands.get() {
            Some((v, h)) if v == version => h,
            _ => {
                let text: String = (model.line.structures.iter())
                    .map(|s| format!("{} {:?}\n", s.id, s.foundation))
                    .collect();
                let h = ohl_core::text::fnv1a(text.as_bytes());
                self.stands.set(Some((version, h)));
                h
            }
        };
        Of {
            line: model.revision(),
            foundations,
            local,
            level,
        }
    }

    fn counts(&self, model: &Model) -> Counts {
        let on = model.scope().filter(|_| !self.whole);
        let mut c = Counts {
            ids: Vec::new(),
            named: 0,
            confirmed: 0,
            no_file: 0,
        };
        for s in &model.line.structures {
            if on.as_ref().is_some_and(|o| !o.structures.contains(&s.id)) {
                continue;
            }
            c.ids.push(s.id.clone());
            c.no_file += usize::from(s.structure_type.is_none());
            if let Some(f) = s.foundation.as_deref()
                && f.foundation_type.is_some()
                && f.ground.is_some()
            {
                c.named += 1;
                let here = crate::stands_on::confirmed(f, s.position);
                c.confirmed += usize::from(here == crate::stands_on::Confirmed::Here);
            }
        }
        c
    }

    /// The structures of the routes worked on, where only those are asked.
    fn worked_on(&self, model: &Model) -> Option<BTreeSet<String>> {
        let on = model.scope().filter(|_| !self.whole)?;
        Some(on.structures.iter().cloned().collect())
    }

    /// Solves the first of the load cases, for the time of all.
    fn measure(
        &mut self,
        model: &Model,
        of: Of,
        on: Option<BTreeSet<String>>,
        ctx: &egui::Context,
    ) {
        self.measured = Some((of.line, on.clone()));
        let mut inputs = inputs_of(model, of.local, of.level);
        inputs.load_cases.truncate(1);
        let budget = ohl_loads::default_budget().cancel_token(self.one_case.cancel_token());
        // (Compared by its own record: [`Self::measured`].)
        let asked = crate::revision::Asked::nothing();
        self.one_case.start_at(ctx, of.line, asked, move || {
            let from = Instant::now();
            only_worked_on(&mut inputs, on.as_ref(), of.level);
            inputs.compute_within(&budget)?;
            Ok(from.elapsed().as_secs_f64())
        });
    }

    /// Solves the line and writes the file of the structures `ids`.
    fn make(&mut self, model: &Model, of: Of, ids: Vec<String>, ctx: &egui::Context) {
        if self.making.must_wait(model) {
            return;
        }
        self.one_case.stop();
        let types = model.types.as_ref().map(|(t, _)| t);
        let wanted: Vec<Wanted> = (ids.into_iter())
            .map(|id| {
                let (t, file) = structure_file(&model.line, types, &id);
                (id, t, file)
            })
            .collect();
        let line = line_name(model);
        let which = match model.work_routes_words().filter(|_| !self.whole) {
            Some(r) => format!("{} structures, {r}", wanted.len()),
            None => format!("{} structures, the whole line", wanted.len()),
        };
        let head = LineHead {
            line: line.clone(),
            of: which,
            written: ohl_drawing::today(),
            by: format!("OHL-Design {}", crate::structure_app::VERSION),
            source: model.sources.file.clone(),
            results: results_path(model, &line),
            insulators: Some(crate::model::insulators_dir(&model.sources)),
            sections: Some(model.sections_folder()),
            ahead_deg: model.line.display.ahead_deg,
            notes: (model.line.reference_note().into_iter())
                .chain(crate::structure_app::models_file_note(model))
                .chain(crate::check_ground::not_chosen(model))
                .chain([solved_words(of.level, of.local)])
                .collect(),
            ..LineHead::default()
        };
        let folder = crate::model::structures_dir(&model.sources);
        let file = folder.join(format!("{}{LINE_FILE_SUFFIX}", plain(&line)));
        let mut inputs = inputs_of(model, of.local, of.level);
        let terrain = model.ground.clone();
        let token = self.making.cancel_token();
        let progress = Arc::new(Progress::default());
        self.progress = progress.clone();
        self.writes = wanted.len();
        self.status = None;
        let on = self.worked_on(model);
        // (It writes a file, and shows nothing that could get out of date.)
        let asked = crate::revision::Asked::nothing();
        self.making.start_at(ctx, of.line, asked, move || {
            for (id, ..) in wanted.iter().filter(|_| terrain.is_some()) {
                if token.is_cancelled() {
                    return Err("stopped".into());
                }
                let of = (inputs.line.structure(id)).zip(terrain.as_deref());
                if let (Some(f), Some((s, t))) = (inputs.foundations.get_mut(id), of) {
                    crate::stands_on::see_terrain(f, t, s);
                }
                progress.terrain.fetch_add(1, Ordering::Relaxed);
            }
            only_worked_on(&mut inputs, on.as_ref(), of.level);
            let budget = ohl_loads::default_budget().cancel_token(token.clone());
            let loads = inputs.compute_within(&budget)?;
            // (Stopped: some of it is not solved.)
            if token.is_cancelled() {
                return Err("stopped".into());
            }
            std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
            let at = |n: usize| progress.written.store(n, Ordering::Relaxed);
            write(&file, head, &inputs, &loads, &wanted, &token, &at)?
                .ok_or_else(|| "stopped".to_owned())?;
            Ok(Made {
                file,
                structures: wanted.len(),
                of,
                line,
            })
        });
    }

    /// Whether the library opened from the menu was saved since the last look.
    fn parts_saved(&mut self) -> bool {
        let Some((folders, was, looked)) = &mut self.parts else {
            return false;
        };
        if looked.elapsed() < POLL {
            return false;
        }
        *looked = Instant::now();
        let now = foundations_signature(&*folders);
        std::mem::replace(was, now) != now
    }

    /// The file is of the line as it is (`now`), or of an older one: said
    /// beside it, for the table, as is what the structures stand on by now.
    fn look(&mut self, now: Of, line: &str, model: &Model) -> Seen {
        let Some(w) = &mut self.watched else {
            return Seen::default();
        };
        let changed = if w.line == line {
            w.of.changed(&now)
        } else {
            Some(format!("OHL-Design has another line open: {line}"))
        };
        let before = std::mem::replace(&mut w.same, changed.is_none());
        let stand = w.same && (w.of.foundations != now.foundations || w.answer.1);
        let due = w.looked.elapsed() >= POLL;
        if !due && before == w.same && !stand {
            return Seen::default();
        }
        w.looked = Instant::now();
        let older = older_path(&w.file);
        match changed {
            Some(what) => {
                let said = std::fs::read_to_string(&older).ok();
                if said.as_deref() != Some(what.as_str())
                    && let Err(e) = std::fs::write(&older, &what)
                {
                    log::error!("{}: {e}", older.display());
                }
            }
            None => {
                let said = if stand {
                    let all = crate::stands_on::placed(model).into_iter().collect();
                    StandOn::new(all, w.answer.0.clone()).write(&w.file)
                } else {
                    Ok(())
                };
                match said {
                    Ok(()) => {
                        w.of.foundations = now.foundations;
                        w.answer.1 = false;
                        let _ = std::fs::remove_file(&older);
                        touch(&w.file, &w.source);
                    }
                    // (Then its table is of an older line.)
                    Err(e) => {
                        log::error!("{e}");
                        let _ = std::fs::write(&older, "what the structures stand on");
                    }
                }
            }
        }
        // (Made for the line as the table has it: for another one they are
        // left, and the table takes them back.)
        let choices = (w.same).then(|| Choices::load(&choices_path(&w.file)));
        let choices = choices.unwrap_or(Ok(None)).unwrap_or_else(|e| {
            log::error!("{e}");
            None
        });
        if choices.is_some() {
            let _ = std::fs::remove_file(choices_path(&w.file));
        }
        let folders = foundations_signature(&w.folders.0);
        Seen {
            saved: std::mem::replace(&mut w.folders.1, folders) != folders,
            choices,
        }
    }
}

/// What a look beside the file found.
#[derive(Default)]
struct Seen {
    /// Foundations or grounds saved beside the structures since.
    saved: bool,
    /// What was chosen in the table for structures to stand on.
    choices: Option<Choices>,
}

/// `inputs` cut down to the part of the line that the loads of the structures
/// `on` are solved on, as those of Checks › Structure loads: every wire on
/// them, whatever its route, so their loads are the whole line's. (At
/// calculation level 3 or 4 that is the whole line.)
fn only_worked_on(inputs: &mut LineInputs, on: Option<&BTreeSet<String>>, level: CalculationLevel) {
    let part = on.and_then(|on| crate::loads_plan::worked_part(&inputs.line, on, level, "").0);
    if let Some(part) = part {
        inputs.line = part;
    }
}

/// Makes `file` newer than `source`, both of the same line.
fn touch(file: &Path, source: &Path) {
    if written_since(file, source).is_some() {
        let f = std::fs::File::options().append(true).open(file);
        if let Err(e) = f.and_then(|f| f.set_modified(SystemTime::now())) {
            log::warn!("{}: {e}", file.display());
        }
    }
}

impl Drop for LineFoundations {
    /// The project is closed with the line as the table has it: its last
    /// writing changed nothing.
    fn drop(&mut self) {
        if let Some(w) = self.watched.as_ref().filter(|w| w.same) {
            touch(&w.file, &w.source);
        }
    }
}

/// `name` as part of a file name.
fn plain(name: &str) -> String {
    let ok = |c: char| c.is_alphanumeric() || " -_.".contains(c);
    let out: String = (name.chars())
        .map(|c| if ok(c) { c } else { '_' })
        .collect();
    let out = out.trim_matches(['.', ' ']);
    if out.is_empty() { "line" } else { out }.to_owned()
}

/// Where the results of the table are kept: beside the line's file or the
/// project, a file per line.
fn results_path(model: &Model, line: &str) -> PathBuf {
    let file = &model.sources.file;
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let stem = ohl_core::files::line_file_stem(&name)
        .map(str::to_owned)
        .or_else(|| Some(file.file_stem()?.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let stem = match stem == line {
        true => stem,
        false => format!("{stem}.{}", plain(line)),
    };
    ohl_core::files::dir_of(file).join(format!("{stem}.foundation-results.json"))
}

/// What the window asks for.
enum Ask {
    Make(Vec<String>),
    Again,
}

/// The window, and the file watched, open or not.
pub fn window(ctx: &egui::Context, r: &mut Ready) {
    let (local, level) = (r.loads.local, r.loads.level_for(&r.model.line));
    if r.line_foundations.parts.is_some() {
        ctx.request_repaint_after(POLL);
        if r.line_foundations.parts_saved() {
            r.foundations_saved("the library of foundation parts");
        }
    }
    let w = &mut r.line_foundations;
    if !w.open && !w.making.running() && w.watched.is_none() {
        return;
    }
    let now = w.state(&r.model, local, level);
    w.one_case.poll();
    w.making.poll();
    if w.taken != w.making.generation {
        w.taken = w.making.generation;
        opened(r);
    }
    let w = &mut r.line_foundations;
    if w.watched.is_some() {
        ctx.request_repaint_after(POLL);
        let seen = w.look(now, &line_name(&r.model), &r.model);
        if seen.saved {
            r.foundations_saved("the structures");
        }
        if let Some(c) = seen.choices {
            let answer = r.take_choices(&c);
            if let Some(w) = &mut r.line_foundations.watched {
                w.answer = (Some(answer), true);
            }
            ctx.request_repaint();
        }
    }
    let w = &mut r.line_foundations;
    if !w.open {
        return;
    }
    if !w.one_case.running() && !w.making.running() {
        let on = w.worked_on(&r.model);
        if (w.measured.as_ref()).is_none_or(|(line, was)| *line != now.line || *was != on) {
            w.measure(&r.model, now, on, ctx);
        }
    }
    let mut open = true;
    let mut ask = None;
    help::window(
        ctx,
        Panel::LineFoundations,
        TITLE,
        [560.0, 420.0],
        &mut open,
        |ui| ask = w.ui(ui, &r.model, &now),
    );
    w.open = open;
    if w.making.running() || w.one_case.running() {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    match ask {
        Some(Ask::Make(ids)) => w.make(&r.model, now, ids, ctx),
        Some(Ask::Again) => start(r),
        None => {}
    }
}

/// A file written: watched, and opened in OHL-Foundations.
fn opened(r: &mut Ready) {
    let w = &mut r.line_foundations;
    let Some(Ok(m)) = &w.making.result else {
        return;
    };
    // (One of another day is nobody's word on the line as it is.)
    let _ = std::fs::remove_file(choices_path(&m.file));
    let folder = ohl_core::files::dir_of(&m.file);
    let folders = foundation_folders(&folder);
    w.watched = Some(Watched {
        file: m.file.clone(),
        of: m.of,
        line: m.line.clone(),
        source: r.model.sources.file.clone(),
        folders: (folders.clone(), foundations_signature(&folders)),
        same: true,
        answer: (None, false),
        looked: Instant::now(),
    });
    start(r);
}

/// OHL-Foundations on the project's library of foundation parts: what was
/// done, or why not. What it saves is kept in the project.
pub fn open_parts(r: &mut Ready) -> Result<String, String> {
    let dir = crate::model::structures_dir(&r.model.sources);
    let w = &mut r.line_foundations;
    if w.started.dry_run.is_none()
        && let Ok(program) = FOUNDATIONS.find()
    {
        r.structure_apps.check_version(&FOUNDATIONS, &program);
    }
    let folders = foundation_folders(&dir);
    let args = vec!["--parts".into(), dir.into_os_string()];
    let said = w.started.open_with(&FOUNDATIONS, args)?;
    crate::library_copies::edited_outside();
    let was = foundations_signature(&folders);
    w.parts = Some((folders, was, Instant::now()));
    Ok(said)
}

/// OHL-Foundations on the file written last.
fn start(r: &mut Ready) {
    let w = &mut r.line_foundations;
    let Some(file) = w.watched.as_ref().map(|w| w.file.clone()) else {
        return;
    };
    if w.started.dry_run.is_none()
        && let Ok(program) = FOUNDATIONS.find()
    {
        r.structure_apps.check_version(&FOUNDATIONS, &program);
    }
    // (All it needs is in the file.)
    let handed = Handed {
        file: &file,
        insulators: None,
        ahead: r.model.line.display.ahead_deg,
        sections: None,
        placed: None,
    };
    w.status = Some(match w.started.open(&FOUNDATIONS, &handed) {
        Ok(said) => {
            crate::library_copies::edited_outside();
            (said, false)
        }
        Err(e) => (e, true),
    });
}

impl LineFoundations {
    fn ui(&mut self, ui: &mut egui::Ui, model: &Model, now: &Of) -> Option<Ask> {
        let counts = self.counts(model);
        let cases = match self.cases {
            Some((of, n)) if of == now.line => n,
            _ => {
                let cases = crate::structure_app::line_load_cases(model);
                let n = ohl_loads::expand_cases(&cases, &model.line).len();
                self.cases = Some((now.line, n));
                n
            }
        };
        help::body(ui, "line-foundations", |ui| {
            crate::tool_ui::intro(ui, INTRO, MORE, GUIDE);
            self.scope_ui(ui, model, &counts);
            self.loads_ui(ui, model, now.level, cases);
            self.said_ui(ui);
        });
        help::footer(ui, "line-foundations", |ui| {
            self.footer_ui(ui, counts, cases)
        })
    }

    /// 1: which structures.
    fn scope_ui(&mut self, ui: &mut egui::Ui, model: &Model, c: &Counts) {
        ui.strong("1 Structures");
        match model.work_routes_words() {
            Some(words) => {
                ui.add_enabled_ui(!self.making.running(), |ui| {
                    ui.radio_value(&mut self.whole, false, format!("Those worked on: {words}"))
                        .on_hover_text("The routes ticked in Versions \u{203a} Working on\u{2026}");
                    ui.radio_value(&mut self.whole, true, "Every structure of the line");
                });
            }
            None => {
                ui.label("Every structure of the line");
            }
        }
        let warn = ui.visuals().warn_fg_color;
        let n = c.ids.len();
        ui.label(format!(
            "{n} structures, {} of them with a foundation and a ground",
            c.named
        ));
        if c.named < n {
            ui.colored_label(
                warn,
                format!(
                    "{} without one of the two: they are in the table but cannot be run. Choose \
                     them in the table, or in the structure's window (Foundation)",
                    n - c.named
                ),
            );
        }
        if c.confirmed < c.named {
            ui.colored_label(
                warn,
                format!(
                    "{} with a ground that is not confirmed where they stand",
                    c.named - c.confirmed
                ),
            );
        }
        if c.no_file > 0 {
            ui.colored_label(
                warn,
                format!("{} without a structure type: they cannot be run", c.no_file),
            );
        }
        ui.add_space(6.0);
    }

    /// 2: the load cases.
    fn loads_ui(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        level: CalculationLevel,
        cases: usize,
    ) {
        ui.horizontal(|ui| {
            crate::tool_ui::label(
                ui,
                "2 Load cases",
                "Those of the line's library, each structure those of its groups, as one structure \
                 opened in OHL-Foundations gets them; with the local conditions and the \
                 calculation level of Checks \u{203a} Structure loads. A structure with load cases \
                 made by a design code (Load cases of every structure by a design code\u{2026}) is \
                 calculated under those",
            );
            if cases == 0 {
                error_label(
                    ui,
                    "The line has none: Project \u{203a} Structures \u{203a} Load cases\u{2026}",
                );
            } else {
                let on = if self.whole || model.work_routes_words().is_none() {
                    "for the whole line"
                } else if level.flexible() {
                    "for the whole line: at calculation level 3 or 4 its structures give, and \
                     every wire has a part in the loads of the others"
                } else {
                    "for the wires of the routes worked on, and every other on their structures"
                };
                ui.label(format!("{cases} to be solved {on}"));
            }
        });
        ui.add_space(6.0);
    }

    /// What came of the last file, and whether it still holds.
    fn said_ui(&self, ui: &mut egui::Ui) {
        if let Some(Err(e)) = &self.making.result
            && !self.making.running()
        {
            error_label(ui, e.as_str());
        }
        if let Some(w) = &self.watched {
            let words = match (w.same, &self.making.result) {
                (false, _) => (
                    "The line changed since the table was opened: its results count no more. Open \
                     it again"
                        .to_owned(),
                    ui.visuals().warn_fg_color,
                ),
                (true, Some(Ok(m))) => (
                    format!(
                        "The table of {} structures is of the line as it is",
                        m.structures
                    ),
                    ui.visuals().weak_text_color(),
                ),
                (true, _) => return,
            };
            ui.colored_label(words.1, words.0)
                .on_hover_text(w.file.display().to_string());
        }
        if let Some((text, error)) = &self.status {
            if *error {
                error_label(ui, text.as_str());
            } else {
                ui.weak(text);
            }
        }
    }

    fn footer_ui(&mut self, ui: &mut egui::Ui, c: Counts, cases: usize) -> Option<Ask> {
        let all = (self.one_case.result.as_ref())
            .and_then(|r| r.as_ref().ok())
            .map(|one| one * cases as f64)
            .or(self.making.took.map(|t| t.as_secs_f64()));
        if let Some(t) = self.making.elapsed() {
            let t = t.as_secs_f64();
            let written = self.progress.written.load(Ordering::Relaxed);
            let terrain = self.progress.terrain.load(Ordering::Relaxed);
            let (share, words) = if written > 0 {
                let share = 0.9 + 0.1 * written as f64 / self.writes.max(1) as f64;
                (share, format!("Writing: {written} of {}", self.writes))
            } else if terrain > 0 && terrain < self.writes {
                (0.0, format!("The terrain: {terrain} of {}", self.writes))
            } else {
                let of = all.map_or(String::new(), |a| {
                    format!(" of about {}", crate::check_ui::left_text(a.max(1.0)))
                });
                let share = all.map_or(0.0, |a| 0.9 * (t / a.max(0.1)).min(1.0));
                (share, format!("Solving the load cases: {t:.0} s{of}"))
            };
            ui.add(
                egui::ProgressBar::new(share as f32)
                    .desired_width(140.0)
                    .show_percentage(),
            );
            ui.label(words);
            if help::stop_button(ui, "Stop: no file is written, the last one stays as it is") {
                self.making.stop();
                self.status = Some(("Stopped: nothing written".into(), false));
            }
            return None;
        }
        let why = if c.ids.is_empty() {
            Some("The line has no structure")
        } else if cases == 0 {
            Some("The line has no load case")
        } else {
            None
        };
        let ground = crate::check_ui::ground_waits(ui.ctx());
        let why = why.or(ground.as_deref());
        let mut ask = None;
        if ui
            .add_enabled(why.is_none(), egui::Button::new("3 Open the table"))
            .on_hover_text(
                "Solves the line in its load cases, writes the file of these structures and opens \
                 OHL-Foundations on it; one open already reads it again",
            )
            .on_disabled_hover_text(why.unwrap_or_default())
            .clicked()
        {
            ask = Some(Ask::Make(c.ids));
        }
        if self.watched.as_ref().is_some_and(|w| w.same)
            && ui
                .button("Show it again")
                .on_hover_text("OHL-Foundations on the table written last, nothing solved")
                .clicked()
        {
            ask = Some(Ask::Again);
        }
        let words = match (&self.one_case.result, all) {
            _ if self.one_case.running() => {
                ui.spinner();
                "one load case is solved for the time of all".to_owned()
            }
            (Some(Err(_)), _) => "the time is not known".to_owned(),
            (_, Some(a)) => format!("about {}", crate::check_ui::left_text(a.max(1.0))),
            _ => String::new(),
        };
        ui.weak(words).on_hover_text(
            "From the time of the first load case times their number; cases with a wire broken in \
             each span in turn take longer",
        );
        ask
    }
}

#[cfg(test)]
#[path = "tests/line_foundations.rs"]
mod tests;
