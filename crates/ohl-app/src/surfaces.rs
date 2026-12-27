// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Project › Terrain › Terrain surfaces (TIN): the surfaces kept in the project.
//!
//! One is **active**: it is the ground — drawn, and used for clearances,
//! profiles and placing structures. Others can be **shown** too, each in
//! its colour (the "Other surfaces" layer). Surfaces are imported from
//! files (LandXML, OBJ, survey points triangulated, and the formats of
//! terrain plugins), built from the LiDAR ground classes, or kept from the
//! ground shown; renamed, exported (LandXML, OBJ) and deleted. Reading,
//! building and storing run in the background.
//!
//! Which surface is active and which are shown is each user's own choice,
//! remembered on their computer ([`crate::model::ViewPrefs`]) — never
//! written to the project nor sent to a server. The surfaces themselves
//! are part of the project: with a project hosted on a server they are
//! imported on the hosting computer.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

use eframe::egui;
use ohl_session::surfaces::SurfaceInfo;
use ohl_terrain::{Progress, Terrain};
use serde::{Deserialize, Serialize};

use crate::model::Model;

/// The project setting naming the surface the checks use (clearances):
/// one for everyone, unlike what each user shows. None: each user's
/// ground.
pub const CHECK_SETTING: &str = "app.check_surface";

/// The surface the checks use, as kept in the project.
pub fn check_surface(session: &ohl_session::Session) -> Option<String> {
    session.setting(CHECK_SETTING).ok().flatten()
}

/// The project setting of earlier builds (active surface and those
/// shown): read when this user has no choice of their own yet.
pub const SETTING: &str = "app.surfaces";

/// Which surface is the ground and which others are shown.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SurfaceSettings {
    /// The ground.
    #[serde(default)]
    pub active: Option<String>,
    /// Others shown, with their colour.
    #[serde(default)]
    pub shown: BTreeMap<String, [u8; 3]>,
}

impl SurfaceSettings {
    /// As kept in a project by an earlier build.
    pub fn read(session: &ohl_session::Session) -> Self {
        session
            .setting(SETTING)
            .ok()
            .flatten()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }
}

/// Another surface shown.
#[derive(Debug, Clone)]
pub struct OtherSurface {
    /// Name.
    pub name: String,
    /// The surface.
    pub terrain: Arc<Terrain>,
    /// Its colour.
    pub color: [u8; 3],
}

/// Colours given to surfaces shown, in turn.
const COLORS: [[u8; 3]; 6] = [
    [90, 170, 230],
    [230, 150, 60],
    [120, 200, 110],
    [210, 100, 200],
    [230, 220, 90],
    [150, 150, 150],
];

/// The stages of reading a stored surface, in words.
const READ_STORED: &str = "reading the surface from the project";
const INDEXING: &str = "indexing the triangles";
const TRIANGULATING_KEPT: &str = "triangulating the survey points";
const STORING: &str = ohl_io::surfaces::stage::STORING;

/// Reads a stored surface.
pub fn load(project: &Path, name: &str) -> Result<Terrain, String> {
    load_watched(project, name, &Progress::default())
}

/// [`load`] saying its stage in `progress` and stopping between stages
/// when asked (nothing is changed: a read).
fn load_watched(project: &Path, name: &str, progress: &Progress) -> Result<Terrain, String> {
    let session = ohl_session::Session::open(project).map_err(|e| e.to_string())?;
    read_mesh(&session, name, progress)
}

/// Surface `name` of `session` as a terrain, its stages in `progress`.
fn read_mesh(
    session: &ohl_session::Session,
    name: &str,
    progress: &Progress,
) -> Result<Terrain, String> {
    progress.stage(READ_STORED, "", None);
    let (points, triangles) = session.surface(name).map_err(|e| e.to_string())?;
    progress.check().map_err(|e| e.to_string())?;
    progress.stage(INDEXING, "", None);
    Terrain::from_mesh(points, triangles).map_err(|e| format!("{name}: {e}"))
}

/// Reads stored surface `name` as the ground: when it keeps its survey
/// points (O28 question 1), those on sorted by `scheme`'s survey codes and
/// the ground triangulated from those that stay ground; else its mesh.
pub fn load_ground(
    project: &Path,
    name: &str,
    scheme: &ohl_lidar::ClassScheme,
    progress: &Progress,
) -> Result<(Terrain, Option<crate::model::Survey>), String> {
    let session = ohl_session::Session::open(project).map_err(|e| e.to_string())?;
    progress.stage(READ_STORED, "", None);
    if let Some(kept) = session.surface_survey(name).map_err(|e| e.to_string())? {
        progress.check().map_err(|e| e.to_string())?;
        progress.stage(TRIANGULATING_KEPT, "", None);
        let (survey, ground) = crate::model::Survey::from_kept(name, kept, scheme)?;
        return Ok((ground, Some(survey)));
    }
    read_mesh(&session, name, progress).map(|t| (t, None))
}

/// The names of the project's terrain surfaces (TIN layers), sorted.
pub fn names(model: &Model) -> Vec<String> {
    session(model)
        .and_then(|s| s.surfaces().ok())
        .unwrap_or_default()
        .into_iter()
        .map(|s| s.name)
        .collect()
}

/// Where a stored surface comes from (its `source`: a file, "LiDAR
/// classes …"); none when the project has no such surface.
pub fn source_of(model: &Model, name: &str) -> Option<String> {
    session(model)?
        .surfaces()
        .ok()?
        .into_iter()
        .find(|s| s.name == name)
        .map(|s| s.source)
}

/// The project's session (editing, or kept read-only).
fn session(model: &Model) -> Option<&ohl_session::Session> {
    match &model.editing {
        Ok(e) => Some(&e.session),
        Err(_) => model.viewer_session.as_ref(),
    }
}

/// What a background job gives back.
enum Done {
    /// A surface read: the ground (`true`, with its survey points sorted
    /// when it keeps them) or one shown.
    Loaded(
        String,
        bool,
        Result<(Arc<Terrain>, Option<crate::model::Survey>), String>,
    ),
    /// The surface of the checks read.
    Check(String, Result<Arc<Terrain>, String>),
    /// Surfaces kept in the project.
    Stored(Result<Vec<String>, String>),
    /// A file written.
    Written(Result<String, String>),
}

