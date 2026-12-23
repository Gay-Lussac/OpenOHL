// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The panel.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;
use ohl_foundation_link::check::{Checked, Offered, Outcome, code, offered, parameters_file};
use ohl_foundation_link::check_report::today;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::SupportLoads;
use ohl_render::Scene;
use ohl_ui::messages::{error_label, ok_color};
use ohl_ui::rows::Table;
use ohl_ui::tool_window;

use crate::files::{Chosen, FOUNDATIONS, GROUNDS, Picked, Settings, name, written};
use crate::results::{Row, Shown};
use crate::scene::{Drawn, scene};
use crate::times::{Size, about};
use crate::work::{Ended, Question, Run, Structure};

/// Its title.
pub const TITLE: &str = "Foundation";

/// Its page and section of the user guide.
pub const GUIDE: (&str, &str) = ("user-guide/structure-foundation", "foundation");

const INTRO: &str = "Calculates the foundation this structure stands on under its load cases, and \
     checks it with a design code. Pick the foundation and the ground, then Run.";

const MORE: &str = "The structure is solved for all its load cases on the extension shown, the \
     forces on its feet go into the foundation, and a design code's plugin judges it. The \
     program has no limit of its own: without a plugin the foundation is calculated, not checked. \
     What a plugin leaves open is no pass, and what is NOT ON THE SAFE SIDE says what makes it \
     safe. Nothing here changes the structure or the files picked; which ones were picked is \
     kept on this computer, not in the project. In active development.";

const NO_NORM: &str = "None: calculate only";

/// How often the files are looked at.
const LOOK: Duration = Duration::from_secs(1);

/// The most lines of what is open or not on the safe side shown beside the
/// outcome; how many more there are is said.
const BESIDE: usize = 4;

/// How wide the boxes to pick from are, px.
const BOX: f32 = 260.0;

/// What the program with the structure hands over, each frame.
pub struct Host<'a> {
    /// The structure in words ("type-02 at T2").
    pub title: String,
    /// What picks are remembered for: the structure's file and place.
    pub place: String,
    /// Its folder.
    pub dir: Option<&'a Path>,
    /// Its feet, m (right, ahead, up), and a pole's diameter there.
    pub feet: Vec<[f64; 3]>,
    /// A pole's diameter at the ground, m.
    pub pole: Option<f64>,
    /// Another one whenever a run would find something else.
    pub key: u64,
    /// What the time of a run depends on.
    pub size: Size,
    /// Its load cases in words ("42 load cases by …").
    pub loads: String,
    /// What makes the loads less than what a check asks for (empty: nothing).
    pub loads_warning: String,
    /// Why it cannot be run (none: it can).
    pub not_ready: Option<String>,
    /// The structure as it is now, for a run.
    pub take: Box<dyn Fn() -> Structure + 'a>,
    /// Opens a page of the manual at a section.
    pub guide: &'a dyn Fn((&'static str, &'static str)) -> Result<(), String>,
    /// Opens a file with the system's program for it.
    pub open: &'a dyn Fn(&Path) -> Result<(), String>,
}

/// What the panel asks of the program around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// The place where the structure's load cases are made.
    LoadCases,
}

/// A run's answer and what it was asked for.
struct Done {
    key: u64,
    shown: Result<Shown, String>,
    took: Duration,
}

/// A run going on.
struct Going {
    /// What it was asked, as a number.
    key: u64,
    size: Size,
    /// Seconds it was estimated to take.
    estimate: f64,
    run: Run,
}

/// The panel's state.
#[derive(Default)]
pub struct FoundationPanel {
    /// Kept between two starts of the program around it.
    pub settings: Settings,
    /// The structure it is on.
    place: String,
    foundation: Option<Picked<FoundationType>>,
    ground: Option<Picked<GroundProfile>>,
    norm: Option<String>,
    /// The files offered, and the checks found, with what went wrong.
    files: [Vec<PathBuf>; 2],
    norms: Vec<Offered>,
    norm_problems: Vec<String>,
    looking: Option<Receiver<(Vec<Offered>, Vec<String>)>>,
    /// The folders `norms` were found for.
    norms_of: Option<Vec<PathBuf>>,
    looked: Option<Instant>,
    /// The files of the check picked, as last looked at.
    norm_files: Option<Written>,
    /// What a run now would be asked, as a number ([`Self::key`]).
    now: u64,
    run: Option<Going>,
    done: Option<Done>,
    /// Said under Run.
    said: Option<(String, bool)>,
    /// The row clicked.
    picked: Option<usize>,
}

