// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The report of the table of a line, one page to print (`ohl-document`): what
//! it is of, a row per structure, what is open, each different thing once with
//! its structures. Behind it, where asked, the full report of each ticked
//! structure, the one the Foundation panel saves.
//!
//! - **No result out of date is shown as one**: the files are looked at again
//!   before it is written, and its row says that it counts no more.
//! - **The full results are not kept**, so the structures whose full report is
//!   asked are run again for it; their rows take that result.

use std::collections::{BTreeMap, BTreeSet};
use std::io::BufRead as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

use eframe::egui;
use ohl_core::budget::CancelToken;
use ohl_document::notes::{About, Category};
use ohl_document::{Column, Document, Flag, Table, Typed};
use ohl_foundation_link::check::parameters_file;
use ohl_foundation_link::check_report::{today, without_home};
use ohl_foundation_link::library;
use ohl_foundation_ui::open::{Open, Point, across};
use ohl_foundation_ui::{LoadCases, Size, Times, about_words};
use ohl_structure_link::line_file::LineFile;
use ohl_ui::tool_window;

use super::kept::{CameTo, Kept};
use super::look::{Now, place_of, plugin_folders};
use super::table::used;
use super::{LineTable, State};

/// What is asked of the report, and how far it is.
#[derive(Default)]
pub struct Report {
    /// The full report of each ticked structure too.
    pub full: bool,
    /// Its load cases.
    pub cases: LoadCases,
    step: Step,
}

#[derive(Default)]
enum Step {
    #[default]
    None,
    /// The structures of the full reports are run.
    Runs(Asked),
    /// The files are looked at once more; `begun`: the look has begun since.
    Looks { asked: Asked, begun: bool },
    /// It is written.
    Writes {
        to: PathBuf,
        rx: Receiver<Result<(), String>>,
        cancel: CancelToken,
        since: Instant,
    },
}

struct Asked {
    to: PathBuf,
    /// The structures whose full reports are asked, and those made.
    of: Vec<String>,
    full: BTreeMap<String, Document>,
}

impl Report {
    /// The full report of `id`, made by the run.
    pub(super) fn take(&mut self, id: &str, d: Document) {
        if let Step::Runs(a) = &mut self.step {
            a.full.insert(id.to_owned(), d);
        }
    }

    /// The run ended: whether a report was asked that is not written now.
    pub(super) fn ran(&mut self, stopped: bool) -> bool {
        match std::mem::take(&mut self.step) {
            Step::Runs(_) if stopped => true,
            Step::Runs(asked) => {
                self.step = Step::Looks {
                    asked,
                    begun: false,
                };
                false
            }
            other => {
                self.step = other;
                false
            }
        }
    }

    pub(super) fn waits_for_a_look(&self) -> bool {
        matches!(self.step, Step::Looks { begun: false, .. })
    }

    pub(super) fn look_begins(&mut self) {
        if let Step::Looks { begun, .. } = &mut self.step {
            *begun = true;
        }
    }

    /// What it waited for does not come.
    pub(super) fn give_up(&mut self) {
        if !matches!(self.step, Step::Writes { .. }) {
            self.step = Step::None;
        }
    }

    pub(super) fn stop(&self) {
        if let Step::Writes { cancel, .. } = &self.step {
            cancel.cancel();
        }
    }

    /// Whether one is being made.
    pub fn is_going_on(&self) -> bool {
        !matches!(self.step, Step::None)
    }
}

/// Rows of the table on a printed page, and different things that are open
/// (measured, 2026-12-24, A4: about 11 and 10).
const ROWS_A_PAGE: f64 = 10.5;
const POINTS_A_PAGE: f64 = 9.0;

/// How many load cases a report of the governing ones has, about, where the
/// ground holds.
const GOVERNING: usize = 4;