/// A section of the window: a frame with a title and what it is for.
fn section(ui: &mut egui::Ui, title: &str, about: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(6.0);
    egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(title).size(16.0).strong());
            ui.label(egui::RichText::new(about).small().weak());
            ui.separator();
            add(ui);
        });
}

/// The page and section its **Terrain surfaces (TIN): user guide ↗** opens.
pub const HELP: (&str, &str) = ("user-guide/terrain-surfaces", "terrain-surfaces-tin");

/// Building a surface from the LiDAR ground classes.
#[derive(Debug, Clone)]
pub struct LidarBuild {
    /// Name of the new surface.
    pub name: String,
    /// Lowest point per square cell of this side, m.
    pub cell: f64,
    /// Longest triangle side, m (no ground across larger gaps).
    pub max_edge: f64,
    /// Only near the line (the corridor of the model), else the whole
    /// cloud.
    pub corridor: bool,
    /// The LiDAR classes the ground is built from (`None` until chosen:
    /// the classes with the ground role).
    pub classes: Option<std::collections::BTreeSet<u8>>,
}

impl Default for LidarBuild {
    fn default() -> Self {
        Self {
            name: "LiDAR ground".into(),
            cell: 1.0,
            max_edge: 50.0,
            corridor: true,
            classes: None,
        }
    }
}

/// A LiDAR class of the model: code, name, points (whole cloud when
/// known, else those loaded), whether it has the ground role.
pub type LidarClass = (u8, String, u64, bool);

/// Every LiDAR class of the model's point cloud, by code.
pub fn lidar_classes(model: &Model) -> Vec<LidarClass> {
    let mut counts: std::collections::BTreeMap<u8, u64> = Default::default();
    for (_, c) in &model.points {
        *counts.entry(*c).or_default() += 1;
    }
    for (c, n) in &model.class_counts {
        counts.insert(*c, *n);
    }
    counts
        .into_iter()
        .map(|(code, n)| {
            let def = model.scheme.class(code);
            (
                code,
                def.map_or_else(|| "unknown".to_owned(), |c| c.name.clone()),
                n,
                def.is_some_and(|c| c.roles.iter().any(|r| r == "ground")),
            )
        })
        .collect()
}

impl LidarBuild {
    /// The classes ticked: those chosen, else the ground classes there are.
    pub fn chosen(&self, classes: &[LidarClass]) -> std::collections::BTreeSet<u8> {
        self.classes
            .clone()
            .unwrap_or_else(|| classes.iter().filter(|c| c.3).map(|c| c.0).collect())
    }
}

/// A job in the background: what, since, its stage and progress (and
/// Stop), the answer.
struct Job {
    what: String,
    started: Instant,
    progress: Arc<Progress>,
    rx: Receiver<Done>,
}

/// The surface manager window.
#[derive(Default)]
pub struct SurfacesWindow {
    /// Open.
    pub open: bool,
    /// The surfaces of the project (read when opened and after changes).
    pub list: Vec<SurfaceInfo>,
    /// A rename being typed: surface, new name.
    rename: Option<(String, String)>,
    /// A deletion waiting for confirmation.
    confirm_delete: Option<String>,
    /// Background jobs.
    jobs: Vec<Job>,
    /// The last result.
    pub status: Option<(String, bool)>,
    /// Import: name (empty: the surface's own), format (empty: from the
    /// extension), options (`KEY=VALUE` lines).
    pub(crate) import_name: String,
    import_format: String,
    pub(crate) import_options: String,
    /// Build from LiDAR.
    pub lidar: LidarBuild,
    /// An import waiting for the worker's answer: what, since, its
    /// progress.
    importing: Option<(String, Instant, Arc<Progress>)>,
    /// A surface to read as the ground (made active by an import).
    pending_ground: Option<String>,
    /// Surfaces to read as shown ones (stored again by an import).
    pending_shown: Vec<String>,
}

impl SurfacesWindow {
    /// Opens the window (the list read again).
    pub fn show(&mut self, model: &Model) {
        self.open = true;
        self.refresh(model);
    }

    fn refresh(&mut self, model: &Model) {
        self.list = session(model)
            .and_then(|s| s.surfaces().ok())
            .unwrap_or_default();
    }

    /// Whether a job runs.
    pub fn busy(&self) -> bool {
        !self.jobs.is_empty() || self.importing.is_some()
    }