/// The parameter file, when it and the plugin's code were written.
type Written = (Option<PathBuf>, Option<SystemTime>, Option<SystemTime>);

impl FoundationPanel {
    /// The panel with what was kept.
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    /// The answer to what a run now would be asked (none: not run, or out of
    /// date).
    fn current(&self) -> Option<&Shown> {
        let done = self.done.as_ref().filter(|d| d.key == self.now)?;
        done.shown.as_ref().ok()
    }

    /// What the foundation as it is now came to, in words (none: not run, or
    /// out of date).
    pub fn outcome(&self) -> Option<&str> {
        self.current().map(|s| s.outcome.as_str())
    }

    /// Its check (none: also where no design code was asked).
    pub fn checked(&self) -> Option<&Checked> {
        self.current()?.answer.checked.as_ref()
    }

    /// The loads it was calculated with.
    pub fn loads(&self) -> Option<&SupportLoads> {
        self.current().map(|s| &s.answer.loads)
    }

    /// The checks the plugins found give, as [`Self::pick_norm`] takes them.
    pub fn checks(&self) -> Vec<&str> {
        self.norms.iter().map(|n| n.asked.as_str()).collect()
    }

    /// Stops the run going on; nothing of it is kept.
    pub fn stop(&self) {
        if let Some(g) = &self.run {
            g.run.stop();
        }
    }

    /// Whether a run is going on.
    pub fn running(&self) -> bool {
        self.run.is_some()
    }

    /// Picks the foundation's file.
    pub fn pick_foundation(&mut self, file: Option<PathBuf>) {
        self.foundation = file.map(|f| Picked::open(f, FoundationType::parse));
        self.keep();
    }

    /// Picks the ground's file.
    pub fn pick_ground(&mut self, file: Option<PathBuf>) {
        self.ground = file.map(|f| Picked::open(f, GroundProfile::parse));
        self.keep();
    }

    /// Picks the check, `plugin/method` (none: calculate only).
    pub fn pick_norm(&mut self, norm: Option<String>) {
        self.norm = norm;
        self.keep();
    }

    fn keep(&mut self) {
        let chosen = Chosen {
            foundation: self.foundation.as_ref().map(|p| p.path.clone()),
            ground: self.ground.as_ref().map(|p| p.path.clone()),
            norm: self.norm.clone(),
        };
        self.settings.keep(&self.place, &chosen);
        // (Another folder, another plugin beside it.)
        self.looked = None;
    }

    /// Where the plugins are looked for: beside the foundation, then beside
    /// the structure.
    fn folders(&self, host: &Host) -> Vec<PathBuf> {
        let beside = self.foundation.as_ref().and_then(|p| p.path.parent());
        let mut out: Vec<PathBuf> = Vec::new();
        for f in [beside, host.dir].into_iter().flatten() {
            if !out.iter().any(|o| o == f) {
                out.push(f.to_owned());
            }
        }
        out
    }

    /// The files of the check picked: its parameters and when they and its
    /// code were written.
    fn norm_written(&self, host: &Host) -> Option<Written> {
        let asked = self.norm.as_deref()?;
        let plugin = asked.split('/').next().unwrap_or(asked);
        let folders = self.folders(host);
        let folders: Vec<&Path> = folders.iter().map(PathBuf::as_path).collect();
        let file = parameters_file(plugin, &folders);
        let code = (self.norms.iter().find(|n| n.plugin == plugin))
            .and_then(|n| code(&n.dir))
            .and_then(|f| written(&f));
        let at = file.as_deref().and_then(written);
        Some((file, at, code))
    }

    /// What a run now would be asked, as a number.
    fn key(&self, host: &Host) -> u64 {
        let mut h = DefaultHasher::new();
        host.key.hash(&mut h);
        host.place.hash(&mut h);
        (self.foundation.as_ref().map(|p| (&p.path, p.stamp))).hash(&mut h);
        (self.ground.as_ref().map(|p| (&p.path, p.stamp))).hash(&mut h);
        self.norm.hash(&mut h);
        self.norm_files.hash(&mut h);
        h.finish()
    }

