// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **File › Import › Height model…** (roadmap O50, first stage): a
//! national or regional height model kept in the project as one terrain
//! background ([`ohl_background::height`]), drawn shaded in the 3D view
//! ([`crate::height_view`], levels of detail by screen-space error) and as
//! a shaded relief under the plan view ([`ReliefCache`]), both from the
//! same stored tiles.
//!
//! A background only: never the ground, never read by a check (the
//! clearances keep reading the project's own ground). Its look (sun,
//! tint, exaggeration of the shading) is a display setting remembered on
//! this computer, never in the project: changing it imports nothing again.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use eframe::egui;
use ohl_background::corridor::Corridor;
use ohl_background::height::{self, Extent, HeightModel, HeightStore, Imported, Plan, Source};
use ohl_terrain::Progress;
use serde::{Deserialize, Serialize};

use crate::model::Model;
use crate::scene::Layer;

/// The manual's page and section of the import.
pub const HELP: (&str, &str) = ("user-guide/terrain-height-model", "import-a-height-model");
/// The manual's section of the look (sun, tint).
pub const LOOK_HELP: (&str, &str) = ("user-guide/terrain-height-model", "how-it-is-drawn");

/// Key among the backgrounds hidden: the height model in the plan view.
pub const PLAN_KEY: &str = "height:plan";
/// Key among the backgrounds hidden: the height model in the 3D view.
pub const VIEW3D_KEY: &str = "height:3d";

/// How the height model is drawn: a display setting of this computer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Relief {
    /// Where the sun stands, degrees clockwise from north.
    pub azimuth: f64,
    /// How high the sun stands, degrees above the horizon.
    pub altitude: f64,
    /// Coloured by height (else grey).
    pub tint: bool,
    /// Slopes steepened for the shading only (1: as they are).
    pub exaggeration: f64,
}

impl Default for Relief {
    fn default() -> Self {
        Self {
            azimuth: 315.0,
            altitude: 45.0,
            tint: true,
            exaggeration: 1.0,
        }
    }
}

fn relief_cell() -> &'static RwLock<Relief> {
    static CELL: std::sync::OnceLock<RwLock<Relief>> = std::sync::OnceLock::new();
    CELL.get_or_init(|| RwLock::new(Relief::default()))
}

/// Bumped when the look changes: the shaded tiles are made again.
static LOOK: AtomicU64 = AtomicU64::new(0);

/// The look now.
pub fn relief() -> Relief {
    *relief_cell().read().unwrap_or_else(|e| e.into_inner())
}

/// The look's version (bumped at each change).
pub fn look_version() -> u64 {
    LOOK.load(Ordering::Relaxed)
}

/// Sets the look (checked: altitude 5–90°, exaggeration 0.5–10).
pub fn set_relief(mut r: Relief) {
    r.azimuth = r.azimuth.rem_euclid(360.0);
    r.altitude = r.altitude.clamp(5.0, 90.0);
    r.exaggeration = r.exaggeration.clamp(0.5, 10.0);
    let mut cell = relief_cell().write().unwrap_or_else(|e| e.into_inner());
    if *cell != r {
        *cell = r;
        LOOK.fetch_add(1, Ordering::Relaxed);
    }
}

/// Saved with the window layout (this computer).
pub fn save(storage: &mut dyn eframe::Storage) {
    if let Ok(t) = serde_json::to_string(&relief()) {
        storage.set_string("height-relief", t);
    }
}

/// As saved.
pub fn load(storage: &dyn eframe::Storage) {
    if let Some(r) = storage
        .get_string("height-relief")
        .and_then(|t| serde_json::from_str::<Relief>(&t).ok())
    {
        set_relief(r);
    }
}

/// The colour of height `h` between `lo` and `hi`: green low, ochre, grey
/// rock, white high.
fn tint(h: f32, lo: f32, hi: f32) -> [f32; 3] {
    const STOPS: [(f32, [f32; 3]); 5] = [
        (0.0, [0.42, 0.58, 0.36]),
        (0.3, [0.62, 0.66, 0.42]),
        (0.55, [0.72, 0.62, 0.46]),
        (0.8, [0.66, 0.64, 0.62]),
        (1.0, [0.96, 0.96, 0.97]),
    ];
    let t = if hi > lo { (h - lo) / (hi - lo) } else { 0.5 }.clamp(0.0, 1.0);
    for w in STOPS.windows(2) {
        if t <= w[1].0 {
            let f = (t - w[0].0) / (w[1].0 - w[0].0);
            return std::array::from_fn(|k| w[0].1[k] + f * (w[1].1[k] - w[0].1[k]));
        }
    }
    STOPS[4].1
}

/// The shaded colours of a tile's samples ([`height::SIDE`]², row by row
/// from the north-west; `None`: no data), `spacing` m apart: the
/// hillshade of Horn's slope and aspect lit from `relief`'s sun, times the
/// height tint between `lo` and `hi` (the model's range). Horn's 3 × 3
/// stencil is the weighted mean (1, 2, 1) of three central differences;
/// at the tile's edges and next to gaps a difference is one-sided and a
/// row or column without data is left out of the mean, so a plane is
/// shaded the same up to its edges (no seam between tiles).
pub fn shade(h: &[f32], spacing: f64, relief: &Relief, lo: f32, hi: f32) -> Vec<Option<[u8; 3]>> {
    shade_grid(h, height::SIDE, spacing, relief, lo, hi)
}