    fn spawn(
        &mut self,
        what: String,
        ctx: &egui::Context,
        f: impl FnOnce(&Progress) -> Done + Send + 'static,
    ) {
        let (tx, rx) = channel();
        let c = ctx.clone();
        let progress = Arc::new(Progress::default());
        let p = progress.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f(&p));
            c.request_repaint();
        });
        self.jobs.push(Job {
            what,
            started: Instant::now(),
            progress,
            rx,
        });
    }

    /// Loads surface `name` as the ground (`ground`) or as one shown.
    pub fn load(&mut self, model: &Model, name: &str, ground: bool, ctx: &egui::Context) {
        let file = model.sources.file.clone();
        let n = name.to_owned();
        let scheme = model.scheme.clone();
        self.spawn(format!("reading {name}"), ctx, move |p| {
            let r = if ground {
                load_ground(&file, &n, &scheme, p).map(|(t, s)| (Arc::new(t), s))
            } else {
                load_watched(&file, &n, p).map(|t| (Arc::new(t), None))
            };
            Done::Loaded(n.clone(), ground, r)
        });
    }

    /// Loads surface `name` for the checks.
    pub fn load_check(&mut self, model: &Model, name: &str, ctx: &egui::Context) {
        let file = model.sources.file.clone();
        let n = name.to_owned();
        self.spawn(format!("reading {name} for the checks"), ctx, move |p| {
            Done::Check(n.clone(), load_watched(&file, &n, p).map(Arc::new))
        });
    }

    /// The project's surface for the checks (an edit: with a server, it
    /// follows everyone).
    fn set_check(&mut self, model: &mut Model, name: Option<String>, ctx: &egui::Context) {
        let op = ohl_server::Op::SetSetting {
            key: CHECK_SETTING.into(),
            value: name.clone(),
        };
        match model.project_op("surface of the checks", op) {
            Ok(_) => {
                model.check_surface = name.clone();
                model.check_ground = None;
                model.revisions.ground = crate::revision::fresh();
                if let Some(n) = name {
                    self.load_check(model, &n, ctx);
                }
            }
            Err(e) => self.status = Some((e.to_string(), true)),
        }
    }

    /// Takes finished jobs: surfaces read go into the model (the views
    /// follow: returns true when the ground or the shown surfaces
    /// changed).
    pub fn poll(&mut self, model: &mut Model, plugins: &mut crate::plugins::Plugins) -> bool {
        let mut changed = false;
        if self.importing.is_some()
            && let Some(r) = plugins.surfaces_stored.take()
        {
            let (what, _, progress) = self.importing.take().expect("an import");
            match r {
                Ok((names, notes)) => self.stored_noting(model, Ok(names), &notes),
                Err(_) if progress.stopped() => {
                    self.status = Some((stopped(&what), false));
                }
                Err(e) => self.stored(model, Err(e)),
            }
        }
        let mut keep = Vec::new();
        for job in std::mem::take(&mut self.jobs) {
            let (what, t) = (job.what.as_str(), job.started);
            // A job stopped: its answer is not taken (a read) or nothing
            // was kept; said once it is over.
            if job.progress.stopped() {
                match job.rx.try_recv() {
                    Err(std::sync::mpsc::TryRecvError::Empty) => keep.push(job),
                    _ => self.status = Some((stopped(what), false)),
                }
                continue;
            }
            match job.rx.try_recv() {
                Ok(Done::Loaded(name, ground, r)) => match r {
                    Ok((terrain, survey)) => {
                        if ground {
                            if model.surface_settings.active.as_deref() == Some(name.as_str()) {
                                model.ground = Some(terrain);
                                model.ground_source = format!("surface {name}");
                                // Its survey points (O28 question 1); those
                                // of a surface left go with it (a survey
                                // file's stay).
                                if survey.is_some()
                                    || model.survey.as_ref().is_some_and(|s| s.kept.is_some())
                                {
                                    model.survey = survey.map(Arc::new);
                                }
                                model.revisions.ground = crate::revision::fresh();
                                changed = true;
                            }
                        } else if let Some(color) = model.surface_settings.shown.get(&name) {
                            model.other_surfaces.retain(|o| o.name != name);
                            model.other_surfaces.push(OtherSurface {
                                name: name.clone(),
                                terrain,
                                color: *color,
                            });
                            changed = true;
                        }
                        self.status = Some((format!("{name} read in {:.1?}", t.elapsed()), false));
                    }
                    Err(e) => self.status = Some((format!("{what}: {e}"), true)),
                },
                Ok(Done::Check(name, r)) => match r {
                    Ok(terrain) => {
                        if model.check_surface.as_deref() == Some(name.as_str()) {
                            model.check_ground = Some(terrain);
                            model.check_ground_failed = None;
                            model.revisions.ground = crate::revision::fresh();
                            changed = true;
                        }
                    }
                    Err(e) => self.status = Some((format!("{what}: {e}"), true)),
                },
                Ok(Done::Stored(r)) => self.stored(model, r),
                Ok(Done::Written(r)) => {
                    self.status = Some(match r {
                        Ok(t) => (t, false),
                        Err(e) => (e, true),
                    });
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => keep.push(job),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
            }
        }
        self.jobs = keep;
        changed
    }

    /// Surfaces kept: the list again; the first becomes the ground when
    /// there is none. One stored under the name of the ground or of one
    /// shown (this user's choice, remembered for the file: a project made
    /// again at the same place) is read in at once.
    fn stored(&mut self, model: &mut Model, r: Result<Vec<String>, String>) {
        self.stored_noting(model, r, &[]);
    }

    /// [`Self::stored`], with what the import warns about said under it.
    fn stored_noting(
        &mut self,
        model: &mut Model,
        r: Result<Vec<String>, String>,
        notes: &[String],
    ) {
        match r {
            Ok(names) => {
                let mut said = format!("kept in the project: {}", names.join(", "));
                for n in notes {
                    said.push_str("\n⚠ ");
                    said.push_str(n);
                }
                self.status = Some((said, false));
                // The model's session sees what another connection wrote.
                self.refresh(model);
                match model.surface_settings.active.clone() {
                    None => {
                        if let Some(first) = names.first() {
                            let mut s = model.surface_settings.clone();
                            s.active = Some(first.clone());
                            self.set(model, s);
                            self.pending_ground = Some(first.clone());
                        }
                    }
                    Some(active) if names.contains(&active) => {
                        self.pending_ground = Some(active);
                    }
                    Some(_) => {}
                }
                for n in &names {
                    if model.surface_settings.shown.contains_key(n) {
                        self.pending_shown.push(n.clone());
                    }
                }
            }
            Err(e) => self.status = Some((e, true)),
        }
    }

    /// A job shown as under way since `ago` at `progress`, whose answer
    /// never comes (the window's pictures and tests).
    #[cfg(test)]
    pub(crate) fn show_job(
        &mut self,
        what: &str,
        ago: std::time::Duration,
        progress: Arc<Progress>,
    ) {
        let (tx, rx) = channel();
        // Kept open: the job stays under way.
        std::mem::forget(tx);
        self.jobs.push(Job {
            what: what.to_owned(),
            started: Instant::now().checked_sub(ago).unwrap_or_else(Instant::now),
            progress,
            rx,
        });
    }

    /// This user's choice (remembered on this computer with the other
    /// view preferences, not in the project).
    fn set(&mut self, model: &mut Model, s: SurfaceSettings) {
        model.surface_settings = s;
    }
}