    /// Everything read again that can have changed.
    fn look(&mut self, host: &Host, ctx: &egui::Context) {
        if self.place != host.place {
            // Another structure: its own picks, and no result of the last.
            if let Some(g) = self.run.take() {
                g.run.stop();
            }
            let chosen = self.settings.chosen(&host.place);
            self.place.clone_from(&host.place);
            self.foundation = (chosen.foundation).map(|f| Picked::open(f, FoundationType::parse));
            self.ground = (chosen.ground).map(|f| Picked::open(f, GroundProfile::parse));
            self.norm = chosen.norm;
            (self.done, self.said, self.picked, self.looked) = (None, None, None, None);
        }
        if let Some(rx) = &self.looking
            && let Ok((norms, problems)) = rx.try_recv()
        {
            (self.norms, self.norm_problems, self.looking) = (norms, problems, None);
            self.looked = None;
        }
        ctx.request_repaint_after(LOOK);
        if self.looked.is_some_and(|t| t.elapsed() < LOOK) {
            return;
        }
        self.looked = Some(Instant::now());
        if let Some(p) = &mut self.foundation {
            p.look();
        }
        if let Some(p) = &mut self.ground {
            p.look();
        }
        self.files = [FOUNDATIONS, GROUNDS].map(|e| self.settings.offered(host.dir, e));
        let folders = self.folders(host);
        if self.looking.is_none() && self.norms_of.as_ref() != Some(&folders) {
            self.ask_for_norms(folders, ctx);
        }
        self.norm_files = self.norm_written(host);
    }

    /// Looks for the checks there are, on a thread (each plugin is compiled
    /// once).
    fn ask_for_norms(&mut self, folders: Vec<PathBuf>, ctx: &egui::Context) {
        let (tx, rx) = channel();
        let (asked, ctx) = (folders.clone(), ctx.clone());
        std::thread::spawn(move || {
            let folders: Vec<&Path> = asked.iter().map(PathBuf::as_path).collect();
            let _ = tx.send(offered(&folders));
            ctx.request_repaint();
        });
        self.looking = Some(rx);
        self.norms_of = Some(folders);
    }

    /// Takes the answer of a run that ended.
    fn poll(&mut self) {
        let Some(g) = &self.run else {
            return;
        };
        let Some(ended) = g.run.ended() else {
            return;
        };
        let (key, size) = (g.key, g.size);
        self.run = None;
        match ended {
            Ended::Stopped => {
                self.said = Some(("stopped: nothing was calculated".into(), false));
            }
            Ended::Answered(answer, took) => {
                if let Ok(a) = &*answer {
                    let (frame, norm) = (a.foundation.frame.is_some(), a.checked.is_some());
                    (self.settings.times).add(size, frame, norm, took.as_secs_f64());
                }
                self.done = Some(Done {
                    key,
                    shown: answer.map(Shown::new),
                    took,
                });
                (self.said, self.picked) = (None, None);
            }
        }
    }

    /// Why Run cannot be pressed.
    fn why_not(&self, host: &Host) -> Option<String> {
        if let Some(why) = &host.not_ready {
            return Some(why.clone());
        }
        if self.foundation.is_none() {
            return Some("Pick a foundation first".into());
        }
        if self.ground.is_none() {
            return Some("Pick a ground first".into());
        }
        let unread = self.foundation.as_ref().is_some_and(|p| p.read.is_err())
            || self.ground.as_ref().is_some_and(|p| p.read.is_err());
        if unread {
            return Some("A file picked does not read".into());
        }
        // (What the check's own files are is known when the plugins are.)
        self.norm.as_ref()?;
        if self.looking.is_some() || self.norms_of.is_none() {
            return Some("The plugins are being asked".into());
        }
        (self.norm_missing().is_some()).then(|| "The check picked is not there".into())
    }

    /// Brings it up to date with its files and its run: what a run now would
    /// be asked, as a number.
    fn refresh(&mut self, host: &Host, ctx: &egui::Context) -> u64 {
        self.look(host, ctx);
        self.poll();
        self.now = self.key(host);
        self.now
    }