/// Pages of the full report of a structure of `size`, about; `frame`: its
/// feet tied.
///
/// Measured, 2026-12-24: 27, 68 and 272 pages of separate pads under 4, 20
/// and 100 load cases (28, 70 and 278 here), 61, 150 and 597 tied (56, 139
/// and 555), 8, 16 and 58 of a pole with 3, 15 and 75 (11, 18 and 57).
fn full_pages(size: Size, frame: bool, cases: LoadCases) -> f64 {
    let feet = if size.members == 0 { 1.0 } else { 4.0 };
    let shown = match cases {
        LoadCases::All => size.cases,
        LoadCases::Governing => size.cases.min(GOVERNING),
    };
    let each = 5.5 + feet * (3.0 + 0.65 * shown as f64);
    if frame { 2.0 * each } else { each }
}

/// A structure as the report has it.
struct Row {
    id: String,
    structure_type: String,
    /// The foundation and the ground the line names.
    stands: [Option<String>; 2],
    /// That one has no file, or two.
    no_file: [bool; 2],
    away: String,
    confirmed: bool,
    state: State,
    not_ready: Option<String>,
    /// The result, where it counts.
    current: Option<Kept>,
    /// The day of the last one, counting or not.
    date: String,
}

/// All that the report is made from.
pub(super) struct Made {
    file: Arc<LineFile>,
    now: Vec<Now>,
    rows: Vec<Row>,
    /// The design code asked: as asked, its title.
    norm: Option<(String, String)>,
    feet_give: bool,
    with_slope: bool,
    /// The outcomes counted, as over the table.
    counts: String,
    /// What was wrong with the line, the results or the plugins.
    warnings: Vec<String>,
    /// The full reports asked, and those made.
    of: Vec<String>,
    full: BTreeMap<String, Document>,
}

impl LineTable {
    /// All that a report of the table as it is now is made from.
    fn made(&self, of: Vec<String>, full: BTreeMap<String, Document>) -> Option<Made> {
        let file = self.line()?.clone();
        let rows = (file.places.iter().enumerate())
            .map(|(k, p)| {
                let stands = p.foundation.clone().unwrap_or_default();
                Row {
                    id: p.structure.clone(),
                    structure_type: p.structure_type.clone(),
                    stands: [stands.foundation_type, stands.ground],
                    no_file: self.now.get(k).map_or([false; 2], |n| {
                        [&n.foundation, &n.ground].map(|f| matches!(f, Some(Err(_))))
                    }),
                    away: self.now.get(k).map_or(String::new(), |n| n.away.clone()),
                    confirmed: self.confirmed(k),
                    state: self.state(k),
                    not_ready: self.not_ready(k).map(str::to_owned),
                    current: self.current(k).cloned(),
                    date: (self.kept.get(&p.structure)).map_or(String::new(), |k| k.date.clone()),
                }
            })
            .collect();
        let mut warnings: Vec<String> = Vec::new();
        if let Some(why) = &self.older {
            warnings.push(format!(
                "The line changed since its file was written ({why}): no result counts."
            ));
        }
        if let Some(why) = &self.kept_problem {
            warnings.push(format!("The results kept are not taken: {why}."));
        }
        warnings.extend(self.norm_problems.iter().cloned());
        let norm = self.asked.norm.as_ref().map(|a| {
            let title = self.norms.iter().find(|n| n.asked == *a);
            let title = title.map_or("no plugin found that gives it".into(), |n| n.title.clone());
            (a.clone(), title)
        });
        Some(Made {
            now: self.now.clone(),
            rows,
            norm,
            feet_give: self.asked.feet_give,
            with_slope: self.asked.slope,
            counts: self.count().words(),
            warnings,
            of,
            full,
            file,
        })
    }

    /// Writes the report into the file `to`, with the full reports of the
    /// ticked structures where that is chosen (they are run for it).
    pub fn write_report(&mut self, to: PathBuf, times: &Times, ctx: &egui::Context) {
        if self.report.is_going_on() || self.running() || !self.is_looked() {
            return;
        }
        let mut asked = Asked {
            to,
            of: Vec::new(),
            full: BTreeMap::new(),
        };
        let (which, _) = self.to_run();
        if self.report.full {
            let f = self.line().expect("it is looked at");
            let ticked = f
                .places
                .iter()
                .filter(|p| self.ticked.contains(&p.structure));
            asked.of = ticked.map(|p| p.structure.clone()).collect();
        }
        self.status = None;
        if asked.of.is_empty() || which.is_empty() {
            self.report.step = Step::Looks {
                asked,
                begun: false,
            };
        } else {
            self.report.step = Step::Runs(asked);
            self.start(&which, Some(self.report.cases), times, ctx);
        }
        ctx.request_repaint();
    }