impl SurfacesWindow {
    /// The window. Returns true when the views must follow (the ground or
    /// the surfaces shown changed).
    /// `ground_shown`: whether the ground (the active surface) is drawn —
    /// its tick in the "shown" column.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        model: &mut Model,
        plugins: &mut crate::plugins::Plugins,
        ground_shown: &mut bool,
    ) -> bool {
        let mut changed = self.poll(model, plugins);
        if let Some(name) = self.pending_ground.take() {
            self.load(model, &name, true, ctx);
        }
        for name in std::mem::take(&mut self.pending_shown) {
            self.load(model, &name, false, ctx);
        }
        if !self.open {
            return changed;
        }
        if self.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let editable = model.can_edit();
        let joined = model.remote.is_some();
        let user = model
            .editing
            .as_ref()
            .map(|e| e.user.clone())
            .unwrap_or_default();
        let project = model.sources.file.clone();
        let is_project = ohl_core::files::is_project_file(&project);
        let mut open = self.open;
        let mut action: Option<Action> = None;
        egui::Window::new("Terrain surfaces (TIN)")
            .open(&mut open)
            .default_width(880.0)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(
                        "Triangulated surfaces kept in the project. The active one is the ground: \
                         drawn, used for clearances, profiles and placing structures. Others can be \
                         shown in their colour.",
                    )
                    .small()
                    .weak(),
                );
                crate::help::guide_button(ui, "Terrain surfaces (TIN)", HELP);
                if !is_project {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        "A line file keeps no surfaces: open a project (.ohl).",
                    );
                    return;
                }
                if let Err(why) = &editable {
                    crate::menu::error_label(ui, format!("read-only: {why}"));
                }
                let can_store = editable.is_ok() && !joined;
                let busy = self.busy();
                section(
                    ui,
                    "Available ground data",
                    "The surfaces kept in the project: the ground (drawn, used for clearances), \
                     those shown, the one the checks use",
                    |ui| {
                                    ui.label(format!(
                        "Checks use: {}",
                        model
                            .check_surface
                            .as_deref()
                            .map_or("each user's ground".to_owned(), |n| format!("surface {n}"))
                    ));
                    ui.label(format!(
                        "Ground now: {}",
                        if model.ground.is_none() {
                            "none".to_owned()
                        } else if model.ground_source.is_empty() {
                            "shown".to_owned()
                        } else {
                            model.ground_source.clone()
                        }
                    ));
                egui::Grid::new("surfaces")
                    .striped(true)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
                        for h in [
                            "ground", "shown", "checks", "name", "points", "triangles", "source",
                            "kept", "",
                        ] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        for s in &self.list {
                            let active = model.surface_settings.active.as_deref()
                                == Some(s.name.as_str());
                            if ui
                                .radio(active, "")
                                .on_hover_text("The ground: drawn and used by the checks")
                                .clicked()
                                && !active
                            {
                                action = Some(Action::Activate(s.name.clone()));
                            }
                            let mut shown = model.surface_settings.shown.contains_key(&s.name);
                            ui.horizontal(|ui| {
                                if active {
                                    // The ground: shown or hidden.
                                    if ui
                                        .checkbox(ground_shown, "")
                                        .on_hover_text("The ground: shown or hidden")
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                } else if ui
                                    .checkbox(&mut shown, "")
                                    .on_hover_text("Show it too, in its colour")
                                    .changed()
                                {
                                    action = Some(Action::Show(s.name.clone(), shown));
                                }
                                if let Some(c) = model.surface_settings.shown.get(&s.name) {
                                    // Applied on OK only: each change redraws the
                                    // whole surface.
                                    if let Some(col) = ohl_ui::color::confirmed_color_button(ui, *c) {
                                        action = Some(Action::Color(s.name.clone(), col));
                                    }
                                }
                            });
                            let checks = model.check_surface.as_deref() == Some(s.name.as_str());
                            if ui
                                .add_enabled(editable.is_ok(), egui::RadioButton::new(checks, ""))
                                .on_hover_text(
                                    "The surface the checks (clearances) use, for everyone; a \
                                     second click: each user's ground",
                                )
                                .clicked()
                            {
                                action = Some(Action::Check((!checks).then(|| s.name.clone())));
                            }
                            match &mut self.rename {
                                Some((n, new)) if *n == s.name => {
                                    let r = ui.text_edit_singleline(new);
                                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                        action = Some(Action::Rename(n.clone(), new.clone()));
                                    }
                                }
                                _ => {
                                    ui.label(&s.name);
                                }
                            }
                            ui.label(s.points.to_string());
                            ui.label(s.triangles.to_string());
                            ui.label(egui::RichText::new(&s.source).small());
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} ({})",
                                    s.time.get(..16).unwrap_or(&s.time),
                                    s.user
                                ))
                                .small(),
                            );
                            ui.horizontal(|ui| {
                                let local = editable.is_ok() && !joined;
                                if ui
                                    .add_enabled(local, egui::Button::new("Rename").small())
                                    .clicked()
                                {
                                    self.rename = Some((s.name.clone(), s.name.clone()));
                                }
                                if ui.small_button("Export…").clicked() {
                                    action = Some(Action::Export(s.name.clone()));
                                }
                                if ui
                                    .add_enabled(local, egui::Button::new("Delete").small())
                                    .clicked()
                                {
                                    self.confirm_delete = Some(s.name.clone());
                                }
                            });
                            ui.end_row();
                        }
                    });
                if self.list.is_empty() {
                    ui.label("No surface in the project yet.");
                }
                if model.ground.is_some() && model.surface_settings.active.is_none() {
                    ui.add_enabled_ui(can_store && !busy, |ui| {
                        if ui
                            .button("Keep the ground shown as a surface")
                            .on_hover_text(
                                "The ground built when the model opened (LiDAR or survey file), \
                                 kept in the project: the next opening reads it instead",
                            )
                            .clicked()
                        {
                            action = Some(Action::KeepGround);
                        }
                    });
                }
                    },
                );
                if joined {
                    ui.label(
                        egui::RichText::new(
                            "Joined on a server: surfaces are imported and built on the hosting \
                             computer.",
                        )
                        .small()
                        .weak(),
                    );
                }
                ui.add_enabled_ui(can_store && !busy, |ui| {
                    section(
                        ui,
                        "Import ground data",
                        "A surface from a file: LandXML, OBJ, survey points (CSV/XYZ, DXF, \
                         shapefile, KML/KMZ; triangulated), and the formats of terrain plugins",
                        |ui| {
                    ui.horizontal(|ui| {
                        ui.label("name");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.import_name)
                                .hint_text("its own")
                                .desired_width(140.0),
                        );
                        let formats = plugins
                            .formats
                            .as_ref()
                            .map(|f| f.surfaces.clone())
                            .unwrap_or_default();
                        egui::ComboBox::from_label("format")
                            .selected_text(if self.import_format.is_empty() {
                                "from the extension".to_owned()
                            } else {
                                self.import_format.clone()
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.import_format,
                                    String::new(),
                                    "from the extension",
                                );
                                for f in &formats {
                                    ui.selectable_value(
                                        &mut self.import_format,
                                        f.id.clone(),
                                        format!("{} (.{}) — {}", f.id, f.extension, f.origin),
                                    )
                                    .on_hover_text(&f.description);
                                }
                            });
                        ui.label("options");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.import_options)
                                .hint_text("max_edge=50")
                                .desired_width(120.0),
                        )
                        .on_hover_text(
                            "KEY=VALUE, separated by commas. Survey points: max_edge (longest \
                             triangle side, m), codes_only, codes_out, area, z_min, z_max (the \
                             filter); code_field (DXF: layer or block; shapefile: a .dbf column; \
                             KML: an ExtendedData field); points without a height: \
                             heights_from=<a surface of the project> or no_height=leave_out \
                             (else refused); zero_is_height=yes (a height of 0 is no height \
                             otherwise); crs=EPSG:<code>",
                        );
                        if ui
                            .button("Import…")
                            .on_hover_text(
                                "LandXML, OBJ, survey points (CSV/XYZ, DXF, shapefile, KML/KMZ; \
                                 triangulated) and the formats of terrain plugins (File › \
                                 Plugins › Plugin manager)",
                            )
                            .clicked()
                            && let Some(path) = rfd::FileDialog::new().pick_file()
                        {
                            action = Some(Action::Import(path));
                        }
                    });
                        },
                    );
                    section(
                        ui,
                        "Build from LiDAR",
                        "A surface from the point cloud: the lowest point of each cell of the \
                         classes ticked, triangulated",
                        |ui| {
                    if crate::cloud_counts::said_instead(ui, model) {
                        return;
                    }
                    let classes = lidar_classes(model);
                    let has_points = model.cloud.is_some() && !classes.is_empty();
                    ui.add_enabled_ui(has_points, |ui| {
                        if !has_points {
                            ui.label(
                                egui::RichText::new("The model has no LiDAR points.").weak(),
                            );
                        }
                        let mut chosen = self.lidar.chosen(&classes);
                        let before = chosen.clone();
                        ui.horizontal(|ui| {
                            ui.label("Classes the ground is built from:");
                            if ui
                                .small_button("Ground classes")
                                .on_hover_text("The classes with the ground role")
                                .clicked()
                            {
                                chosen = classes.iter().filter(|c| c.3).map(|c| c.0).collect();
                            }
                            if ui.small_button("All").clicked() {
                                chosen = classes.iter().map(|c| c.0).collect();
                            }
                            if ui.small_button("None").clicked() {
                                chosen.clear();
                            }
                        });
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("lidar-build-classes")
                                .min_scrolled_height(130.0)
                                .max_height(130.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for (code, name, n, _) in &classes {
                                        let mut on = chosen.contains(code);
                                        if ui
                                            .checkbox(&mut on, format!("{code} {name} ({n} points)"))
                                            .changed()
                                        {
                                            if on {
                                                chosen.insert(*code);
                                            } else {
                                                chosen.remove(code);
                                            }
                                        }
                                    }
                                });
                        });
                        if chosen != before {
                            self.lidar.classes = Some(chosen.clone());
                        }
                        ui.horizontal(|ui| {
                            ui.label("surface name");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.lidar.name)
                                    .desired_width(140.0),
                            )
                            .on_hover_text("The name the new surface is kept under");
                            ui.label("cell");
                            crate::style::field(ui,
                                egui::DragValue::new(&mut self.lidar.cell)
                                    .range(0.1..=50.0)
                                    .speed(0.1)
                                    .suffix(" m"),
                            )
                            .on_hover_text("The lowest point of each square cell is kept");
                            ui.label("longest side");
                            crate::style::field(ui,
                                egui::DragValue::new(&mut self.lidar.max_edge)
                                    .range(1.0..=10_000.0)
                                    .suffix(" m"),
                            )
                            .on_hover_text("No ground across larger gaps in the data");
                            ui.checkbox(&mut self.lidar.corridor, "near the line only");
                            if ui
                                .add_enabled(!chosen.is_empty(), egui::Button::new("Build"))
                                .on_disabled_hover_text("Tick the classes to build from")
                                .clicked()
                            {
                                self.lidar.classes = Some(chosen.clone());
                                action = Some(Action::Lidar);
                            }
                        });
                    });
                        },
                    );
                });
                for job in &self.jobs {
                    job_rows(ui, &job.what, job.started, &job.progress);
                }
                if let Some((what, t, progress)) = &self.importing {
                    job_rows(ui, what, *t, progress);
                }
                if let Some((t, error)) = &self.status {
                    if *error {
                        crate::menu::error_label(ui, t);
                    } else {
                        ui.label(t);
                    }
                }
            });
        self.open = open;
        if let Some(name) = self.confirm_delete.clone() {
            let mut answer = None;
            egui::Window::new("Delete the surface?")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(format!(
                        "Delete surface \"{name}\" from the project? This cannot be undone \
                         (export it first to keep a copy)."
                    ));
                    ui.horizontal(|ui| {
                        if ui.button("Delete").clicked() {
                            answer = Some(true);
                        }
                        if ui.button("Cancel").clicked() {
                            answer = Some(false);
                        }
                    });
                });
            if let Some(yes) = answer {
                self.confirm_delete = None;
                if yes {
                    action = Some(Action::Delete(name));
                }
            }
        }
        if let Some(a) = action {
            changed |= self.act(a, model, plugins, &user, &project, ctx);
        }
        changed
    }

    /// Does what the user chose (also from tests).
    pub(crate) fn act(
        &mut self,
        a: Action,
        model: &mut Model,
        plugins: &mut crate::plugins::Plugins,
        user: &str,
        project: &Path,
        ctx: &egui::Context,
    ) -> bool {
        match a {
            Action::Activate(name) => {
                let mut s = model.surface_settings.clone();
                s.shown.remove(&name);
                s.active = Some(name.clone());
                model.other_surfaces.retain(|o| o.name != name);
                self.set(model, s);
                self.load(model, &name, true, ctx);
                true
            }
            Action::Check(name) => {
                self.set_check(model, name, ctx);
                true
            }
            Action::Show(name, on) => {
                let mut s = model.surface_settings.clone();
                if on {
                    let color = COLORS[s.shown.len() % COLORS.len()];
                    s.shown.insert(name.clone(), color);
                    self.set(model, s);
                    self.load(model, &name, false, ctx);
                    false
                } else {
                    s.shown.remove(&name);
                    model.other_surfaces.retain(|o| o.name != name);
                    self.set(model, s);
                    true
                }
            }
            Action::Color(name, color) => {
                let mut s = model.surface_settings.clone();
                s.shown.insert(name.clone(), color);
                for o in &mut model.other_surfaces {
                    if o.name == name {
                        o.color = color;
                    }
                }
                self.set(model, s);
                true
            }
            Action::Rename(from, to) => {
                self.rename = None;
                let to = to.trim().to_owned();
                if to == from {
                    return false;
                }
                let r = session(model).ok_or("no project".to_owned()).and_then(|s| {
                    s.rename_surface(user, &from, &to)
                        .map_err(|e| e.to_string())
                });
                match r {
                    Ok(()) => {
                        let mut s = model.surface_settings.clone();
                        if s.active.as_deref() == Some(from.as_str()) {
                            s.active = Some(to.clone());
                            model.ground_source = format!("surface {to}");
                            // Its survey points follow the name.
                            if let Some(survey) = &mut model.survey
                                && let Some(kept) = &mut Arc::make_mut(survey).kept
                                && kept.0 == from
                            {
                                kept.0 = to.clone();
                            }
                        }
                        if let Some(c) = s.shown.remove(&from) {
                            s.shown.insert(to.clone(), c);
                        }
                        if model.check_surface.as_deref() == Some(from.as_str()) {
                            let op = ohl_server::Op::SetSetting {
                                key: CHECK_SETTING.into(),
                                value: Some(to.clone()),
                            };
                            if model.project_op("surface of the checks", op).is_ok() {
                                model.check_surface = Some(to.clone());
                            }
                        }
                        for o in &mut model.other_surfaces {
                            if o.name == from {
                                o.name = to.clone();
                            }
                        }
                        self.set(model, s);
                        self.status = Some((format!("{from} renamed {to}"), false));
                    }
                    Err(e) => self.status = Some((e, true)),
                }
                self.refresh(model);
                false
            }
            Action::Delete(name) => {
                let r = session(model)
                    .ok_or("no project".to_owned())
                    .and_then(|s| s.delete_surface(user, &name).map_err(|e| e.to_string()));
                let mut changed = false;
                match r {
                    Ok(()) => {
                        let mut s = model.surface_settings.clone();
                        if s.active.as_deref() == Some(name.as_str()) {
                            s.active = None;
                            model.ground = None;
                            model.ground_source.clear();
                            if model.survey.as_ref().is_some_and(|s| s.kept.is_some()) {
                                model.survey = None;
                            }
                            model.revisions.ground = crate::revision::fresh();
                            changed = true;
                        }
                        if s.shown.remove(&name).is_some() {
                            model.other_surfaces.retain(|o| o.name != name);
                            changed = true;
                        }
                        if model.check_surface.as_deref() == Some(name.as_str()) {
                            self.set_check(model, None, ctx);
                        }
                        self.set(model, s);
                        self.status = Some((format!("{name} deleted"), false));
                    }
                    Err(e) => self.status = Some((e, true)),
                }
                self.refresh(model);
                changed
            }
            Action::Export(name) => {
                if let Some(out) = rfd::FileDialog::new()
                    .add_filter("LandXML", &["xml"])
                    .add_filter("OBJ", &["obj"])
                    .set_file_name(format!("{name}.xml"))
                    .save_file()
                {
                    let file = project.to_owned();
                    self.spawn(format!("writing {name}"), ctx, move |p| {
                        Done::Written(export(&file, &name, &out, p))
                    });
                }
                false
            }
            Action::Import(path) => {
                let progress = Arc::new(Progress::default());
                let what = format!(
                    "importing {}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                );
                let options = match ohl_io::parse_options(&self.import_options) {
                    Ok(o) => o,
                    Err(e) => {
                        self.status = Some((e, true));
                        return false;
                    }
                };
                plugins.store_surfaces(crate::plugins::SurfaceImport {
                    path,
                    format: (!self.import_format.is_empty()).then(|| self.import_format.clone()),
                    options,
                    project: project.to_owned(),
                    user: user.to_owned(),
                    name: (!self.import_name.trim().is_empty())
                        .then(|| self.import_name.trim().to_owned()),
                    progress: progress.clone(),
                });
                self.importing = plugins.storing.then(|| (what, Instant::now(), progress));
                false
            }
            Action::Lidar => {
                let (Some(cloud), scheme) = (model.cloud.clone(), model.scheme.clone()) else {
                    return false;
                };
                // (Its classes are ticked among those counted.)
                if let Err(why) = crate::cloud_counts::known(model) {
                    self.status = Some((why, true));
                    return false;
                }
                let build = self.lidar.clone();
                let corridor = build
                    .corridor
                    .then(|| ohl_lidar::Corridor::along_spans(&model.line, model.sources.corridor));
                // The points to read, when known: those of the classes
                // chosen in the whole cloud (not near the line only).
                let total = (!build.corridor && !model.class_counts.is_empty()).then(|| {
                    let chosen = build.chosen(&lidar_classes(model));
                    model
                        .class_counts
                        .iter()
                        .filter(|(c, _)| chosen.contains(c))
                        .map(|(_, n)| *n)
                        .sum()
                });
                let (file, user) = (project.to_owned(), user.to_owned());
                self.spawn(format!("building {}", build.name), ctx, move |p| {
                    Done::Stored(build_from_lidar(
                        &cloud, &scheme, corridor, &build, total, &file, &user, p,
                    ))
                });
                false
            }
            Action::KeepGround => {
                let Some(g) = model.ground.clone() else {
                    return false;
                };
                // A ground built from LiDAR keeps saying so (the checks
                // name it, help review 2026-12-06, Q12).
                let source = if model.ground_source.is_empty() && model.ground_from_lidar {
                    crate::check_ground::lidar_source(
                        &model.scheme.codes_with_role("ground"),
                        LidarBuild::default().cell,
                        LidarBuild::default().max_edge,
                        true,
                    )
                } else if model.ground_source.is_empty() {
                    "the ground shown".to_owned()
                } else {
                    model.ground_source.clone()
                };
                let (file, user) = (project.to_owned(), user.to_owned());
                self.spawn("keeping the ground".into(), ctx, move |p| {
                    // (Refused where a piece of the ground could not be
                    // made: never kept without it.)
                    Done::Stored(crate::job::on_ground(|| {
                        p.keeping().map_err(|e| e.to_string()).and_then(|()| {
                            p.stage(STORING, "", None);
                            keep(&file, &user, "ground", &source, &g)
                        })
                    }))
                });
                false
            }
        }
    }
}