    /// The panel.
    pub fn ui(&mut self, ui: &mut egui::Ui, host: &Host) -> Option<Asked> {
        self.refresh(host, ui.ctx());
        let mut asked = None;
        tool_window::intro(ui, INTRO, MORE, "foundation", || (host.guide)(GUIDE));
        self.fields(ui, host, &mut asked);
        ui.separator();
        let key = self.key(host);
        self.run_row(ui, host, key);
        self.answer_ui(ui, host, key);
        asked
    }

    fn fields(&mut self, ui: &mut egui::Ui, host: &Host, asked: &mut Option<Asked>) {
        egui::Grid::new("foundation-fields")
            .num_columns(2)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.label("Structure");
                ui.label(&host.title);
                ui.end_row();

                tool_window::label(
                    ui,
                    TITLE,
                    "A foundation type (.ohlfo): its measures and concrete. The files beside the \
                     structure, in Foundations there, and where the last ones were picked",
                );
                let now = self.foundation.as_ref().map(Picked::name);
                if let Some(f) = file_box(ui, TITLE, now, &self.files[0], FOUNDATIONS) {
                    self.pick_foundation(f);
                }
                ui.end_row();
                error_row(
                    ui,
                    self.foundation.as_ref().and_then(|p| p.read.as_ref().err()),
                );

                tool_window::label(
                    ui,
                    "Ground",
                    "The layers of the ground and the water in it (.ohlgr), each value with where \
                     it is from. The files beside the structure, in Grounds there, and where the \
                     last ones were picked",
                );
                let now = self.ground.as_ref().map(Picked::name);
                if let Some(f) = file_box(ui, "Ground", now, &self.files[1], GROUNDS) {
                    self.pick_ground(f);
                }
                ui.end_row();
                error_row(ui, self.ground.as_ref().and_then(|p| p.read.as_ref().err()));

                tool_window::label(
                    ui,
                    "Loads",
                    "The load cases the structure is solved for: those a design code asks for at \
                     its place in the line, or its own load table",
                );
                ui.horizontal(|ui| {
                    ui.label(&host.loads);
                    if ui
                        .button("Load cases\u{2026}")
                        .on_hover_text("Where the load cases of this structure are made")
                        .clicked()
                    {
                        *asked = Some(Asked::LoadCases);
                    }
                });
                ui.end_row();
                if !host.loads_warning.is_empty() {
                    ui.label("");
                    ui.colored_label(ui.visuals().warn_fg_color, &host.loads_warning);
                    ui.end_row();
                }

                tool_window::label(
                    ui,
                    "Check by",
                    "The design code that judges the foundation: a plugin with a foundation \
                     check, looked for in Plugins beside the foundation, beside the structure, \
                     then among the plugins installed. None: calculated, not checked",
                );
                self.norm_box(ui);
                ui.end_row();
                error_row(ui, self.norm_missing().as_ref());
                let problems = self.norm_problems.join("\n");
                error_row(ui, (!problems.is_empty()).then_some(&problems));
            });
    }

    /// Why the check picked is not there.
    fn norm_missing(&self) -> Option<String> {
        let asked = self.norm.as_deref()?;
        let known = self.looking.is_none() && self.norms_of.is_some();
        (known && !self.norms.iter().any(|n| n.asked == asked)).then(|| {
            format!("{asked}: no plugin found gives this check. Pick another one, or install it")
        })
    }

    fn norm_box(&mut self, ui: &mut egui::Ui) {
        let title = |n: &Offered| format!("{} ({})", n.title, n.plugin);
        let now = match &self.norm {
            None => NO_NORM.to_owned(),
            Some(asked) => (self.norms.iter())
                .find(|n| n.asked == *asked)
                .map_or(asked.clone(), title),
        };
        let mut pick = None;
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("foundation-norm")
                .selected_text(now)
                .width(BOX)
                .truncate()
                .show_ui(ui, |ui| {
                    if ui.selectable_label(self.norm.is_none(), NO_NORM).clicked() {
                        pick = Some(None);
                    }
                    for n in &self.norms {
                        let on = self.norm.as_deref() == Some(&n.asked);
                        if ui.selectable_label(on, title(n)).clicked() {
                            pick = Some(Some(n.asked.clone()));
                        }
                    }
                });
            if self.looking.is_some() {
                ui.spinner().on_hover_text("Asking the plugins");
            }
        });
        if let Some(n) = pick {
            self.pick_norm(n);
        }
    }

    fn run_row(&mut self, ui: &mut egui::Ui, host: &Host, key: u64) {
        if let Some(Going {
            key: of,
            estimate,
            run,
            ..
        }) = &self.run
        {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(run.stage());
                let so_far = run.since.elapsed().as_secs();
                ui.weak(format!("{so_far} s ({} in all)", about(*estimate)));
                if run.stopping() {
                    ui.weak("stopping\u{2026}");
                } else if ui.button("Stop").clicked() {
                    run.stop();
                }
            });
            if *of != key {
                ui.weak("Something changed since this run was started: it answers for before.");
            }
            ui.ctx().request_repaint_after(Duration::from_millis(200));
            return;
        }
        let why = self.why_not(host);
        ui.horizontal(|ui| {
            let run = egui::Button::new(egui::RichText::new("Run").strong());
            let r = ui
                .add_enabled(why.is_none(), run)
                .on_disabled_hover_text(why.as_deref().unwrap_or_default());
            if r.clicked() {
                self.start(host, key, ui.ctx());
            }
            match &why {
                Some(w) => {
                    ui.weak(w);
                }
                None => {
                    let (s, here) = self.estimate(host.size);
                    ui.weak(about(s)).on_hover_text(if here {
                        "From the last runs on this computer"
                    } else {
                        "From runs on another computer; the next estimates follow this one's"
                    });
                }
            }
        });
        if let Some((text, error)) = &self.said {
            if *error {
                error_label(ui, text);
            } else {
                ui.weak(text);
            }
        }
    }

    /// Seconds a run will take, and whether runs here say so.
    fn estimate(&self, size: Size) -> (f64, bool) {
        let frame = (self.foundation.as_ref())
            .and_then(|p| p.read.as_ref().ok())
            .is_some_and(|f| f.frame.is_some());
        (self.settings.times).estimate(size, frame, self.norm.is_some())
    }

    fn start(&mut self, host: &Host, key: u64, ctx: &egui::Context) {
        let (Some(Ok(foundation)), Some(Ok(ground))) = (
            self.foundation.as_ref().map(|p| p.read.as_ref()),
            self.ground.as_ref().map(|p| p.read.as_ref()),
        ) else {
            return;
        };
        let q = Question {
            structure: (host.take)(),
            foundation: foundation.clone(),
            ground: ground.clone(),
            norm: self.norm.clone(),
            folders: self.folders(host),
        };
        self.said = None;
        self.run = Some(Going {
            key,
            size: host.size,
            estimate: self.estimate(host.size).0,
            run: Run::start(q, ctx),
        });
    }

    /// The outcome and what is open always in view, the rest scrolled.
    fn answer_ui(&mut self, ui: &mut egui::Ui, host: &Host, key: u64) {
        let Some(done) = &self.done else {
            return;
        };
        let current = done.key == key;
        ui.separator();
        let s = match &done.shown {
            Err(e) => {
                error_label(ui, format!("Not calculated: {e}"));
                if !current {
                    ui.weak("Something changed since: Run again.");
                }
                return;
            }
            Ok(s) => s,
        };
        if !current {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                egui::RichText::new(OUT_OF_DATE).strong(),
            );
        }
        let mut report = false;
        let mut clicked = None;
        ui.scope(|ui| {
            if current {
                let colour = match s.came_to {
                    Some(Outcome::Kept) if s.not_safe.is_empty() => ok_color(ui),
                    Some(Outcome::NotKept) => ui.visuals().error_fg_color,
                    _ => ui.visuals().warn_fg_color,
                };
                let text = egui::RichText::new(&s.outcome).strong();
                ui.add(egui::Label::new(text.color(colour)).wrap());
            } else {
                ui.disable();
            }
            let open = if s.came_to.is_some() {
                "Not judged"
            } else {
                "Not calculated"
            };
            points(ui, open, &s.open);
            points(ui, "NOT ON THE SAFE SIDE", &s.not_safe);
            ui.horizontal(|ui| {
                report = ui
                    .add_enabled(current, egui::Button::new("Report\u{2026}"))
                    .on_hover_text(
                        "The calculation and the check with every value, as a page to print",
                    )
                    .on_disabled_hover_text("Out of date: run it again first")
                    .clicked();
                let feet = s.answer.loads.feet.len();
                ui.weak(format!(
                    "{} load cases, {feet} {}, {:.1} s",
                    s.answer.loads.cases.len(),
                    if feet == 1 { "foot" } else { "feet" },
                    done.took.as_secs_f64()
                ));
            });
            if s.came_to.is_some() {
                let file = s.answer.parameters.as_ref().map_or(
                    "Its own values: no parameter file beside the foundation or the structure"
                        .to_owned(),
                    |f| format!("Its parameters: {}", f.display()),
                );
                ui.add(egui::Label::new(egui::RichText::new(file).small().weak()).truncate());
            }
            ui.add_space(4.0);
            let picked = self.picked.filter(|_| current);
            egui::ScrollArea::both()
                .id_salt("foundation-answer")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    clicked = table(ui, &s.rows, s.came_to.is_some(), current, picked);
                    if let Some(row) = picked.and_then(|k| s.rows.get(k)) {
                        ui.add_space(4.0);
                        ui.strong(format!("{}, {}", row.what, row.place));
                        ui.add(egui::Label::new(&row.words).wrap());
                    }
                    ui.add_space(6.0);
                    egui::CollapsingHeader::new("The calculation in short")
                        .default_open(s.came_to.is_none())
                        .show(ui, |ui| {
                            for l in &s.lines {
                                ui.add(egui::Label::new(l).wrap());
                            }
                        });
                    everything(ui, open, &s.open);
                    everything(ui, "NOT ON THE SAFE SIDE", &s.not_safe);
                });
        });
        if let Some(k) = clicked {
            self.picked = (self.picked != Some(k)).then_some(k);
        }
        if report {
            let text = s.answer.report(&today());
            self.said = save(host, &text);
        }
    }

    /// What the 3D view draws of it: a number that changes with it, and the
    /// scene when the view drew another one (`drawn`) last (none: nothing to
    /// draw).
    pub fn scene(
        &mut self,
        host: &Host,
        ctx: &egui::Context,
        drawn: Option<u64>,
    ) -> Option<(u64, Option<Scene>)> {
        let now = self.refresh(host, ctx);
        let foundation = self.foundation.as_ref()?;
        let of = foundation.read.as_ref().ok()?;
        let ground = self.ground.as_ref().and_then(|p| p.read.as_ref().ok());
        // (The row clicked of a result out of date marks nothing.)
        let shown = self.current();
        let row = shown.and_then(|s| s.rows.get(self.picked?));
        let mut h = DefaultHasher::new();
        now.hash(&mut h);
        row.is_some().then_some(self.picked).hash(&mut h);
        let key = h.finish();
        if drawn == Some(key) {
            return Some((key, None));
        }
        let feet = shown.map_or_else(|| host.feet.clone(), Shown::feet);
        let loads = match (shown, row) {
            (Some(s), Some(r)) => s.loads(&r.case),
            _ => &[],
        };
        let s = scene(&Drawn {
            bodies: &of.bodies(&feet, host.pole),
            feet: &feet,
            above_ground: of.above_ground(),
            water: ground
                .and_then(|g| g.water.as_ref()?.depth.as_ref())
                .map(|d| d.value.si()),
            picked: row.map_or(&[], |r| &r.feet),
            loads,
        });
        Some((key, Some(s)))
    }
}