/// [`shade`] of `n` samples a row.
pub fn shade_grid(
    h: &[f32],
    n: usize,
    spacing: f64,
    relief: &Relief,
    lo: f32,
    hi: f32,
) -> Vec<Option<[u8; 3]>> {
    let n = n as isize;
    let get = |i: isize, j: isize| -> Option<f32> {
        if i < 0 || j < 0 || i >= n || j >= n {
            return None;
        }
        let v = h[(j * n + i) as usize];
        (!v.is_nan()).then_some(v)
    };
    let s = spacing as f32;
    // The difference across sample (i, j) along (di, dj), per metre.
    let diff = |i: isize, j: isize, di: isize, dj: isize| -> Option<f32> {
        let c = get(i, j)?;
        match (get(i - di, j - dj), get(i + di, j + dj)) {
            (Some(a), Some(b)) => Some((b - a) / (2.0 * s)),
            (None, Some(b)) => Some((b - c) / s),
            (Some(a), None) => Some((c - a) / s),
            (None, None) => None,
        }
    };
    let mean = |v: [(f32, Option<f32>); 3]| -> f32 {
        let (mut sum, mut w) = (0.0, 0.0);
        for (k, d) in v {
            if let Some(d) = d {
                sum += k * d;
                w += k;
            }
        }
        if w > 0.0 { sum / w } else { 0.0 }
    };
    let zen = (90.0 - relief.altitude).to_radians();
    // The azimuth turned to the angle of the slope's aspect (from east,
    // anticlockwise).
    let az = (360.0 - relief.azimuth + 90.0)
        .rem_euclid(360.0)
        .to_radians();
    let ex = relief.exaggeration as f32;
    let mut out = Vec::with_capacity((n * n) as usize);
    for j in 0..n {
        for i in 0..n {
            let Some(v) = get(i, j) else {
                out.push(None);
                continue;
            };
            // Horn (1981): east and north gradients; rows go south, so
            // north is −j.
            let dzdx = mean([
                (1.0, diff(i, j - 1, 1, 0)),
                (2.0, diff(i, j, 1, 0)),
                (1.0, diff(i, j + 1, 1, 0)),
            ]);
            let dzdy = -mean([
                (1.0, diff(i - 1, j, 0, 1)),
                (2.0, diff(i, j, 0, 1)),
                (1.0, diff(i + 1, j, 0, 1)),
            ]);
            let (gx, gy) = (f64::from(dzdx * ex), f64::from(dzdy * ex));
            let slope = gx.hypot(gy).atan();
            let aspect = if gx == 0.0 && gy == 0.0 {
                0.0
            } else {
                (-gy).atan2(-gx)
            };
            let hs = (zen.cos() * slope.cos() + zen.sin() * slope.sin() * (az - aspect).cos())
                .max(0.0) as f32;
            let light = 0.30 + 0.70 * hs;
            let base = if relief.tint { tint(v, lo, hi) } else { GREY };
            out.push(Some(
                base.map(|c| (c * light * 255.0).round().clamp(0.0, 255.0) as u8),
            ));
        }
    }
    out
}

/// The colour of the relief not coloured by height.
const GREY: [f32; 3] = [0.85, 0.85, 0.85];

/// The project's line in plan: its alignments, and the spans of the
/// structures that stand beside none.
pub fn line_corridor(model: &Model) -> Corridor {
    let at = |p: &[f64; 3]| [p[0], p[1]];
    let views = model.alignment_views();
    let alignments = views
        .iter()
        .map(|a| a.alignment.iter().map(|p| at(&p.position)).collect())
        .collect();
    let structures = model.line.structures.iter();
    let structures: Vec<_> = structures
        .map(|s| (s.id.as_str(), at(&s.position)))
        .collect();
    let sections = model.line.sections.iter();
    let sections = sections.map(|s| s.points.iter().map(|p| p.structure.as_str()));
    Corridor::along(alignments, &structures, sections)
}

/// The EPSG code of a system given as `EPSG:<code>`.
fn epsg(spec: &str) -> Option<u16> {
    spec.trim()
        .to_ascii_lowercase()
        .strip_prefix("epsg:")?
        .trim()
        .parse()
        .ok()
}

/// What the import's files are, read in the background.
type Scanned = Result<Vec<Source>, String>;

/// File › Import › Height model…: the files, what is kept, the estimate,
/// the import running.
#[derive(Debug)]
pub struct ImportWindow {
    files: Vec<PathBuf>,
    /// Full detail within this distance of the line, km.
    near_km: f64,
    /// The finest level beyond it.
    far_level: u8,
    /// Nothing beyond this distance, km.
    far_km: f64,
    /// Kept everywhere the files reach (else within `far_km`).
    everywhere: bool,
    scanning: Option<std::sync::mpsc::Receiver<Scanned>>,
    sources: Option<Scanned>,
    plan: Option<(PlanKey, Result<Plan, String>)>,
    /// Its structures without an alignment beside them, in words.
    beside: Option<String>,
    job: Option<Job>,
    note: Option<(String, bool)>,
}