    /// After a look: the report that waited for it is written.
    pub(super) fn write_looked(&mut self, ctx: &egui::Context) {
        let asked = match std::mem::take(&mut self.report.step) {
            Step::Looks { asked, begun: true } => asked,
            other => {
                self.report.step = other;
                return;
            }
        };
        let Some(made) = self.made(asked.of, asked.full) else {
            self.status = Some(("the line's file does not read: no report".into(), true));
            return;
        };
        let (tx, rx) = channel();
        let cancel = CancelToken::new();
        let (to, c, ctx) = (asked.to.clone(), cancel.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(write(made, &to, &c));
            ctx.request_repaint();
        });
        self.report.step = Step::Writes {
            to: asked.to,
            rx,
            cancel,
            since: Instant::now(),
        };
    }

    /// What came of the report being written.
    pub(super) fn follow_report(&mut self) {
        let Step::Writes { to, rx, .. } = &self.report.step else {
            return;
        };
        let done = match rx.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("writing it broke off".to_owned()),
            Ok(done) => done,
        };
        let done = done.and_then(|()| crate::help::open(to));
        self.status = Some(match done {
            Ok(()) => (format!("Report written: {}", to.display()), false),
            Err(e) => (format!("Report {}: {e}", to.display()), true),
        });
        self.report.step = Step::None;
    }

    /// Pages of the report and seconds it takes, about.
    pub fn report_estimate(&self, times: &Times) -> (f64, f64) {
        let n = self.line().map_or(0, |f| f.places.len()) as f64;
        let points: BTreeSet<&str> = (0..self.now.len())
            .filter_map(|k| self.current(k))
            .flat_map(|k| {
                (k.open.gaps.iter())
                    .chain(&k.open.here)
                    .chain(&k.open.method)
            })
            .map(|p| p.text.as_str())
            .collect();
        let pages = 1.0 + (n / ROWS_A_PAGE).ceil() + (points.len() as f64 / POINTS_A_PAGE).ceil();
        if !self.report.full {
            return (pages, 0.0);
        }
        let (which, _) = self.to_run();
        let full: f64 = which
            .iter()
            .map(|k| full_pages(self.now[*k].size, self.now[*k].frame, self.report.cases))
            .sum();
        (pages + full, self.estimate(&which, times).0)
    }

    /// 4: the report with its length, or how far it is.
    pub(super) fn report_ui(&mut self, ui: &mut egui::Ui, times: &Times) {
        ui.horizontal_wrapped(|ui| {
            match &self.report.step {
                Step::None => {}
                // (The run's own row says how far it is, with Stop.)
                Step::Runs(a) => {
                    ui.weak(format!(
                        "The report is written after the run, with {} of {} full reports now",
                        a.full.len(),
                        a.of.len()
                    ));
                    return;
                }
                Step::Looks { .. } => {
                    ui.spinner();
                    ui.weak("The files are looked at once more for the report");
                    return;
                }
                Step::Writes { cancel, since, .. } => {
                    ui.spinner();
                    let s = since.elapsed().as_secs();
                    ui.label(format!("The report is written, {s} s"));
                    let stopped = cancel.is_cancelled();
                    let b = egui::Button::new(if stopped { "Stopping" } else { "Stop" });
                    if ui
                        .add_enabled(!stopped, b)
                        .on_hover_text("No file is written")
                        .clicked()
                    {
                        cancel.cancel();
                    }
                    return;
                }
            }
            let free = !self.running() && self.is_looked();
            let clicked = ui
                .add_enabled(free, egui::Button::new("4 Report\u{2026}"))
                .on_hover_text(
                    "Every structure of the line in one page to print (.html): what it is of, a \
                     row per structure as the table has it, and what is open, each thing once \
                     with its structures. Asks where to write it",
                )
                .on_disabled_hover_text(match self.running() {
                    true => "Not while structures are run",
                    false => "The files are being looked at",
                })
                .clicked();
            ui.add_enabled(
                free,
                egui::Checkbox::new(
                    &mut self.report.full,
                    format!(
                        "With the full report of the ticked ones ({})",
                        self.ticked.len()
                    ),
                ),
            );
            let mut few = self.report.cases == LoadCases::Governing;
            let b = egui::Checkbox::new(&mut few, "Governing load cases only");
            let r = ui
                .add_enabled(free && self.report.full, b)
                .on_hover_text(
                    "In the full reports, of each method the load case that governs, and each one \
                     above the limit or without an answer, with their loads; the rest is \
                     calculated all the same and left out of the paper. The verdicts of a design \
                     code stay whole",
                )
                .on_disabled_hover_text("Of the full reports");
            if r.changed() {
                self.report.cases = match few {
                    true => LoadCases::Governing,
                    false => LoadCases::All,
                };
            }
            tool_window::question(
                ui,
                "The report the Foundation panel saves of a structure, of each ticked one behind \
                 the table: every input, method and load case. The table keeps results in brief \
                 only, so the ticked structures are run again for it, as with Run",
            );
            if free {
                let (pages, seconds) = self.report_estimate(times);
                let mut words = format!("about {pages:.0} pages");
                if self.report.full && seconds > 0.0 {
                    words += &format!(", {}", about_words(seconds));
                }
                ui.weak(words);
                let not = self.to_run().1;
                if self.report.full && not > 0 {
                    let text = format!("{not} ticked cannot be run: no full report of them");
                    ui.colored_label(ui.visuals().warn_fg_color, text);
                }
            }
            if clicked {
                let name = self.line().map_or(String::new(), |f| f.head.line.clone());
                let to = rfd::FileDialog::new()
                    .add_filter("Report", &["html"])
                    .set_file_name(format!("{name} foundations.html"))
                    .save_file();
                if let Some(to) = to {
                    self.write_report(to, times, ui.ctx());
                }
            }
        });
    }
}