/// Over a result that something changed since.
const OUT_OF_DATE: &str = "Out of date: something changed since. It says nothing about the \
     foundation as it is now; Run again.";

/// A file chosen from those offered or from a dialog: the new choice.
fn file_box(
    ui: &mut egui::Ui,
    what: &str,
    now: Option<String>,
    offered: &[PathBuf],
    extension: &str,
) -> Option<Option<PathBuf>> {
    let mut out = None;
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt(("foundation-file", extension))
            .selected_text(now.unwrap_or_else(|| "Pick one\u{2026}".into()))
            .width(BOX)
            .truncate()
            .show_ui(ui, |ui| {
                for f in offered {
                    let r = ui
                        .selectable_label(false, name(f))
                        .on_hover_text(f.display().to_string());
                    if r.clicked() {
                        out = Some(Some(f.clone()));
                    }
                }
                if offered.is_empty() {
                    ui.weak(format!("No .{extension} file beside the structure"));
                }
            });
        if ui
            .button("Other file\u{2026}")
            .on_hover_text(format!("A .{extension} file from anywhere"))
            .clicked()
            && let Some(f) = rfd::FileDialog::new()
                .add_filter(what, &[extension])
                .pick_file()
        {
            out = Some(Some(f));
        }
    });
    out
}

/// A row of the fields that says what is wrong with the one above.
fn error_row(ui: &mut egui::Ui, error: Option<&String>) {
    if let Some(e) = error {
        ui.label("");
        error_label(ui, e);
        ui.end_row();
    }
}