/// What a job stopped says.
fn stopped(what: &str) -> String {
    format!("{what}: stopped — nothing was kept, the project is as it was")
}

/// A time in words: "42 s", "3 min 05 s", "1 h 02 min".
fn took(d: std::time::Duration) -> String {
    let s = d.as_secs();
    if s < 60 {
        format!("{s} s")
    } else if s < 3600 {
        format!("{} min {:02} s", s / 60, s % 60)
    } else {
        format!("{} h {:02} min", s / 3600, s % 3600 / 60)
    }
}

/// A job's rows: what, its stage, a bar of the stage (its share where it
/// is measured), the time so far and left, and Stop while nothing is
/// kept yet.
pub(crate) fn job_rows(ui: &mut egui::Ui, what: &str, started: Instant, progress: &Progress) {
    let seen = progress.seen();
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(what).strong());
            ui.label(format!("— {}", seen.stage));
        });
        let bar = match seen.fraction() {
            Some(f) => egui::ProgressBar::new(f).show_percentage(),
            // Not animated: the window is drawn again every 100 ms
            // while a job runs (the time so far).
            None => egui::ProgressBar::new(0.0).text("this stage is not measured"),
        };
        ui.add(bar.desired_width(ui.available_width().min(420.0)));
        ui.horizontal(|ui| {
            let left = match (seen.fraction(), seen.left()) {
                (Some(_), Some(d)) => format!("about {} left in this stage", took(d)),
                (Some(_), None) => "estimating…".to_owned(),
                (None, _) if seen.done > 0 && !seen.unit.is_empty() => {
                    format!("{} {} so far — no estimate", seen.done, seen.unit)
                }
                (None, _) => "no estimate".to_owned(),
            };
            ui.label(format!("{} so far · {left}", took(started.elapsed())));
            if seen.stopping {
                ui.label(egui::RichText::new("stopping…").weak());
            } else if ui
                .add_enabled(seen.stoppable, egui::Button::new("Stop"))
                .on_hover_text("Stops it: nothing is kept, the project stays as it was")
                .on_disabled_hover_text(
                    "Storing in the project: no longer stopped (a surface is kept whole or \
                     not at all)",
                )
                .clicked()
            {
                progress.stop();
            }
        });
    });
}