type PlanKey = (u64, u64, u8, u64, bool);

/// An import running.
#[derive(Debug)]
struct Job {
    started: Instant,
    progress: Arc<Progress>,
    done: std::sync::mpsc::Receiver<Result<Imported, String>>,
}

impl Default for ImportWindow {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            near_km: 2.0,
            far_level: 3,
            far_km: 50.0,
            everywhere: false,
            scanning: None,
            sources: None,
            plan: None,
            beside: None,
            job: None,
            note: None,
        }
    }
}

/// The height model's windows and what the views draw it from.
#[derive(Debug, Default)]
pub struct State {
    /// The import window, when open.
    pub import: Option<ImportWindow>,
    /// Remove asked: the confirmation shown.
    pub confirm_remove: bool,
}

/// Bytes in words.
pub(crate) fn bytes_words(b: u64) -> String {
    let b = b as f64;
    if b >= 1e9 {
        format!("{:.1} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.0} MB", b / 1e6)
    } else {
        format!("{:.0} kB", b / 1e3)
    }
}

/// A time in words.
fn time_words(d: Duration) -> String {
    let s = d.as_secs();
    if s < 60 {
        format!("{} s", s.max(1))
    } else if s < 3600 {
        format!("{} min", s.div_ceil(60))
    } else {
        format!("{} h {:02} min", s / 3600, s % 3600 / 60)
    }
}

impl ImportWindow {
    /// The window with `files` (folders or files) given: read when shown
    /// (the tests; the window's buttons add them otherwise).
    #[cfg(test)]
    pub(crate) fn with_files(files: Vec<PathBuf>) -> Self {
        Self {
            files,
            ..Self::default()
        }
    }

    fn scan(&mut self, ctx: &egui::Context) {
        let files = height::height_files(&self.files);
        let (send, recv) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = files
                .iter()
                .map(|f| height::scan(f))
                .collect::<Result<Vec<_>, _>>()
                .and_then(|v| {
                    if v.is_empty() {
                        Err("no height files (.tif, .tiff, .asc) among those given".into())
                    } else {
                        Ok(v)
                    }
                });
            let _ = send.send(r);
            ctx.request_repaint();
        });
        self.sources = None;
        self.plan = None;
        self.scanning = Some(recv);
    }

    fn extent(&self) -> Extent {
        Extent {
            near: self.near_km * 1000.0,
            far_level: self.far_level,
            far: if self.everywhere {
                f64::INFINITY
            } else {
                self.far_km * 1000.0
            },
        }
    }
}