/// The first of `all` in a line each, cut off at the panel's width (whole
/// on hover and below), and how many there are.
fn points(ui: &mut egui::Ui, title: &str, all: &[String]) {
    if all.is_empty() {
        return;
    }
    let colour = ui.visuals().warn_fg_color;
    let title = format!("{title}: {}", all.len());
    ui.colored_label(colour, egui::RichText::new(title).strong());
    for t in &all[..all.len().min(BESIDE)] {
        // (The marks are said by the title.)
        let line = t.replace('\n', " ").replace("NOT ON THE SAFE SIDE: ", "");
        ui.add(egui::Label::new(format!("\u{2022} {line}")).truncate())
            .on_hover_text(t);
    }
    if all.len() > BESIDE {
        ui.weak(format!("and {} more, below", all.len() - BESIDE));
    }
}

/// All of them, whole.
fn everything(ui: &mut egui::Ui, title: &str, all: &[String]) {
    if all.is_empty() {
        return;
    }
    egui::CollapsingHeader::new(format!("{title}: all {}", all.len()))
        .id_salt(("foundation-all", title))
        .default_open(all.len() > BESIDE)
        .show(ui, |ui| {
            for t in all {
                ui.add(egui::Label::new(format!("\u{2022} {t}")).wrap());
            }
        });
}

