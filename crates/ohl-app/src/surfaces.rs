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
    /// The ground made from the LiDAR points was chosen, not only taken
    /// because no surface is ([`Self::lidar_chosen`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lidar: bool,
}

impl SurfaceSettings {
    /// Whether the ground of the LiDAR points is this user's choice. (Kept
    /// while a surface chosen after it is read: where that fails, it is the
    /// ground again.)
    pub fn lidar_chosen(&self) -> bool {
        self.lidar && self.active.is_none()
    }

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

/// The ground of a project opened or joined for the first time on this
/// computer: the surface of the checks, else the only one it keeps. Several,
/// and none for the checks: left open, and said
/// ([`crate::check_ground::not_chosen`]). Whether one was taken.
pub fn of_the_project(chosen: &mut SurfaceSettings, session: &ohl_session::Session) -> bool {
    let names: Vec<String> = (session.surfaces().unwrap_or_default().into_iter())
        .map(|s| s.name)
        .collect();
    let there = |n: &String| names.contains(n);
    if chosen.active.as_ref().is_some_and(there) {
        return false;
    }
    let only = || (names.len() == 1).then(|| names[0].clone());
    chosen.active = check_surface(session).filter(there).or_else(only);
    if let Some(n) = &chosen.active {
        chosen.shown.remove(n);
    }
    chosen.active.is_some()
}

/// What who hosts `model`'s project should know of the ground of those who
/// join, and whether there is something to do first: none where they get the
/// one shown here, or the LiDAR ground too.
pub fn for_who_joins(model: &Model) -> Option<(String, bool)> {
    let mut there = SurfaceSettings::default();
    let s = session(model)?;
    of_the_project(&mut there, s);
    let own = model.surface_settings.active.as_ref();
    let how = "Project › Terrain › Terrain surfaces (TIN)…";
    if let Some(p) = model.ground_source.strip_prefix("survey file ") {
        let name = std::path::Path::new(p).file_name().unwrap_or_default();
        let words = format!(
            "Your ground is the survey file {}, which is not in the project: who joins has \
             another ground, or none. To give it to them, import it first in {how}",
            name.to_string_lossy()
        );
        return Some((words, true));
    }
    let of_points = model.ground_of_points() && model.ground_from_lidar;
    let (own, give) = match own.filter(|_| !model.ground_source.is_empty()) {
        Some(n) if there.active.as_ref() == Some(n) => return None,
        Some(n) => (format!("\"{n}\""), format!("tick it in {how}")),
        None if of_points => (
            "the one made from the LiDAR points".to_owned(),
            format!(
                "keep it as a surface in {how} (Keep the ground shown as a surface) and tick it"
            ),
        ),
        None => return None,
    };
    let checks = there.active.is_some() && there.active == model.check_surface;
    match there.active {
        Some(n) => Some((
            format!(
                "Who joins sees the ground \"{n}\", {}; you see {own}.",
                if checks {
                    "the one the checks use for everybody"
                } else {
                    "the only surface the project keeps"
                }
            ),
            false,
        )),
        // (No surface: who joins has the LiDAR points' too.)
        None if names(model).is_empty() => None,
        None => Some((
            format!(
                "The project keeps several terrain surfaces: who joins is asked to choose the \
                 ground. To give everybody's checks yours, {own}, {give}, column \"checks\""
            ),
            true,
        )),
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
    /// The surface read, and what for; none: another job.
    of: Option<(String, For)>,
    started: Instant,
    progress: Arc<Progress>,
    rx: Receiver<Done>,
}

/// What a surface is read for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum For {
    /// The ground.
    Ground,
    /// Shown in its colour.
    Shown,
    /// The checks.
    Checks,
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
    /// The ground shown is being kept as a surface: it is the ground then,
    /// also where the LiDAR points' was chosen.
    keeping: bool,
    /// What the ground was looked at with last ([`Self::look_at_ground`]).
    looked: Option<(u64, bool, usize)>,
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

    /// Whether somebody chose the ground there is, for the views
    /// ([`Model::ground_not_chosen`]): looked up again only when the ground
    /// or the project's surfaces changed (every frame asks).
    pub fn look_at_ground(&mut self, model: &mut Model) {
        let chosen = crate::check_ground::chosen(model);
        let now = (model.revisions.ground, chosen, self.list.len());
        if self.looked != Some(now) {
            self.looked = Some(now);
            model.ground_not_chosen = crate::check_ground::not_chosen(model).is_some();
        }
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
            of: None,
            started: Instant::now(),
            progress,
            rx,
        });
    }

    /// The job begun last reads surface `name` for `what`. One under way
    /// for the same read it as it was before: its answer is not taken
    /// (2026-12-28: it could come last, and the older surface stayed).
    /// What needs the ground waits from now on, and what was computed on it
    /// is out of date.
    fn reads(&mut self, model: &mut Model, name: &str, what: For) {
        let of = Some((name.to_owned(), what));
        self.jobs.retain(|j| j.of != of);
        if let Some(j) = self.jobs.last_mut() {
            j.of = of;
        }
        if what != For::Shown {
            model.revisions.ground = crate::revision::fresh();
        }
        model.surface_read = self.waited_for(model);
    }

    /// The surface being read that what computes with the ground waits for:
    /// the one that is to be the ground, or the checks'.
    fn waited_for(&self, model: &Model) -> Option<String> {
        let read = |n: &Option<String>, what: For| {
            let of = Some((n.clone()?, what));
            (self.jobs.iter().any(|j| j.of == of)).then(|| n.clone())?
        };
        read(&model.surface_settings.active, For::Ground)
            .or_else(|| read(&model.check_surface, For::Checks))
    }

    /// Surface `name` was not read (`why`) for `what`, if still asked: the
    /// ground there is again the one chosen, never one under the name of
    /// another; of the surface kept anew, whose content before is no longer
    /// in the project, there is none. A surface of the checks not read is
    /// said with every result ([`crate::check_ground::unread`]).
    fn not_read(&mut self, model: &mut Model, name: &str, what: For, why: &str) -> bool {
        match what {
            For::Ground if model.surface_settings.active.as_deref() == Some(name) => {
                let there = (model.ground.as_ref())
                    .and_then(|_| model.ground_source.strip_prefix("surface "))
                    .map(str::to_owned);
                let gone = there.as_deref() == Some(name);
                model.surface_settings.active = there.filter(|_| !gone);
                if gone {
                    model.ground = None;
                    model.ground_source.clear();
                    if model.survey.as_ref().is_some_and(|s| s.kept.is_some()) {
                        model.survey = None;
                    }
                    model.revisions.ground = crate::revision::fresh();
                }
                gone
            }
            For::Checks if model.check_surface.as_deref() == Some(name) => {
                model.check_ground_failed = Some((name.to_owned(), why.to_owned()));
                model.revisions.ground = crate::revision::fresh();
                false
            }
            _ => false,
        }
    }

    /// Loads surface `name` as the ground (`ground`) or as one shown.
    pub fn load(&mut self, model: &mut Model, name: &str, ground: bool, ctx: &egui::Context) {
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
        self.reads(model, name, if ground { For::Ground } else { For::Shown });
    }

    /// Loads surface `name` for the checks.
    pub fn load_check(&mut self, model: &mut Model, name: &str, ctx: &egui::Context) {
        let file = model.sources.file.clone();
        let n = name.to_owned();
        self.spawn(format!("reading {name} for the checks"), ctx, move |p| {
            Done::Check(n.clone(), load_watched(&file, &n, p).map(Arc::new))
        });
        self.reads(model, name, For::Checks);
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
                    _ => {
                        self.status = Some((stopped(what), false));
                        if let Some((name, f)) = &job.of {
                            changed |= self.not_read(model, name, *f, "stopped");
                        }
                    }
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
                                model.surface_settings.lidar = false;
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
                    Err(e) => {
                        self.status = Some((format!("{what}: {e}"), true));
                        let f = if ground { For::Ground } else { For::Shown };
                        changed |= self.not_read(model, &name, f, &e);
                    }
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
                    Err(e) => {
                        self.status = Some((format!("{what}: {e}"), true));
                        self.not_read(model, &name, For::Checks, &e);
                    }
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
        model.surface_read = self.waited_for(model);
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
        // (The ground of the LiDAR points stays it where it was chosen.)
        let stays = !std::mem::take(&mut self.keeping) && model.surface_settings.lidar_chosen();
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
                // The checks' surface kept anew: read again.
                if model
                    .check_surface
                    .as_ref()
                    .is_some_and(|n| names.contains(n))
                {
                    model.check_ground = None;
                    model.check_ground_failed = None;
                }
                match model.surface_settings.active.clone() {
                    None if stays => {}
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
            of: None,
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
        // The checks' surface, chosen by somebody else or kept anew: read
        // now, what needs the ground waiting (2026-12-28: read by some of
        // the checks only, the others went without).
        if let Some(n) = model.check_surface.clone()
            && model.surface_settings.active.as_ref() != Some(&n)
            && model.check_ground.is_none()
            && (model.check_ground_failed.as_ref()).is_none_or(|f| f.0 != n)
            && model.surface_read.is_none()
        {
            self.load_check(model, &n, ctx);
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
        crate::menu::window("Terrain surfaces (TIN)")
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
                        } else if model.ground_from_lidar && model.ground_source.is_empty() {
                            "made from the LiDAR points".to_owned()
                        } else if model.ground_source.is_empty() {
                            "shown".to_owned()
                        } else {
                            model.ground_source.clone()
                        }
                    ));
                    if !crate::check_ground::chosen(model) && !self.list.is_empty() {
                        ui.colored_label(
                            ui.visuals().error_fg_color,
                            "Nobody chose it on this computer: choose one in the column \"ground\".",
                        );
                    }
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
                            // (Each button's row and column: for a screen reader.)
                            let round = egui::WidgetType::RadioButton;
                            if named(ui.radio(active, ""), round, active, &s.name, "the ground")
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
                                    let r = ui.checkbox(ground_shown, "");
                                    let tick = egui::WidgetType::Checkbox;
                                    if named(r, tick, *ground_shown, &s.name, "shown")
                                        .on_hover_text("The ground: shown or hidden")
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                } else {
                                    let r = ui.checkbox(&mut shown, "");
                                    let tick = egui::WidgetType::Checkbox;
                                    if named(r, tick, shown, &s.name, "shown")
                                        .on_hover_text("Show it too, in its colour")
                                        .changed()
                                    {
                                        action = Some(Action::Show(s.name.clone(), shown));
                                    }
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
                            let r = ui
                                .add_enabled(editable.is_ok(), egui::RadioButton::new(checks, ""));
                            if named(r, round, checks, &s.name, "for the checks")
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
                        if model.cloud.is_some() {
                            lidar_row(ui, model, self.list.is_empty(), ground_shown, &mut action, &mut changed);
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
                                egui::RichText::new(match model.clouds_unchosen() {
                                    [] => "The model has no LiDAR points.",
                                    _ => "No point cloud is chosen (Survey data › Point cloud).",
                                })
                                .weak(),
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
            crate::menu::window("Delete the surface?")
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
            // Made in the background ([`crate::lidar_edit::frame`], as where
            // the ground's surface is deleted).
            Action::LidarGround => {
                let of_points = model.ground_source.is_empty() && model.ground.is_some();
                let mut s = model.surface_settings.clone();
                (s.active, s.lidar) = (None, true);
                self.set(model, s);
                // (A surface being read for it is no longer asked for.)
                self.jobs
                    .retain(|j| !matches!(&j.of, Some((_, For::Ground))));
                self.pending_ground = None;
                model.surface_read = self.waited_for(model);
                if !of_points {
                    model.ground = None;
                    model.ground_source.clear();
                    if model.survey.as_ref().is_some_and(|s| s.kept.is_some()) {
                        model.survey = None;
                    }
                }
                model.revisions.ground = crate::revision::fresh();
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
                    let source = crate::check_ground::lidar_source(
                        &model.scheme.codes_with_role("ground"),
                        LidarBuild::default().cell,
                        LidarBuild::default().max_edge,
                        true,
                    );
                    source_without(source, model.points_missing())
                } else if model.ground_source.is_empty() {
                    "the ground shown".to_owned()
                } else {
                    model.ground_source.clone()
                };
                let (file, user) = (project.to_owned(), user.to_owned());
                self.keeping = true;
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

/// The last row of the table: the ground made from the LiDAR points, chosen
/// like a surface (2026-12-31: it was taken without a word, and nobody could
/// say that it is meant). `alone`: the project keeps no surface.
fn lidar_row(
    ui: &mut egui::Ui,
    model: &Model,
    alone: bool,
    ground_shown: &mut bool,
    action: &mut Option<Action>,
    changed: &mut bool,
) {
    const NAME: &str = "made from the LiDAR points";
    let is_it = model.ground_from_lidar && model.ground_source.is_empty();
    let chosen = model.surface_settings.lidar_chosen();
    let on = chosen || alone && is_it;
    let round = egui::WidgetType::RadioButton;
    // (Counted or not yet: only where the scheme names no ground class can
    // none be made for certain.)
    let can = !model.scheme.codes_with_role("ground").is_empty();
    let r = ui.add_enabled(can, egui::RadioButton::new(on, ""));
    if named(r, round, on, NAME, "the ground")
        .on_hover_text(
            "The ground: made anew from the points of the ground classes at every opening, not kept \
             in the project. Chosen here, no result says that no ground is chosen",
        )
        .on_disabled_hover_text("No class of the class scheme has the role ground")
        .clicked()
        && !chosen
    {
        *action = Some(Action::LidarGround);
    }
    if on {
        let r = ui.checkbox(ground_shown, "");
        let tick = egui::WidgetType::Checkbox;
        *changed |= named(r, tick, *ground_shown, NAME, "shown")
            .on_hover_text("The ground: shown or hidden")
            .changed();
    } else {
        ui.label("");
    }
    ui.label(egui::RichText::new("—").weak()).on_hover_text(
        "The checks' surface is one kept in the project, for everyone. To give the checks this \
         ground: choose it here, Keep the ground shown as a surface, and tick that one",
    );
    ui.label(egui::RichText::new(NAME).italics());
    ui.label("—");
    ui.label("—");
    ui.label(egui::RichText::new("the points of the ground classes, near the line").small());
    ui.label(egui::RichText::new("not kept: made at every opening").small());
    ui.label("");
}

/// A round button or tick of the table of surfaces with its name for a
/// screen reader: the surface of its row and `what` its column is.
fn named(
    r: egui::Response,
    kind: egui::WidgetType,
    on: bool,
    surface: &str,
    what: &str,
) -> egui::Response {
    let enabled = r.enabled();
    r.widget_info(|| egui::WidgetInfo::selected(kind, enabled, on, format!("{surface}: {what}")));
    r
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
    /// The ground made from the LiDAR points, on purpose.
    LidarGround,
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

/// The source of a surface built from LiDAR, with the names of the `files`
/// whose points are missing.
fn source_without(source: String, files: &[String]) -> String {
    let name = |f: &String| ohl_pointcloud::importing::names(std::slice::from_ref(f));
    let names: Vec<String> = files.iter().map(name).collect();
    ohl_lidar::source_without(source, &names)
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
    let source = ohl_pointcloud::of_spec::open_whole(cloud)?;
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
    let source = source_without(source, &ohl_pointcloud::of_spec::missing_of(cloud)?);
    progress.keeping().map_err(|e| e.to_string())?;
    progress.stage(STORING, "", None);
    keep(project, user, build.name.trim(), &source, &t)
}

/// The surface `name` built from every ground point of the project `file`
/// (tests).
#[cfg(test)]
pub(crate) fn build_whole(file: &Path, name: &str) -> Result<Vec<String>, String> {
    let build = LidarBuild {
        name: name.into(),
        ..LidarBuild::default()
    };
    let (cloud, scheme) = (file.display().to_string(), ohl_lidar::ClassScheme::asprs());
    let progress = Progress::default();
    build_from_lidar(
        &cloud, &scheme, None, &build, None, file, "tester", &progress,
    )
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
mod reading_tests {
    use super::*;
    use crate::revision::Uses;

    /// A project with the surfaces "A" at 100 m and "B" at 200 m over the
    /// same square, "A" the ground.
    fn project(name: &str) -> Model {
        let mut m = crate::tests::synthetic_project(name);
        keep(&m, "A", 100.0);
        keep(&m, "B", 200.0);
        m.surface_settings.active = Some("A".into());
        m.ground = Some(Arc::new(load(&m.sources.file, "A").unwrap()));
        m.ground_source = "surface A".into();
        m
    }

    fn keep(m: &Model, name: &str, z: f64) {
        let p = [[0.0, 0.0, z], [100.0, 0.0, z], [0.0, 100.0, z]];
        let s = ohl_session::Session::open(&m.sources.file).unwrap();
        s.put_surface("tester", name, "typed", &p, &[[0, 1, 2]])
            .unwrap();
    }

    /// Frames until nothing is read any more; `at` before each.
    fn read(w: &mut SurfacesWindow, m: &mut Model, at: impl Fn(&Model)) {
        let ctx = egui::Context::default();
        let from = Instant::now();
        while w.busy() {
            assert!(from.elapsed().as_secs() < 60);
            at(m);
            std::thread::sleep(std::time::Duration::from_millis(2));
            w.ui(&ctx, m, &mut Default::default(), &mut true);
        }
        assert_eq!(m.surface_read, None);
        assert_eq!(m.checks_wait(), None);
    }

    fn height(m: &Model) -> Option<f64> {
        m.ground_for_checks()?.height(10.0, 10.0)
    }

    /// Another surface is chosen, or the ground's kept anew: until it is
    /// read what needs the ground waits, and what was computed on the one
    /// before is out of date.
    #[test]
    fn the_surface_being_read_is_waited_for() {
        let mut m = project("surface-waits");
        let (mut w, ctx) = (SurfacesWindow::default(), egui::Context::default());
        assert_eq!(m.checks_wait(), None);
        let of = m.revision();
        let user = "tester".to_owned();
        let file = m.sources.file.clone();
        let choose = Action::Activate("B".into());
        w.act(choose, &mut m, &mut Default::default(), &user, &file, &ctx);
        let waits = |m: &Model| {
            let why = m.checks_wait().expect("waits");
            assert!(why.contains("\"B\" is still being read"), "{why}");
            assert_eq!(m.can_edit().unwrap_err(), why);
        };
        waits(&m);
        let out = of.changed(&m.revision(), Uses::LINE_GROUND);
        assert_eq!(out.as_deref(), Some("the ground"));
        read(&mut w, &mut m, waits);
        assert_eq!(height(&m), Some(200.0));
        // Kept anew under its name (an import).
        let of = m.revision();
        keep(&m, "B", 250.0);
        w.stored(&mut m, Ok(vec!["B".into()]));
        w.ui(&ctx, &mut m, &mut Default::default(), &mut true);
        assert!(m.checks_wait().is_some() || height(&m) == Some(250.0));
        assert!(of.changed(&m.revision(), Uses::LINE_GROUND).is_some());
        read(&mut w, &mut m, waits);
        assert_eq!(height(&m), Some(250.0));
    }

    /// Two reads of a surface kept anew meanwhile: the answer of the first
    /// is not taken, whenever it comes.
    #[test]
    fn an_older_read_does_not_replace_a_newer_one() {
        let mut m = project("surface-older");
        let (mut w, ctx) = (SurfacesWindow::default(), egui::Context::default());
        let (go, held) = channel::<()>();
        let old = m.ground.clone().unwrap();
        w.spawn("reading A".into(), &ctx, move |_| {
            let _ = held.recv();
            Done::Loaded("A".into(), true, Ok((old, None)))
        });
        w.reads(&mut m, "A", For::Ground);
        keep(&m, "A", 150.0);
        w.load(&mut m, "A", true, &ctx);
        go.send(()).unwrap();
        read(&mut w, &mut m, |m| assert!(m.checks_wait().is_some()));
        assert_eq!(height(&m), Some(150.0));
    }

    /// A surface chosen that cannot be read: the ground there stays the one
    /// chosen, under its own name; the ground's own kept anew and not read:
    /// no ground, never its content of before.
    #[test]
    fn a_surface_not_read_is_not_the_ground() {
        let mut m = project("surface-not-read");
        let (mut w, ctx) = (SurfacesWindow::default(), egui::Context::default());
        m.surface_settings.active = Some("gone".into());
        w.load(&mut m, "gone", true, &ctx);
        read(&mut w, &mut m, |m| assert!(m.checks_wait().is_some()));
        assert_eq!(m.surface_settings.active.as_deref(), Some("A"));
        assert_eq!(height(&m), Some(100.0));
        assert!(w.status.as_ref().unwrap().1);
        let s = ohl_session::Session::open(&m.sources.file).unwrap();
        s.delete_surface("tester", "A").unwrap();
        w.load(&mut m, "A", true, &ctx);
        read(&mut w, &mut m, |m| assert!(m.checks_wait().is_some()));
        assert_eq!(m.surface_settings.active, None);
        assert!(m.ground.is_none() && m.ground_source.is_empty());
    }

    /// The checks' surface chosen by somebody else, or kept anew, is read
    /// before anything runs; one that cannot be read is said.
    #[test]
    fn the_surface_of_the_checks_is_read_before_they_run() {
        let mut m = project("surface-of-checks");
        let (mut w, ctx) = (SurfacesWindow::default(), egui::Context::default());
        // (As a server's word sets it.)
        m.check_surface = Some("B".into());
        w.ui(&ctx, &mut m, &mut Default::default(), &mut true);
        read(&mut w, &mut m, |m| assert!(m.checks_wait().is_some()));
        assert_eq!(height(&m), Some(200.0));
        keep(&m, "B", 250.0);
        w.stored(&mut m, Ok(vec!["B".into()]));
        w.ui(&ctx, &mut m, &mut Default::default(), &mut true);
        read(&mut w, &mut m, |m| assert!(m.checks_wait().is_some()));
        assert_eq!(height(&m), Some(250.0));
        m.check_surface = Some("gone".into());
        m.check_ground = None;
        w.ui(&ctx, &mut m, &mut Default::default(), &mut true);
        read(&mut w, &mut m, |m| assert!(m.checks_wait().is_some()));
        assert!(crate::check_ground::unread(&m).is_some());
        // (Not read again and again.)
        w.ui(&ctx, &mut m, &mut Default::default(), &mut true);
        assert!(!w.busy());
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