/// Writes the report of `made` into `to`, whole or not at all.
fn write(made: Made, to: &Path, cancel: &CancelToken) -> Result<(), String> {
    let going = || match cancel.is_cancelled() {
        true => Err("stopped, no file is written".to_owned()),
        false => Ok(()),
    };
    let doc = document(made, &today());
    going()?;
    let html = doc.html();
    going()?;
    ohl_structure_edit::write_whole(to, html.as_bytes()).map_err(|e| e.to_string())
}

/// So many structures are named also when they are all.
const FEW: usize = 3;

/// The structures `of` out of `all` by name: "T1, T4", "all 12 structures
/// with a result", "11 of the 12 structures with a result, all but T3"; more
/// than [`FEW`] one after the other in the table: "T4 to T9".
fn names(rows: &[Row], of: &BTreeSet<usize>, all: &[usize], what: &str) -> String {
    let list = |k: &mut dyn Iterator<Item = usize>| -> String {
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for k in k {
            match runs.last_mut() {
                Some((_, last)) if *last + 1 == k => *last = k,
                _ => runs.push((k, k)),
            }
        }
        let id = |k: usize| rows[k].id.clone();
        let words = |(a, b): (usize, usize)| match b - a < FEW {
            true => (a..=b).map(id).collect::<Vec<_>>().join(", "),
            false => format!("{} to {}", id(a), id(b)),
        };
        runs.into_iter().map(words).collect::<Vec<_>>().join(", ")
    };
    let without = all.len().saturating_sub(of.len());
    if of.len() <= FEW || of.len() <= without {
        list(&mut of.iter().copied())
    } else if without == 0 {
        format!("all {} structures {what}", all.len())
    } else {
        let but = list(&mut all.iter().copied().filter(|k| !of.contains(k)));
        format!(
            "{} of the {} structures {what}, all but {but}",
            of.len(),
            all.len()
        )
    }
}

/// `path` from `folder`, where it is in it.
fn from(folder: &Path, path: &Path) -> String {
    match path.strip_prefix(folder) {
        Ok(short) => short.display().to_string(),
        Err(_) => without_home(path),
    }
}