/// The table; the row clicked.
fn table(
    ui: &mut egui::Ui,
    rows: &[Row],
    judged: bool,
    current: bool,
    picked: Option<usize>,
) -> Option<usize> {
    let mut columns = vec![
        (
            "Where",
            "Click a row: the 3D view marks the place, with the loads of its load case",
        ),
        (
            if judged { "Clause" } else { "Method" },
            "What was looked at",
        ),
        (
            if judged {
                "Usage"
            } else {
                "Demand / resistance"
            },
            if judged {
                "Share of what the design code allows"
            } else {
                "By the method with the lowest resistance, without any factor: no verdict"
            },
        ),
    ];
    if judged {
        columns.push(("Verdict", "The plugin's"));
    }
    columns.push(("Load case", "The one that governs"));
    let mut t = Table::new(ui, "foundation-rows", columns.len()).resizable(
        ui,
        if judged {
            "foundation-judged"
        } else {
            "foundation"
        },
    );
    t.header(ui, &columns);
    let mut clicked = None;
    t.rows(ui, rows.len(), None, |cells, k| {
        let r = &rows[k];
        if cells
            .cell(|ui| ui.selectable_label(picked == Some(k), &r.place))
            .on_hover_text(&r.words)
            .clicked()
        {
            clicked = Some(k);
        }
        cells.cell(|ui| ui.label(&r.what)).on_hover_text(&r.words);
        cells.cell(|ui| ui.label(&r.usage));
        if let Some(kept) = r.kept {
            cells.cell(|ui| {
                // (Out of date it is no verdict on what is there now.)
                if !current {
                    return ui.weak("out of date");
                }
                let colour = match kept {
                    Some(true) => ok_color(ui),
                    Some(false) => ui.visuals().error_fg_color,
                    None => ui.visuals().warn_fg_color,
                };
                ui.colored_label(colour, r.verdict)
            });
        }
        cells.cell(|ui| ui.label(&r.case));
    });
    clicked
}

/// Asks where, writes the report and opens it: what to say of it.
fn save(host: &Host, text: &str) -> Option<(String, bool)> {
    let file = rfd::FileDialog::new()
        .add_filter("Report", &["html"])
        .set_file_name("foundation.html")
        .save_file()?;
    let done = std::fs::write(&file, text)
        .map_err(|e| e.to_string())
        .and_then(|()| (host.open)(&file));
    Some(match done {
        Ok(()) => (format!("Report written: {}", file.display()), false),
        Err(e) => (format!("{}: {e}", file.display()), true),
    })
}