/// A user's choice in the window.
pub(crate) enum Action {
    Activate(String),
    Check(Option<String>),
    Show(String, bool),
    Color(String, [u8; 3]),
    Rename(String, String),
    Delete(String),
    Export(String),
    Import(PathBuf),
    Lidar,
    KeepGround,
}

/// Writes a stored surface as LandXML or OBJ (by the extension).
fn export(project: &Path, name: &str, out: &Path, progress: &Progress) -> Result<String, String> {
    let t = load_watched(project, name, progress)?;
    progress.keeping().map_err(|e| e.to_string())?;
    progress.stage(format!("writing {}", out.display()), "", None);
    let text = match out.extension().and_then(|e| e.to_str()) {
        Some("obj") => ohl_terrain::formats::write_obj(name, &t),
        _ => ohl_terrain::formats::write_landxml(&[(name, &t)]),
    };
    std::fs::write(out, text).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(format!("{name} written to {}", out.display()))
}

/// Keeps a surface under a free name like `base`.
fn keep(
    project: &Path,
    user: &str,
    base: &str,
    source: &str,
    t: &Terrain,
) -> Result<Vec<String>, String> {
    let session = ohl_session::Session::open(project).map_err(|e| e.to_string())?;
    let taken: Vec<String> = session
        .surfaces()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|i| i.name)
        .collect();
    let name = ohl_io::surfaces::free_name(base, &taken);
    session
        .put_surface(user, &name, source, t.points(), t.triangles())
        .map_err(|e| e.to_string())?;
    session.checkpoint().map_err(|e| e.to_string())?;
    Ok(vec![name])
}