/// The window; `true` when an import finished (the backgrounds are read
/// again).
pub fn window(ctx: &egui::Context, st: &mut State, model: &Model) -> bool {
    let Some(w) = &mut st.import else {
        return false;
    };
    if let Some(rx) = &w.scanning
        && let Ok(r) = rx.try_recv()
    {
        w.sources = Some(r);
        w.scanning = None;
    }
    if w.sources.is_none() && w.scanning.is_none() && !w.files.is_empty() {
        w.scan(ctx);
    }
    let mut finished = false;
    if let Some(job) = &w.job {
        match job.done.try_recv() {
            Ok(r) => {
                w.note = Some(match r {
                    Ok(i) => {
                        finished = true;
                        (
                            format!(
                                "Imported: {} tiles ({} at full detail), {} added, {} files \
                                 read in {}",
                                i.tiles.iter().sum::<usize>(),
                                i.tiles.first().copied().unwrap_or(0),
                                bytes_words(i.bytes),
                                i.files,
                                time_words(i.took)
                            ),
                            false,
                        )
                    }
                    Err(e) => (format!("Height model: {e}"), true),
                });
                w.job = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            Err(_) => w.job = None,
        }
    }
    let mut open = true;
    let mut run = false;
    let crs = model.line.crs.clone();
    crate::menu::window("Import a height model")
        .open(&mut open)
        .default_width(560.0)
        .show(ctx, |ui| {
            ui.label(
                "Height tiles (GeoTIFF, or ESRI ASCII grids), north-up, on one grid: kept in \
                 the project as one terrain background with levels of detail, drawn shaded in \
                 the 3D view and as a relief under the plan view. A background only: the \
                 clearances and every check keep reading the project's own ground.",
            );
            crate::help::guide_button(ui, "Import a height model", HELP);
            crate::remote::copy_only(ui, model);
            let running = w.job.is_some();
            ui.add_enabled_ui(!running, |ui| {
                ui.horizontal(|ui| {
                    let mut changed = false;
                    if ui.button("Add a folder…").clicked()
                        && let Some(d) = rfd::FileDialog::new().pick_folder()
                    {
                        w.files.push(d);
                        changed = true;
                    }
                    if ui.button("Add files…").clicked()
                        && let Some(fs) = rfd::FileDialog::new()
                            .add_filter("Heights", &["tif", "tiff", "asc"])
                            .pick_files()
                    {
                        w.files.extend(fs);
                        changed = true;
                    }
                    if !w.files.is_empty() && ui.button("Clear").clicked() {
                        w.files.clear();
                        w.sources = None;
                        w.plan = None;
                    }
                    if changed {
                        w.files.dedup();
                        w.scan(ctx);
                    }
                });
                for f in w.files.iter().take(4) {
                    ui.label(egui::RichText::new(f.display().to_string()).small());
                }
                if w.files.len() > 4 {
                    ui.label(egui::RichText::new(format!("… {} more", w.files.len() - 4)).small());
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Full detail within");
                    ui.add(
                        egui::DragValue::new(&mut w.near_km)
                            .range(0.0..=100.0)
                            .speed(0.1)
                            .suffix(" km"),
                    );
                    ui.label("of the line");
                });
                let spacing = match &w.sources {
                    Some(Ok(s)) => s[0].spacing,
                    _ => 0.0,
                };
                ui.horizontal(|ui| {
                    ui.label("Beyond: coarser, a height every");
                    egui::ComboBox::from_id_salt("height-far-level")
                        .selected_text(if spacing > 0.0 {
                            format!("{} m", spacing * f64::from(1u32 << w.far_level))
                        } else {
                            format!("{}× the files' spacing", 1u32 << w.far_level)
                        })
                        .show_ui(ui, |ui| {
                            for k in 1..=8u8 {
                                let t = if spacing > 0.0 {
                                    format!("{} m", spacing * f64::from(1u32 << k))
                                } else {
                                    format!("{}× the files' spacing", 1u32 << k)
                                };
                                ui.selectable_value(&mut w.far_level, k, t);
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut w.everywhere, "everywhere the files reach");
                    if !w.everywhere {
                        ui.label("else within");
                        ui.add(
                            egui::DragValue::new(&mut w.far_km)
                                .range(0.1..=1000.0)
                                .speed(0.5)
                                .suffix(" km"),
                        );
                        ui.label("of the line");
                    }
                });
            });
            ui.label(
                egui::RichText::new(format!(
                    "In the project's coordinate system ({}): files naming another EPSG system \
                     are refused; files naming none are taken to be in it.",
                    ohl_crs::describe(&crs)
                ))
                .small()
                .weak(),
            );
            ui.separator();
            // The estimate.
            if w.scanning.is_some() {
                ui.label("Reading the files' headers…");
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            let mut ready = false;
            match &w.sources {
                Some(Err(e)) => {
                    crate::menu::error_label(ui, e);
                }
                Some(Ok(sources)) => {
                    let ext = w.extent();
                    let key: PlanKey = (
                        ext.near.to_bits(),
                        ext.far.to_bits(),
                        ext.far_level,
                        model.line_version,
                        w.everywhere,
                    );
                    if w.plan.as_ref().is_none_or(|(k, _)| *k != key) {
                        let wrong = epsg(&crs).and_then(|p| {
                            sources
                                .iter()
                                .find_map(|s| s.epsg.filter(|c| *c != p).map(|c| (c, p)))
                        });
                        let plan = match wrong {
                            Some((c, p)) => Err(format!(
                                "the files are in EPSG:{c}, the project in EPSG:{p}: convert the \
                                 files first"
                            )),
                            None => {
                                let line = line_corridor(model);
                                w.beside = line.note();
                                height::plan(sources, &crs, &line.lines, ext)
                            }
                        };
                        w.plan = Some((key, plan));
                    }
                    match &w.plan {
                        Some((_, Ok(p))) => {
                            let (bytes, took) = p.estimate(sources);
                            ui.label(format!(
                                "{} files ({}), samples every {} m; {} of them read.",
                                sources.len(),
                                bytes_words(sources.iter().map(|s| s.bytes).sum()),
                                p.model.spacing,
                                p.read.len()
                            ));
                            ui.label(
                                egui::RichText::new(format!(
                                    "Estimate: about {} added to the project, about {} \
                                     ({} tiles, {} at full detail; measured rates)",
                                    bytes_words(bytes),
                                    time_words(took),
                                    p.tile_count(),
                                    p.tiles.first().map_or(0, Vec::len)
                                ))
                                .strong(),
                            );
                            if let Some(note) = &w.beside {
                                ui.label(egui::RichText::new(note).small().weak());
                            }
                            if model.line.structures.is_empty()
                                && model.alignment_views().is_empty()
                            {
                                ui.label(
                                    egui::RichText::new(
                                        "The project has no line yet: everything at full detail.",
                                    )
                                    .small()
                                    .weak(),
                                );
                            }
                            ready = p.tile_count() > 0;
                        }
                        Some((_, Err(e))) => {
                            crate::menu::error_label(ui, e);
                        }
                        None => {}
                    }
                }
                None => {}
            }
            if let Err(why) = project(model) {
                crate::menu::error_label(ui, &why);
                ready = false;
            }
            if model.backgrounds.height.is_some() {
                ui.label(
                    egui::RichText::new("The project's height model is replaced.")
                        .small()
                        .weak(),
                );
            }
            if let Some(job) = &w.job {
                crate::surfaces::job_rows(ui, "Height model", job.started, &job.progress);
            } else {
                run = ui
                    .add_enabled(ready, egui::Button::new("Run"))
                    .on_hover_text("Imports now; Stop keeps nothing")
                    .clicked();
            }
            if let Some((t, bad)) = &w.note {
                if *bad {
                    crate::menu::error_label(ui, t);
                } else {
                    ui.label(t);
                }
            }
        });
    if run
        && let (Some(Ok(sources)), Some((_, Ok(plan))), Ok(file)) =
            (&w.sources, &w.plan, project(model))
    {
        let (sources, plan) = (sources.clone(), plan.clone());
        let source = w
            .files
            .first()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let progress = Arc::new(Progress::default());
        let (send, recv) = std::sync::mpsc::channel();
        let p = progress.clone();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            #[cfg(test)]
            while HOLD.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(5));
            }
            let r = run_import(&file, &sources, &plan, &source, &p);
            let _ = send.send(r);
            ctx2.request_repaint();
        });
        w.note = None;
        w.job = Some(Job {
            started: Instant::now(),
            progress,
            done: recv,
        });
    }
    if !open && w.job.is_none() {
        st.import = None;
    }
    finished
}