/// How a row came out, in words, and whether it is marked.
fn result(r: &Row) -> (String, Flag) {
    match (&r.state, &r.current) {
        (State::Current(_), Some(k)) => match k.came_to {
            CameTo::Kept => (
                k.said(),
                Flag::of(k.slope_wrong(), k.to_settle > 0 || !r.confirmed),
            ),
            CameTo::NotKept => (k.said(), Flag::Beyond),
            CameTo::Open => (format!("no verdict. {}", k.said()), Flag::NotChecked),
            CameTo::Calculated => (
                match &k.slope {
                    Some((slope, _)) => format!("no verdict: calculated, no design code. {slope}"),
                    None => "no verdict: calculated, no design code".into(),
                },
                Flag::of(
                    k.no_resistance || k.ratio.is_some_and(|r| r > 1.0) || k.slope_wrong(),
                    true,
                ),
            ),
            CameTo::Failed => (
                format!("no verdict: not calculated: {}", k.words),
                Flag::NotChecked,
            ),
        },
        (State::Changed(what), _) => (
            format!(
                "OUT OF DATE, no verdict: the run of {} counts no more, another one since: {}",
                r.date,
                what.join(", ")
            ),
            Flag::NotChecked,
        ),
        _ => (
            match &r.not_ready {
                Some(why) => format!("no verdict: not run, it cannot be: {why}"),
                None => "no verdict: not run".into(),
            },
            Flag::NotChecked,
        ),
    }
}

fn table(rows: &[Row]) -> Table {
    let mut t = Table::new(vec![
        Column::text("Structure"),
        Column::text("Foundation"),
        Column::text("Ground"),
        Column::text("Governs"),
        Column::num("Used"),
        Column::text("Result"),
        Column::text("Open"),
        Column::text("Run on"),
    ])
    .saying();
    for r in rows {
        let named = |k: usize| match (&r.stands[k], r.no_file[k]) {
            (None, _) => "none".to_owned(),
            (Some(id), true) => format!("{id}: no file"),
            (Some(id), false) => id.clone(),
        };
        let (foundation, ground) = (named(0), named(1));
        let ground = match (&r.stands[1], r.away.as_str()) {
            (None, _) => ground,
            (_, away) => {
                let away = match away {
                    "" => String::new(),
                    a if a.starts_with("not known") => ", distance not known".to_owned(),
                    a => format!(", taken {a} away"),
                };
                let confirmed = if r.confirmed {
                    "confirmed"
                } else {
                    "NOT CONFIRMED"
                };
                format!("{ground}{away}, {confirmed}")
            }
        };
        let current = r.current.as_ref();
        let of = |f: fn(&Kept) -> String| current.map_or(String::new(), f);
        let open = current.map_or(String::new(), |k| {
            // (As the headings behind the table count them.)
            let (over, unchecked) = k.keeps();
            let unchecked = match unchecked + usize::from(!r.confirmed) {
                0 => "Not checked: none".to_owned(),
                n => format!("Not checked: {n}"),
            };
            let mut all = vec![unchecked];
            if over > 0 {
                all.insert(0, format!("Limits exceeded: {over}"));
            }
            if k.not_safe > 0 {
                all.push(format!("NOT ON THE SAFE SIDE: {}", k.not_safe));
            }
            all.join("; ")
        });
        let (result, flag) = result(r);
        t.row_flagged(
            vec![
                format!("{} ({})", r.id, r.structure_type),
                foundation,
                ground,
                of(|k| match k.case.is_empty() {
                    true => k.part.clone(),
                    false => format!("{}, load case {}", k.part, k.case),
                }),
                of(used),
                result,
                open,
                // (Of one out of date: said with its result.)
                of(|k| k.date.clone()),
            ],
            flag,
        );
    }
    t
}