/// The ground classes of the point cloud (lowest point per cell),
/// triangulated, kept in the project. Exit clause: 10 minutes of decoding.
/// Its stages and the points read (of `total`, when known) said in
/// `progress`; stopped when asked, up to storing (nothing kept).
#[allow(clippy::too_many_arguments)]
fn build_from_lidar(
    cloud: &str,
    scheme: &ohl_lidar::ClassScheme,
    corridor: Option<ohl_lidar::Corridor>,
    build: &LidarBuild,
    total: Option<u64>,
    project: &Path,
    user: &str,
    progress: &Progress,
) -> Result<Vec<String>, String> {
    // A project's cloud or a COPC file: only the blocks (nodes) of the
    // classes chosen in the corridor are read.
    let source = ohl_pointcloud::open_source(cloud)?;
    let ground: Vec<u8> = match &build.classes {
        Some(c) => c.iter().copied().collect(),
        None => scheme.codes_with_role("ground"),
    };
    if ground.is_empty() {
        return Err("no LiDAR class chosen to build the ground from".into());
    }
    let cell = build.cell.max(0.1);
    let mut points = ohl_lidar::LowestPerCell::new(Some(cell));
    // Stop cancels the reading through the budget's token.
    let token = ohl_core::budget::CancelToken::new();
    let budget = ohl_core::budget::Budget::new()
        .time_limit(std::time::Duration::from_secs(600))
        .cancel_token(token.clone());
    progress.stage("reading the LiDAR points", "points", total);
    let mut read = 0u64;
    let visited = source.visit(
        corridor.as_ref(),
        Some(&ground),
        &budget,
        &mut |x, y, z, _| {
            points.add(x, y, z);
            read += 1;
            if read.is_multiple_of(1 << 16) {
                progress.set(read);
                if progress.stopped() {
                    token.cancel();
                }
            }
        },
    );
    progress.check().map_err(|e| e.to_string())?;
    visited.map_err(|e| e.to_string())?;
    progress.set(read);
    if points.points().len() < 3 {
        return Err(format!("fewer than three points of classes {ground:?}"));
    }
    progress.stage("triangulating the ground", "", None);
    let t = points
        .terrain(Some(build.max_edge))
        .map_err(|e| e.to_string())?;
    let source =
        crate::check_ground::lidar_source(&ground, cell, build.max_edge, corridor.is_some());
    progress.keeping().map_err(|e| e.to_string())?;
    progress.stage(STORING, "", None);
    keep(project, user, build.name.trim(), &source, &t)
}