/// Tests: an import started waits while this is set (Stop pressed
/// before it ends).
#[cfg(test)]
pub(crate) static HOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Runs an import into project `file`, said through `progress`.
pub fn run_import(
    file: &Path,
    sources: &[Source],
    plan: &Plan,
    source: &str,
    progress: &Progress,
) -> Result<Imported, String> {
    let stage = |name: &str, unit: &'static str, total: u64| {
        progress.stage(name.to_owned(), unit, (total > 0).then_some(total));
    };
    let done = |n: u64| progress.set(n);
    let stopped = || progress.stopped();
    let keeping = || progress.keeping().is_ok();
    let watch = height::Watch {
        stage: &stage,
        done: &done,
        stopped: &stopped,
        keeping: &keeping,
        threads: 0,
    };
    let mut store = HeightStore::open(file)?;
    let r = store.import(sources, plan, source, &watch);
    log::info!(
        "height model import: {}",
        match &r {
            Ok(i) => format!(
                "{} tiles, {} bytes, {} files, {:.1} s",
                i.tiles.iter().sum::<usize>(),
                i.bytes,
                i.files,
                i.took.as_secs_f64()
            ),
            Err(e) => e.clone(),
        }
    );
    r
}

/// The project file to import into, or why not.
fn project(model: &Model) -> Result<PathBuf, String> {
    model.can_edit()?;
    let file = model.sources.file.clone();
    if !ohl_core::files::is_project_file(&file) {
        return Err("a height model is kept in a project (.ohl)".into());
    }
    Ok(file)
}

/// File › Import's entry.
pub fn import_entry(ui: &mut egui::Ui, r: &mut crate::app::Ready) {
    if ui
        .button("Height model…")
        .on_hover_text(
            "A national or regional height model (GeoTIFF height tiles, ESRI ASCII grids) kept \
             in the project as a terrain background with levels of detail: shaded in the 3D \
             view, a relief under the plan view. Never the ground of the checks",
        )
        .clicked()
    {
        if r.height.import.is_none() {
            r.height.import = Some(ImportWindow::default());
        }
        ui.close();
    }
}

/// Project › Terrain › Backgrounds' rows: shown in each view, the look,
/// Remove.
pub fn menu_rows(ui: &mut egui::Ui, r: &mut crate::app::Ready) {
    let Some(m) = r.model.backgrounds.height.clone() else {
        ui.add_enabled(false, egui::Button::new("Height model: none"));
        return;
    };
    let mut on = r.visible.contains(&Layer::HeightModel);
    if ui
        .checkbox(
            &mut on,
            format!("Height model ({} m, {:.0}–{:.0} m)", m.spacing, m.lo, m.hi),
        )
        .changed()
    {
        if on {
            r.visible.insert(Layer::HeightModel);
        } else {
            r.visible.remove(&Layer::HeightModel);
        }
    }
    for (key, name) in [
        (VIEW3D_KEY, "   in the 3D view"),
        (PLAN_KEY, "   in the plan view"),
    ] {
        let mut shown = !r.model.hidden_backgrounds.contains(key);
        if ui.checkbox(&mut shown, name).changed() {
            if shown {
                r.model.hidden_backgrounds.remove(key);
            } else {
                r.model.hidden_backgrounds.insert(key.to_owned());
            }
        }
    }
    let mut look = relief();
    ui.horizontal(|ui| {
        ui.label("   Sun from");
        ui.add(
            egui::DragValue::new(&mut look.azimuth)
                .range(0.0..=360.0)
                .speed(1.0)
                .suffix("°"),
        )
        .on_hover_text("Clockwise from north (315°: the north-west, as maps are lit)");
        ui.label("at");
        ui.add(
            egui::DragValue::new(&mut look.altitude)
                .range(5.0..=90.0)
                .speed(0.5)
                .suffix("°"),
        );
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut look.tint, "   coloured by height");
        ui.label("slopes ×");
        ui.add(
            egui::DragValue::new(&mut look.exaggeration)
                .range(0.5..=10.0)
                .speed(0.05),
        )
        .on_hover_text(
            "Steepens the slopes for the shading only (1: as they are); the 3D view's \
             vertical exaggeration is its own",
        );
    });
    set_relief(look);
    ui.horizontal(|ui| {
        crate::help::guide_button(ui, "How it is drawn", LOOK_HELP);
        if ui
            .add_enabled(project(&r.model).is_ok(), egui::Button::new("Remove…"))
            .clicked()
        {
            r.height.confirm_remove = true;
        }
    });
}