/// The files the line's structures are made of, by kind.
fn made_of(made: &Made) -> [BTreeSet<PathBuf>; 5] {
    let f = &made.file;
    let mut all: [BTreeSet<PathBuf>; 5] = Default::default();
    let mut read = BTreeSet::new();
    let mut asked = BTreeSet::new();
    let plugin = (made.norm.as_ref()).map(|(a, _)| a.split('/').next().unwrap_or(a));
    for (p, now) in f.places.iter().zip(&made.now) {
        all[0].extend(p.file.clone());
        let foundation = now.foundation.iter().flatten().next();
        all[1].extend(foundation.cloned());
        if let Some(at) = foundation
            && now.prints.named.is_some()
            && read.insert(at)
            && let Ok(text) = std::fs::read_to_string(at)
        {
            all[4].extend(library::files(&library::folders_of(at), &text));
        }
        all[2].extend(now.ground.iter().flatten().cloned());
        if let (Some(plugin), Some(at), Some(place)) = (plugin, foundation, place_of(f, p)) {
            let folders = plugin_folders(at, &place);
            if asked.insert(folders.clone()) {
                let folders: Vec<&Path> = folders.iter().map(PathBuf::as_path).collect();
                all[3].extend(parameters_file(plugin, &folders));
            }
        }
    }
    all
}

/// What somebody typed of all that the report is made from: it stays as
/// typed ([`Document::take_marks_out`]).
fn typed(f: &LineFile, files: &[BTreeSet<PathBuf>; 5]) -> Typed {
    let mut out = Typed::default();
    out.add(&f.head.line);
    out.add(&f.path);
    out.add(files);
    // (Line by line: the file of the structures of a long line is long.)
    for p in files.iter().flatten().chain([&f.path]) {
        let Ok(file) = std::fs::File::open(p) else {
            continue;
        };
        for l in std::io::BufReader::new(file).lines().map_while(Result::ok) {
            out.add_file(&l);
        }
    }
    out
}

/// Those `files` in words, from `folder`.
fn files(made: &Made, files: &[BTreeSet<PathBuf>; 5], folder: &Path) -> Vec<String> {
    let f = &made.file;
    let mut out = vec![
        format!("Folder: {}", without_home(folder)),
        format!("Line: {}", from(folder, &f.head.source)),
        format!("Its structures with their loads: {}", from(folder, &f.path)),
        format!("Results: {}", from(folder, &f.head.results)),
    ];
    for (what, all) in [
        "Structure types",
        "Foundations",
        "Grounds",
        "Values of the design code",
        "Libraries the foundations take values from",
    ]
    .iter()
    .zip(files)
    {
        if !all.is_empty() {
            let all: Vec<String> = all.iter().map(|p| from(folder, p)).collect();
            out.push(format!("{what}: {}", all.join(", ")));
        }
    }
    out
}

/// What is said of structures in `words`, each once with its structures.
fn grouped(
    rows: &[Row],
    all: &[usize],
    words: impl Fn(usize, &Row) -> Option<String>,
) -> Vec<String> {
    let mut by: Vec<(String, BTreeSet<usize>)> = Vec::new();
    for k in all {
        let Some(w) = words(*k, &rows[*k]) else {
            continue;
        };
        match by.iter_mut().find(|(x, _)| *x == w) {
            Some((_, of)) => {
                of.insert(*k);
            }
            None => by.push((w, BTreeSet::from([*k]))),
        }
    }
    (by.into_iter())
        .map(|(w, of)| format!("{w} [{}]", names(rows, &of, all, "of the line")))
        .collect()
}