#[cfg(test)]
mod several_surfaces_tests {
    use super::*;

    /// A second surface overlapping the ground (decided 2026-12-08): kept
    /// apart, its note said under the window, the ground and the surface
    /// of the checks unchanged.
    #[test]
    fn an_overlapping_surface_leaves_the_checks_ground() {
        let mut model = crate::tests::synthetic();
        model.surface_settings.active = Some("survey".into());
        model.check_surface = Some("survey".into());
        let mut w = SurfacesWindow::default();
        let note = "overlaps in plan the surface(s) \"survey\" — kept apart as a surface of \
                    its own"
            .to_owned();
        w.stored_noting(&mut model, Ok(vec!["excavation".into()]), &[note]);
        assert_eq!(model.surface_settings.active.as_deref(), Some("survey"));
        assert_eq!(model.check_surface.as_deref(), Some("survey"));
        let (said, bad) = w.status.clone().unwrap();
        assert!(!bad);
        assert!(said.contains("kept in the project: excavation"), "{said}");
        assert!(
            said.contains("kept apart as a surface of its own"),
            "{said}"
        );
        // Nothing read in as the ground: the active surface stays it.
        assert_eq!(w.pending_ground, None);
    }
}

#[cfg(test)]
mod timing_tests {
    use super::*;

    /// The time of the window's long jobs on a big project (by hand:
    /// `OHL_TIMING_PROJECT` a copy of a project with a point cloud,
    /// `OHL_TIMING_SURFACE` a big surface file; the copy is changed).
    #[test]
    #[ignore = "by hand, on a copy of a big project"]
    fn time_the_long_jobs() {
        let (Ok(project), Ok(file)) = (
            std::env::var("OHL_TIMING_PROJECT"),
            std::env::var("OHL_TIMING_SURFACE"),
        ) else {
            return;
        };
        let project = PathBuf::from(project);
        let s = ohl_session::Session::open(&project).unwrap();
        let user = s
            .users()
            .unwrap()
            .into_iter()
            .find(|(_, r)| *r >= ohl_session::Role::Designer)
            .map(|(u, _)| u)
            .expect("a designer");
        let line = s.line().clone();
        let mut r = ohl_io::Registry::with_builtin();
        let t = Instant::now();
        let progress = Progress::default();
        let stored = ohl_io::surfaces::import_into_watched(
            &mut r,
            Path::new(&file),
            None,
            &ohl_io::Options::default(),
            &s,
            &user,
            Some("timing import"),
            ohl_io::surfaces::WhenTaken::Rename,
            &progress,
        )
        .unwrap();
        println!("import stages: {:.2?}", progress.stages());
        println!(
            "import: {:.2?} ({} triangles)",
            t.elapsed(),
            stored[0].triangles
        );
        drop(s);
        let t = Instant::now();
        let progress = Progress::default();
        let got = load_watched(&project, &stored[0].name, &progress).unwrap();
        println!(
            "read: {:.2?} ({} triangles)",
            t.elapsed(),
            got.num_triangles()
        );
        println!("read stages: {:.2?}", progress.stages());
        let build = LidarBuild {
            name: "timing lidar".into(),
            ..LidarBuild::default()
        };
        let corridor = Some(ohl_lidar::Corridor::along_spans(&line, 100.0));
        let t = Instant::now();
        let progress = Progress::default();
        let kept = build_from_lidar(
            &project.to_string_lossy(),
            &ohl_lidar::ClassScheme::asprs(),
            corridor,
            &build,
            None,
            &project,
            &user,
            &progress,
        )
        .unwrap();
        println!("LiDAR ground: {:.2?} ({kept:?})", t.elapsed());
        println!("LiDAR stages: {:.2?}", progress.stages());
    }
}