/// Asks before removing the height model.
pub fn remove_window(ctx: &egui::Context, r: &mut crate::app::Ready) {
    if !r.height.confirm_remove {
        return;
    }
    let mut open = true;
    let mut go = false;
    crate::menu::window("Remove the height model")
        .open(&mut open)
        .collapsible(false)
        .show(ctx, |ui| {
            ui.label(
                "The height model's tiles are removed from the project (they can only be \
                 imported again). Nothing else changes: it was a background only.",
            );
            ui.horizontal(|ui| {
                go = ui.button("Remove").clicked();
                if ui.button("Cancel").clicked() {
                    r.height.confirm_remove = false;
                }
            });
        });
    if !open {
        r.height.confirm_remove = false;
    }
    if go {
        r.height.confirm_remove = false;
        let done = project(&r.model)
            .and_then(|f| HeightStore::open(&f))
            .and_then(|s| s.delete());
        match done {
            Ok(_) => {
                r.status = Some(("Height model removed".into(), false));
                crate::backgrounds::reload(r, None);
            }
            Err(e) => r.status = Some((format!("Height model not removed: {e}"), true)),
        }
    }
}

/// Plan tiles kept at most (shaded images).
const PLAN_KEPT: usize = 400;
/// Plan tiles put on the graphics card per frame at most.
const PLAN_UPLOADS: usize = 8;

type PlanTileKey = (u8, u32, u32);

/// A shaded tile made by the reader: its key, the look it was shaded in,
/// the image (`None`: not kept).
type Shaded = (PlanTileKey, u64, Option<egui::ColorImage>);

/// The reader's queue: the tiles wanted, nearest the view's level first
/// (made again each frame), those being read, and whether to stop.
#[derive(Default)]
struct ReliefQueue {
    asks: Vec<PlanTileKey>,
    taken: std::collections::HashSet<PlanTileKey>,
    quit: bool,
}

type ReliefShared = Arc<(std::sync::Mutex<ReliefQueue>, std::sync::Condvar)>;

/// The shaded relief under the plan view: per tile of the level the zoom
/// takes, read and shaded from the stored heights by a thread of its own
/// (the frame never waits: a tile not shaded yet is drawn by the coarser
/// ones under it) and kept (the least recently drawn dropped first); made
/// again when the look changes.
#[derive(Default)]
pub struct ReliefCache {
    file: PathBuf,
    look: u64,
    index: Option<height::TileIndex>,
    shared: Option<ReliefShared>,
    shaded: Option<std::sync::mpsc::Receiver<Shaded>>,
    /// Each tile shaded: its texture (`None`: not kept) and the frame it
    /// was last drawn in.
    textures: HashMap<PlanTileKey, (Option<egui::TextureHandle>, u64)>,
    frame: u64,
}

impl std::fmt::Debug for ReliefCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReliefCache")
            .field("tiles", &self.textures.len())
            .finish_non_exhaustive()
    }
}