/// What is open, each different thing once with its structures.
fn what_is_open(doc: &mut Document, rows: &[Row]) {
    let line: Vec<usize> = (0..rows.len()).collect();
    let counts: Vec<usize> = (line.iter().copied())
        .filter(|k| rows[*k].current.is_some())
        .collect();
    doc.h2("What is open");
    doc.para(
        "Each different thing once, by its kind, with the structures it is said of. Where in a \
         structure and under which load case is in the report of that structure. \"T4 to T9\": \
         these two and all between them in the table.",
    );
    let none = grouped(rows, &line, |_, r| match (&r.state, &r.current) {
        (_, Some(k)) if k.came_to == CameTo::Failed => {
            Some(format!("not to be calculated: {}", k.words))
        }
        (_, Some(_)) => None,
        (State::Changed(what), _) => Some(format!(
            "out of date, another one since: {}",
            what.join(", ")
        )),
        _ => Some(match &r.not_ready {
            Some(why) => format!("not run, it cannot be: {why}"),
            None => "not run".into(),
        }),
    });
    let mut list = |title: &str, all: Vec<String>| {
        if !all.is_empty() {
            doc.h3(format!("{title}: {}", all.len()));
            doc.list(all);
        }
    };
    list("No result, so nothing is known of these", none);
    let of = |all: fn(&Open) -> &Vec<Point>| {
        let each = (counts.iter())
            .flat_map(|k| rows[*k].current.iter().map(move |c| (*k, c)))
            .flat_map(|(k, c)| all(&c.open).iter().map(move |p| (k, p)));
        let words = |(p, of): (Point, BTreeSet<usize>)| {
            let at = names(rows, &of, &counts, "with a result");
            let text = format!("{} [{at}]", Open::default().to_settle(&p, true));
            (p.is_over(), text)
        };
        across(each).into_iter().map(words).collect::<Vec<_>>()
    };
    let mut gaps = of(|o| &o.gaps);
    // (Of the line, whether they are run or not.)
    gaps.extend(
        grouped(rows, &line, |_, r| {
            let ground = r.stands[1].as_ref().filter(|_| !r.confirmed)?;
            let mut o = Open::default();
            o.unconfirmed(ground);
            Some(o.to_settle(&o.gaps[0], true))
        })
        .into_iter()
        .map(|t| (false, t)),
    );
    if gaps.is_empty() && !counts.is_empty() {
        doc.para("Nothing is left open, of the structures with a result.");
    }
    // The headings of the window of one foundation. (What the structure says of
    // its loads is kept with what is of the foundation: `Open::bare`.)
    let not_safe = |of: About, all: Vec<(bool, String)>| {
        (all.into_iter()).map(move |(_, t)| (Category::NotSafe(of), t))
    };
    let told = (gaps.into_iter())
        .map(|(over, t)| match over {
            true => (Category::Over, t),
            false => (Category::NotChecked, t),
        })
        .chain(not_safe(About::Foundation, of(|o| &o.here)))
        .chain(not_safe(About::Methods, of(|o| &o.method)));
    doc.noted(told.collect());
}

/// The report.
fn document(mut made: Made, date: &str) -> Document {
    let head = &made.file.head;
    let rows = &made.rows;
    let mut doc = Document::new("Foundations of a line", &head.line, date);
    for w in &made.warnings {
        doc.para(w.clone());
    }
    let n = |of: fn(&State) -> bool| rows.iter().filter(|r| of(&r.state)).count();
    let run = n(|s| matches!(s, State::Current(_)));
    let old = n(|s| matches!(s, State::Changed(_)));
    let not = n(|s| matches!(s, State::NotRun));
    let cannot = (rows.iter())
        .filter(|r| r.current.is_none() && r.not_ready.is_some())
        .count();
    doc.para(format!(
        "{}: {run} run, with a result that counts; {old} out of date; {not} not run. Of those \
         without a result that counts {cannot} cannot be run.",
        head.of,
    ));
    doc.para(format!("How they came out: {}.", made.counts));
    doc.h2("What was asked, and what worked it out");
    let mut by = vec![
        match &made.norm {
            Some((asked, title)) => format!("Design code: {title} ({asked})"),
            None => "Design code: none. The foundations are calculated only: there is no \
                     verdict, and \"Used\" is the load over the resistance a published method \
                     gives, no factor on either"
                .into(),
        },
        match made.feet_give {
            true => "The feet give under the loads".into(),
            false => "The feet are taken as not moving under the loads".to_owned(),
        },
        match made.with_slope {
            true => "The slope as a whole is calculated with each foundation on it".into(),
            false => "The slope as a whole is not calculated".to_owned(),
        },
        format!(
            "This report and the results that count: OHL-Foundations {}, fingerprint of its file {}",
            crate::VERSION,
            made.now.first().map_or("", |n| &n.prints.program)
        ),
        format!(
            "The line's structures and loads: {}, {}",
            head.by, head.written
        ),
    ];
    let plugins: BTreeSet<&String> = (rows.iter())
        .filter_map(|r| r.current.as_ref()?.judged_by.as_ref())
        .collect();
    by.extend(plugins.into_iter().map(|p| format!("Judged by: {p}")));
    doc.list(by);
    if !head.notes.is_empty() {
        doc.para("Said of the loads of all structures:");
        doc.list(head.notes.clone());
    }
    doc.h2("Files");
    let folder = head.source.parent().unwrap_or(Path::new("")).to_path_buf();
    let read = made_of(&made);
    doc.list(files(&made, &read, &folder));
    if !made.of.is_empty() {
        doc.h2("Full reports behind the table");
        let why = |k: usize| match (&rows[k].current, made.full.contains_key(&rows[k].id)) {
            (Some(_), true) => None,
            (Some(c), false) => Some(c.words.clone()),
            (None, _) => Some(result(&rows[k]).0),
        };
        let asked: Vec<usize> = (0..rows.len())
            .filter(|k| made.of.contains(&rows[*k].id))
            .collect();
        let of: BTreeSet<usize> = asked
            .iter()
            .copied()
            .filter(|k| why(*k).is_none())
            .collect();
        if !of.is_empty() {
            let of = names(rows, &of, &asked, "ticked");
            doc.para(format!("Of {of}."));
        }
        let left = grouped(rows, &asked, |k, _| why(k).map(|w| format!("None: {w}")));
        doc.list(left);
    }
    doc.page_break();
    doc.h2("The structures");
    doc.para(match made.norm {
        Some(_) => {
            "A row for each. \"Used\": how much of what the design code allows the governing \
             clause uses. Marked: not kept, not judged, something not checked, or out of date."
        }
        None => {
            "A row for each. \"Used\": the load over the resistance, no factor on either; no \
             verdict. Marked: the load above the resistance, not to be calculated, or out of date."
        }
    });
    doc.note(
        "\"Open\", as the headings of the list behind this table: a limit exceeded or something \
         not checked, no pass before; and what is NOT ON THE SAFE SIDE because of this foundation, its \
         ground, its loads or the check.",
    );
    doc.table(table(rows));
    doc.page_break();
    what_is_open(&mut doc, rows);
    // (The full reports have lost theirs, each knowing what was typed.)
    doc.take_marks_out(|| typed(&made.file, &read));
    for r in rows {
        // (A result that counts no more has no report either.)
        let Some(d) = made.full.remove(&r.id).filter(|_| r.current.is_some()) else {
            continue;
        };
        doc.page_break();
        doc.h2(format!("{}: {} \u{2014} {}", r.id, d.what, d.title));
        doc.blocks.extend(d.blocks);
    }
    doc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structures_are_named_the_shorter_way() {
        let row = |k: usize| Row {
            id: format!("T{k}"),
            structure_type: String::new(),
            stands: [None, None],
            no_file: [false; 2],
            away: String::new(),
            confirmed: false,
            state: State::NotRun,
            not_ready: None,
            current: None,
            date: String::new(),
        };
        let rows: Vec<Row> = (0..10).map(row).collect();
        let all: Vec<usize> = (1..6).collect();
        let of = |k: &[usize]| names(&rows, &k.iter().copied().collect(), &all, "of the line");
        assert_eq!(of(&[2]), "T2");
        assert_eq!(of(&[2, 5]), "T2, T5");
        assert_eq!(of(&[1, 2, 5]), "T1, T2, T5");
        assert_eq!(
            of(&[1, 2, 4, 5]),
            "4 of the 5 structures of the line, all but T3"
        );
        assert_eq!(of(&[1, 2, 3, 4, 5]), "all 5 structures of the line");
        // More than three one after the other, and what is between not of them.
        let all: Vec<usize> = (0..10).collect();
        let of = |k: &[usize]| names(&rows, &k.iter().copied().collect(), &all, "of the line");
        assert_eq!(of(&[0, 1, 2, 4]), "T0, T1, T2, T4");
        assert_eq!(of(&[0, 1, 2, 3, 6]), "T0 to T3, T6");
        assert_eq!(
            of(&[0, 1, 2, 3, 8, 9]),
            "6 of the 10 structures of the line, all but T4 to T7"
        );
        assert_eq!(
            names(&rows, &BTreeSet::from([7]), &[7], "of the line"),
            "T7"
        );
    }
}