impl Drop for ReliefCache {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A shaded tile as an image ([`height::SIDE`]² pixels, no data clear).
pub fn tile_image(t: &height::HeightTile, m: &HeightModel, look: &Relief) -> egui::ColorImage {
    let n = height::SIDE;
    let c = shade(&t.h, m.spacing_of(t.level), look, m.lo as f32, m.hi as f32);
    let px: Vec<egui::Color32> = c
        .iter()
        .map(|p| match p {
            Some(p) => egui::Color32::from_rgb(p[0], p[1], p[2]),
            None => egui::Color32::TRANSPARENT,
        })
        .collect();
    egui::ColorImage::new([n, n], px)
}

/// The relief's reader: takes the first tile asked, reads and shades it.
fn relief_reader(
    sh: &ReliefShared,
    send: &std::sync::mpsc::Sender<Shaded>,
    ctx: &egui::Context,
    file: &Path,
    m: &HeightModel,
) {
    let Ok(Some(store)) = HeightStore::read_only(file) else {
        return;
    };
    loop {
        let key = {
            let mut q = sh.0.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if q.quit {
                    return;
                }
                if !q.asks.is_empty() {
                    let k = q.asks.remove(0);
                    q.taken.insert(k);
                    break k;
                }
                q = sh.1.wait(q).unwrap_or_else(|e| e.into_inner());
            }
        };
        let look_v = look_version();
        let look = relief();
        let image = store
            .tile(key.0, key.1, key.2)
            .ok()
            .flatten()
            .map(|t| tile_image(&t, m, &look));
        if send.send((key, look_v, image)).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

impl ReliefCache {
    fn stop(&mut self) {
        if let Some(sh) = self.shared.take() {
            sh.0.lock().unwrap_or_else(|e| e.into_inner()).quit = true;
            sh.1.notify_all();
        }
        self.shaded = None;
    }

    /// Whether tiles of the last frame are still to be read, shaded or put
    /// on the graphics card.
    #[cfg(test)]
    pub(crate) fn waits(&self) -> bool {
        self.shared.as_ref().is_none_or(|sh| {
            let q = sh.0.lock().unwrap_or_else(|e| e.into_inner());
            !(q.asks.is_empty() && q.taken.is_empty())
        })
    }

    /// Nothing kept (the model changed).
    pub fn forget(&mut self) {
        self.stop();
        *self = Self::default();
    }

    /// Draws the relief under the plan. `to_screen` maps project
    /// coordinates; `scale`: pixels per metre; `view`: lowest and highest
    /// (x, y) shown.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        model: &Model,
        m: &HeightModel,
        view: ([f64; 2], [f64; 2]),
        to_screen: &dyn Fn([f64; 3]) -> egui::Pos2,
        scale: f64,
    ) {
        if self.file != model.sources.file || self.shared.is_none() {
            self.forget();
            self.file = model.sources.file.clone();
            self.index = HeightStore::read_only(&self.file)
                .ok()
                .flatten()
                .and_then(|s| s.index().ok());
            let shared: ReliefShared = Arc::default();
            let (send, recv) = std::sync::mpsc::channel();
            let (sh, ctx2, file, m2) = (shared.clone(), ctx.clone(), self.file.clone(), m.clone());
            std::thread::spawn(move || relief_reader(&sh, &send, &ctx2, &file, &m2));
            self.shared = Some(shared);
            self.shaded = Some(recv);
        }
        self.frame += 1;
        let look_now = look_version();
        if self.look != look_now {
            self.textures.clear();
            self.look = look_now;
        }
        // What the reader shaded.
        let mut uploads = 0;
        while uploads < PLAN_UPLOADS {
            let Some(Ok((key, l, image))) = self
                .shaded
                .as_ref()
                .map(std::sync::mpsc::Receiver::try_recv)
            else {
                break;
            };
            if let Some(sh) = &self.shared {
                sh.0.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .taken
                    .remove(&key);
            }
            if l != self.look {
                continue;
            }
            let tex = image.map(|i| {
                ctx.load_texture(
                    format!("relief-{}-{}-{}", key.0, key.1, key.2),
                    i,
                    egui::TextureOptions::LINEAR,
                )
            });
            self.textures.insert(key, (tex, self.frame));
            uploads += 1;
        }
        let Some(index) = self.index.take() else {
            return;
        };
        let want = m.level_for(1.0 / scale);
        let mut wanted: Vec<PlanTileKey> = Vec::new();
        // From the coarsest down to the zoom's level: a finer tile drawn
        // over a coarser one where it is kept (the corridor), the coarser
        // shown while the finer are shaded.
        for level in (want..m.levels).rev() {
            let s = m.spacing_of(level);
            let w = s * f64::from(height::CELLS);
            let (nx, ny) = m.tiles(level);
            let c0 = ((view.0[0] - m.x0) / w).floor().max(0.0) as i64;
            let c1 = (((view.1[0] - m.x0) / w).floor() as i64).min(i64::from(nx) - 1);
            let r0 = ((m.y0 - view.1[1]) / w).floor().max(0.0) as i64;
            let r1 = (((m.y0 - view.0[1]) / w).floor() as i64).min(i64::from(ny) - 1);
            for ty in r0..=r1 {
                for tx in c0..=c1 {
                    let key = (level, tx as u32, ty as u32);
                    if !index.contains_key(&key) {
                        continue;
                    }
                    let Some((tex, used)) = self.textures.get_mut(&key) else {
                        wanted.push(key);
                        continue;
                    };
                    *used = self.frame;
                    if let Some(t) = tex {
                        // Each pixel centred on its sample.
                        let (lo, hi) = m.tile_bounds(level, key.1, key.2);
                        let r = egui::Rect::from_two_pos(
                            to_screen([lo[0] - s / 2.0, lo[1] - s / 2.0, 0.0]),
                            to_screen([hi[0] + s / 2.0, hi[1] + s / 2.0, 0.0]),
                        );
                        let uv =
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                        painter.image(t.id(), r, uv, egui::Color32::WHITE);
                    }
                }
            }
        }
        self.index = Some(index);
        // The coarser first (they show at once), the zoom's level last.
        if let Some(sh) = &self.shared {
            let mut q = sh.0.lock().unwrap_or_else(|e| e.into_inner());
            let taken = std::mem::take(&mut q.taken);
            q.asks = wanted.into_iter().filter(|k| !taken.contains(k)).collect();
            q.taken = taken;
            sh.1.notify_all();
        }
        // Kept: the least recently drawn dropped first, never one drawn now.
        if self.textures.len() > PLAN_KEPT {
            let mut by_age: Vec<(u64, PlanTileKey)> = self
                .textures
                .iter()
                .filter(|(_, (_, used))| *used != self.frame)
                .map(|(k, (_, used))| (*used, *k))
                .collect();
            by_age.sort_unstable();
            let extra = self.textures.len() - PLAN_KEPT;
            for (_, k) in by_age.into_iter().take(extra) {
                self.textures.remove(&k);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plane z = a·x + b·y, lit from the sun: the Lambert cosine of its
    /// normal with the sun's direction (computed here from the vectors,
    /// apart from the code's slope-and-aspect form), at every sample —
    /// the edges and the samples next to a gap too.
    #[test]
    fn a_plane_is_shaded_by_the_suns_cosine_up_to_its_edges() {
        let n = height::SIDE;
        let (a, b, s) = (0.3f64, -0.45f64, 2.0f64);
        let mut h: Vec<f32> = (0..n * n)
            .map(|k| {
                let (i, j) = ((k % n) as f64, (k / n) as f64);
                // Rows go south: y = −j·s.
                (800.0 + a * i * s - b * j * s) as f32
            })
            .collect();
        h[100 * n + 100] = f32::NAN;
        for (az, alt) in [(315.0f64, 45.0f64), (120.0, 30.0), (200.0, 70.0)] {
            let look = Relief {
                azimuth: az,
                altitude: alt,
                tint: false,
                exaggeration: 1.0,
            };
            let c = shade(&h, s, &look, 0.0, 1.0);
            let norm = (a * a + b * b + 1.0).sqrt();
            let normal = [-a / norm, -b / norm, 1.0 / norm];
            let (az, alt) = (az.to_radians(), alt.to_radians());
            let sun = [az.sin() * alt.cos(), az.cos() * alt.cos(), alt.sin()];
            let cos = (normal[0] * sun[0] + normal[1] * sun[1] + normal[2] * sun[2]).max(0.0);
            let want = (0.85 * (0.30 + 0.70 * cos) * 255.0).round() as i32;
            assert!(c[100 * n + 100].is_none(), "no data stays clear");
            // The plan's tile image: the same colours, no data clear.
            let m = HeightModel {
                source: String::new(),
                crs: String::new(),
                x0: 0.0,
                y0: 0.0,
                spacing: s,
                cols: n as u32,
                rows: n as u32,
                levels: 1,
                near: 0.0,
                far_level: 0,
                far: 0.0,
                lo: 0.0,
                hi: 1.0,
            };
            let t = height::HeightTile {
                level: 0,
                tx: 0,
                ty: 0,
                dev: 0.0,
                h: h.clone(),
            };
            let image = tile_image(&t, &m, &look);
            assert_eq!(image.pixels[100 * n + 100], egui::Color32::TRANSPARENT);
            let p = c[37 * n].unwrap();
            assert_eq!(
                image.pixels[37 * n],
                egui::Color32::from_rgb(p[0], p[1], p[2])
            );
            for k in [
                0,
                n - 1,
                n * n - 1,
                37 * n,
                99 * n + 100,
                101 * n + 100,
                128 * n + 128,
            ] {
                let got = i32::from(c[k].unwrap()[0]);
                assert!(
                    (got - want).abs() <= 1,
                    "sample {k}: {got} vs {want} (sun {az}, {alt})"
                );
            }
        }
    }

    /// The tint runs from the lowest to the highest height; not ticked,
    /// one grey.
    #[test]
    fn the_tint_follows_the_height() {
        assert_ne!(tint(0.0, 0.0, 100.0), tint(100.0, 0.0, 100.0));
        assert_eq!(tint(100.0, 0.0, 100.0), [0.96, 0.96, 0.97]);
        let flat = vec![500.0f32; height::SIDE * height::SIDE];
        let look = Relief {
            tint: false,
            ..Relief::default()
        };
        let c = shade(&flat, 2.0, &look, 0.0, 1000.0);
        // Flat, the sun at 45°: 0.30 + 0.70 · sin 45°.
        let want = (0.85 * (0.30 + 0.70 * 45f32.to_radians().sin()) * 255.0).round() as u8;
        assert_eq!(c[0], Some([want; 3]));
    }

    /// The look is checked when set, and each change bumps its version.
    #[test]
    fn the_look_is_checked_and_versioned() {
        let v = look_version();
        set_relief(Relief {
            azimuth: -45.0,
            altitude: 0.0,
            tint: true,
            exaggeration: 100.0,
        });
        let r = relief();
        assert_eq!((r.azimuth, r.altitude, r.exaggeration), (315.0, 5.0, 10.0));
        assert!(look_version() > v);
        set_relief(Relief::default());
    }

    /// Writes the line of `OHL_BENCH_FILE` as polylines (JSON) to
    /// `OHL_HEIGHT_BENCH_LINE`, for the import measurement of
    /// `ohl-background` (its `import_measurement`).
    #[test]
    #[ignore = "measurement on a project of your own"]
    fn line_polylines_for_measurement() {
        let (Some(file), Some(out)) = (
            ohl_core::env::var_os("OHL_BENCH_FILE"),
            ohl_core::env::var_os("OHL_HEIGHT_BENCH_LINE"),
        ) else {
            return;
        };
        let m = crate::model::load(
            crate::model::Sources {
                file: file.into(),
                ..Default::default()
            },
            &|_| {},
        )
        .unwrap();
        let lines = line_corridor(&m).lines;
        std::fs::write(out, serde_json::to_string(&lines).unwrap()).unwrap();
        println!(
            "{} polylines, {} points",
            lines.len(),
            lines.iter().map(Vec::len).sum::<usize>()
        );
    }
}
