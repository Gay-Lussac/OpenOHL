// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! File › Import › LiDAR points and File › Export › LiDAR points: the windows
//! and the jobs they start in the background (a progress bar; the view
//! stays usable). An import goes into the project's point cloud (or a new
//! one) and the project is opened again to show it.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use eframe::egui;

use crate::model::Model;

/// The page and section the **Import LAS/LAZ: user guide ↗** opens.
pub const IMPORT_HELP: (&str, &str) = ("user-guide/lidar-points", "import-laslaz");
/// The page and section the **Export LAS/LAZ: user guide ↗** opens.
pub const EXPORT_HELP: (&str, &str) = ("user-guide/lidar-points", "export-laslaz");

/// The conversion line, on hover: what it does and its time.
const CONVERT_HELP: &str = "The files' coordinate system is read from them (the LAS 1.4 WKT \
     record, or the GeoTIFF keys of older files). A file in another system than the project's is \
     converted into the project's (decided 2026-12-08), the result saying from which to which \
     and the largest shift: exact to the millimetre within one datum, else through the systems' \
     Helmert parameters (said). Refused only where no conversion is defined. Heights in another \
     height system are refused: no transformation between two height systems is defined \
     offline. A file naming no system is taken as in the project's, and the result says so. \
     Converting adds about 1 µs a point.";

/// The Import LAS/LAZ window.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportDialog {
    /// Tiles chosen.
    pub files: Vec<PathBuf>,
    /// Point cloud of the project to add them to (existing or new).
    pub cloud: String,
    /// Coordinate system stored with a new cloud.
    pub crs: String,
    /// The coordinate-system picker, when opened ("Choose…"): its choice
    /// goes into `crs`.
    pub crs_picker: Option<crate::crs::Picker>,
    /// Chunk size of a new cloud, m.
    pub chunk: f64,
    /// Class scheme (`.ohlc`) stored with a new cloud.
    pub scheme: Option<PathBuf>,
    /// The class schemes the plugins in use ship: plugin, name, file.
    pub plugin_schemes: Vec<(String, String, PathBuf)>,

    /// The notes kept with the existing cloud chosen (its name, them):
    /// read again when another is chosen.
    pub cloud_notes: Option<(String, Vec<String>)>,
    /// Why it cannot start.
    pub error: Option<String>,
    /// Where the files overlap the points already in the cloud (O41 C5):
    /// add all (the default), skip duplicates or replace the area.
    pub overlap: ohl_pointcloud::overlap::Overlap,
    /// The overlap counted for these files and cloud (counted in the
    /// background when they are chosen).
    pub overlap_of: Option<(Vec<PathBuf>, String, Counting)>,
}

/// What the files chosen overlap of the cloud they go into.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OverlapFound {
    /// Files whose footprint holds stored points.
    pub files: usize,
    /// Their points (from their headers).
    pub new_points: u64,
    /// The stored points in the footprints, per class.
    pub stored: std::collections::BTreeMap<u8, u64>,
    /// The new points already stored exactly, per class.
    pub duplicates: std::collections::BTreeMap<u8, u64>,
}

/// A count running in the background, its answer once there.
#[derive(Debug, Clone, Default)]
pub struct Counting(std::sync::Arc<std::sync::OnceLock<Result<OverlapFound, String>>>);

impl PartialEq for Counting {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Counting {
    /// The answer, once counted.
    pub fn get(&self) -> Option<&Result<OverlapFound, String>> {
        self.0.get()
    }
}

/// Counts what `files` overlap of cloud `name` of project `file`: the
/// stored points in their footprints, and — reading only the files that
/// overlap — their points already stored exactly. The files' points
/// converted as the import converts them.
///
/// Cost: the headers, the blocks on the footprints' edges, and the
/// overlapping files read (~1 min per 10⁸ points); exit clause 2 h a file.
pub(crate) fn count_overlap(
    file: &Path,
    files: &[PathBuf],
    name: &str,
) -> Result<OverlapFound, String> {
    let store = ohl_pointcloud::Store::open(file).map_err(|e| e.to_string())?;
    let Ok(cloud) = store.cloud(Some(name)) else {
        return Ok(OverlapFound::default());
    };
    let session = ohl_session::Session::open(file)
        .ok()
        .filter(|s| s.has_line());
    let project =
        ohl_lidar::crs::ProjectCrs::of_line(session.as_ref().map(|s| s.line()), &cloud.crs);
    let checked = ohl_lidar::crs::check_tiles(files, &project)?;
    let conversion = checked.conversion(&project)?;
    let moved = conversion
        .as_ref()
        .map(|t| move |p: &mut [[f64; 3]]| t.points(p));
    let moved = moved.as_ref().map(|m| m as ohl_pointcloud::Move<'_>);
    let feet = ohl_pointcloud::overlap::footprints(files, moved).map_err(|e| e.to_string())?;
    let mut found = OverlapFound::default();
    let mut over = Vec::new();
    for (f, foot) in files.iter().zip(&feet) {
        let c = store
            .overlap(&cloud, std::slice::from_ref(foot))
            .map_err(|e| e.to_string())?;
        if c.total() > 0 {
            over.push(f.clone());
            found.files += 1;
            found.new_points += ohl_lidar::tile_info(f).map_or(0, |i| i.points);
        }
    }
    if over.is_empty() {
        return Ok(found);
    }
    found.stored = store
        .overlap(&cloud, &feet)
        .map_err(|e| e.to_string())?
        .per_class;
    let budget = ohl_core::budget::Budget::new().time_limit(std::time::Duration::from_secs(7200));
    found.duplicates = store
        .tile_duplicates(&cloud, &over, moved, &budget)
        .map_err(|e| e.to_string())?;
    Ok(found)
}

/// The overlap section of the import window: counted in the background
/// for the files and cloud chosen; the choice offered once some overlap.
fn overlap_ui(ui: &mut egui::Ui, d: &mut ImportDialog, file: &Path) {
    let key = (d.files.clone(), d.cloud.trim().to_owned());
    let stale = d
        .overlap_of
        .as_ref()
        .is_none_or(|(f, c, _)| (f, c) != (&key.0, &key.1));
    if stale {
        let counting = Counting::default();
        let slot = counting.0.clone();
        let (file, files, name) = (file.to_path_buf(), key.0.clone(), key.1.clone());
        std::thread::spawn(move || {
            let _ = slot.set(count_overlap(&file, &files, &name));
        });
        d.overlap_of = Some((key.0, key.1, counting));
    }
    let Some((_, _, counting)) = &d.overlap_of else {
        return;
    };
    let Some(answer) = counting.get() else {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(
                egui::RichText::new("counting the points the files overlap…")
                    .small()
                    .weak(),
            );
        });
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(200));
        return;
    };
    let f = match answer {
        Ok(f) => f.clone(),
        Err(e) => {
            crate::menu::error_label(ui, format!("the overlap was not counted: {e}"));
            return;
        }
    };
    let stored: u64 = f.stored.values().sum();
    if stored == 0 {
        ui.label(
            egui::RichText::new("The files overlap no point of this cloud.")
                .small()
                .weak(),
        );
        d.overlap = ohl_pointcloud::overlap::Overlap::AddAll;
        return;
    }
    let words = |m: &std::collections::BTreeMap<u8, u64>| {
        m.iter()
            .map(|(c, n)| format!("class {c}: {n}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let dups: u64 = f.duplicates.values().sum();
    crate::menu::message(
        ui,
        format!(
            "Overlap: {} of the files ({} points) lie over {stored} points of this cloud ({}); {dups} of their points are already stored exactly{}.",
            f.files,
            f.new_points,
            words(&f.stored),
            if dups > 0 {
                format!(" ({})", words(&f.duplicates))
            } else {
                String::new()
            }
        ),
        Some(ui.visuals().warn_fg_color),
    );
    ui.horizontal(|ui| {
        use ohl_pointcloud::overlap::Overlap;
        ui.radio_value(&mut d.overlap, Overlap::AddAll, Overlap::AddAll.name())
            .on_hover_text("every point added: where the files overlap, both sets of points stay (overlapping flight strips are real data)");
        ui.radio_value(&mut d.overlap, Overlap::SkipDuplicates, Overlap::SkipDuplicates.name())
            .on_hover_text(format!("a point already stored exactly (coordinates and class) is not added: {dups} points; the stored one, the first imported, kept"));
        ui.radio_value(&mut d.overlap, Overlap::Replace, Overlap::Replace.name())
            .on_hover_text(format!("the {stored} stored points in the files' footprints are withheld first (kept in the project, restorable: Edit LiDAR points › restore withheld), then every point added. NOT ON THE SAFE SIDE where a file does not cover its rectangle: the old points there go from every check (each check says how many withheld points it left out); safe for files covering their rectangles"));
    });
}
#[derive(Debug, Clone, PartialEq)]
pub struct ExportDialog {
    /// Only the classes shown (else every class).
    pub only_shown: bool,
    /// Only around the line: its structures' area grown by `margin` (else
    /// the whole survey).
    pub around_line: bool,
    /// Margin around the line, m.
    pub margin: f64,
    /// Write the class scheme next to it (`.ohlc`).
    pub scheme: bool,
    /// Why it cannot start.
    pub error: Option<String>,
}

impl Default for ExportDialog {
    fn default() -> Self {
        Self {
            only_shown: false,
            around_line: false,
            margin: 100.0,
            scheme: true,
            error: None,
        }
    }
}

/// A message of a job.
enum Msg {
    Progress(String, f32),
    Done(Result<String, String>),
}

/// An import or export running in the background.
pub struct Job {
    /// What it does.
    pub title: String,
    rx: Receiver<Msg>,
    /// Latest progress: text, fraction done.
    pub progress: (String, f32),
    /// Finished: its report or error.
    pub done: Option<Result<String, String>>,
    /// What it imported is read again into the views when it succeeded
    /// (an import; decided 2026-11-14: no longer the whole project opened
    /// again).
    pub refresh: bool,
    /// The reading again was begun.
    pub taken: bool,
}

impl std::fmt::Debug for Job {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Job").field("title", &self.title).finish()
    }
}

impl Job {
    /// Runs `work` in the background, reporting its progress.
    pub(crate) fn start(
        title: String,
        refresh: bool,
        ctx: &egui::Context,
        work: impl FnOnce(&dyn Fn(String, f32)) -> Result<String, String> + Send + 'static,
    ) -> Self {
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let report = |text: String, f: f32| {
                let _ = tx.send(Msg::Progress(text, f));
                ctx.request_repaint();
            };
            // (Refused where a piece of the ground could not be made: the
            // drawings' export reads the ground.)
            let result = crate::job::on_ground(|| work(&report));
            let _ = tx.send(Msg::Done(result));
            ctx.request_repaint();
        });
        Self {
            title,
            rx,
            progress: (String::new(), 0.0),
            done: None,
            refresh,
            taken: false,
        }
    }

    /// Takes the messages since the last frame.
    pub fn poll(&mut self) {
        loop {
            match self.rx.try_recv() {
                Ok(Msg::Progress(t, f)) => self.progress = (t, f),
                Ok(Msg::Done(r)) => self.done = Some(r),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    if self.done.is_none() {
                        self.done = Some(Err("the job stopped".into()));
                    }
                    break;
                }
            }
        }
    }
}

/// The project file and point clouds of a model (`Err`: why there is no
/// project to import into).
fn project_of(model: &Model) -> Result<(PathBuf, Vec<String>), String> {
    // (Also where files of another import are missing: they may be imported
    // here.)
    model.may_write()?;
    model.edits_wait().map_or(Ok(()), Err)?;
    if model.remote.is_some() {
        return Err(
            "joined on a server: point clouds are imported on the hosting computer, into the \
             project itself; this copy is replaced at the next join"
                .into(),
        );
    }
    let file = model.sources.file.clone();
    if !ohl_core::files::is_project_file(&file) {
        return Err("point clouds are imported into a project (.ohl)".into());
    }
    let clouds = ohl_pointcloud::Store::open(&file)
        .and_then(|s| s.clouds())
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|c| c.name)
        .collect();
    Ok((file, clouds))
}

impl ImportDialog {
    /// The window for `model`'s project.
    pub fn new(model: &Model) -> Self {
        let clouds = project_of(model).map(|p| p.1).unwrap_or_default();
        Self {
            files: Vec::new(),
            cloud: clouds.first().cloned().unwrap_or_else(|| "lidar".into()),
            crs: model.line.crs.clone(),
            crs_picker: None,
            chunk: ohl_pointcloud::DEFAULT_CHUNK,
            // The class scheme this user uses (Class colours), if a file.
            scheme: model
                .sources
                .class_scheme
                .clone()
                .filter(|p| !p.as_os_str().is_empty()),
            plugin_schemes: Vec::new(),
            cloud_notes: None,
            error: project_of(model).err(),
            overlap: ohl_pointcloud::overlap::Overlap::AddAll,
            overlap_of: None,
        }
    }

    /// The window; `Some(job)` once started.
    pub fn ui(&mut self, ctx: &egui::Context, model: &Model, open: &mut bool) -> Option<Job> {
        let mut job = None;
        let project = project_of(model);
        crate::menu::window("Import LAS/LAZ")
            .open(open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                crate::help::guide_button(ui, "Import LAS/LAZ", IMPORT_HELP);
                let (file, clouds) = match &project {
                    Ok(p) => p.clone(),
                    Err(e) => {
                        crate::menu::error_label(ui, e);
                        return;
                    }
                };
                ui.horizontal(|ui| {
                    if ui.button("Choose files…").clicked()
                        && let Some(f) = rfd::FileDialog::new()
                            .add_filter("LAS / LAZ", &["las", "laz"])
                            .pick_files()
                    {
                        self.files = f;
                    }
                    if ui.button("Choose a folder…").clicked()
                        && let Some(d) = rfd::FileDialog::new().pick_folder()
                    {
                        match ohl_lidar::tiles_in(&d) {
                            Ok(t) => self.files = t,
                            Err(e) => self.error = Some(e.to_string()),
                        }
                    }
                });
                ui.label(match self.files.len() {
                    0 => "no file chosen".to_owned(),
                    1 => self.files[0].display().to_string(),
                    n => format!("{n} files in {}", self.files[0].parent().unwrap_or(Path::new("")).display()),
                });
                ui.separator();
                let new = !clouds.contains(&self.cloud);
                egui::Grid::new("import-las").show(ui, |ui| {
                    ui.label("Into the point cloud");
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("import-cloud")
                            .selected_text(&self.cloud)
                            .show_ui(ui, |ui| {
                                for c in &clouds {
                                    ui.selectable_value(&mut self.cloud, c.clone(), c);
                                }
                            });
                        ui.add(egui::TextEdit::singleline(&mut self.cloud).desired_width(120.0))
                            .on_hover_text("A name not in the list makes a new point cloud");
                    });
                    ui.end_row();
                    if new {
                        ui.label("Coordinate system");
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut self.crs).desired_width(180.0));
                            let open = self.crs_picker.is_some();
                            if ui
                                .selectable_label(open, "Choose…")
                                .on_hover_text("Search the coordinate systems: code, name, area or unit")
                                .clicked()
                            {
                                self.crs_picker = (!open).then(|| crate::crs::Picker::new(&self.crs));
                            }
                        });
                        ui.end_row();
                        ui.label("Chunk size, m");
                        crate::style::field(ui, egui::DragValue::new(&mut self.chunk).range(8.0..=1024.0))
                            .on_hover_text("64 m: four chunks per 256 m tile of the grid");
                        ui.end_row();
                        ui.label("Class scheme (.ohlc)");
                        ui.horizontal(|ui| {
                            ui.label(self.scheme.as_ref().map_or("ASPRS (default)".into(), |p| {
                                p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned())
                            }));
                            if ui.small_button("Choose…").clicked() {
                                self.scheme = rfd::FileDialog::new()
                                    .add_filter("Class scheme", &[ohl_lidar::classes::CLASS_FILE_EXTENSION])
                                    .pick_file();
                            }
                            if !self.plugin_schemes.is_empty() {
                                ui.menu_button("From a plugin", |ui| {
                                    for (plugin, name, p) in &self.plugin_schemes {
                                        if ui
                                            .button(format!("{plugin}: {name}"))
                                            .on_hover_text(p.display().to_string())
                                            .clicked()
                                        {
                                            self.scheme = Some(p.clone());
                                            ui.close();
                                        }
                                    }
                                });
                            }
                        });
                        ui.end_row();
                    }
                });
                if new && let Some(p) = self.crs_picker.as_mut() {
                    let before = p.spec.clone();
                    p.ui(ui, "import-las-crs");
                    if !p.spec.is_empty() && p.spec != before {
                        self.crs = p.spec.clone();
                    }
                }
                ui.label(
                    egui::RichText::new(
                        "Files in another coordinate system are converted into the project's.",
                    )
                    .small(),
                )
                .on_hover_text(CONVERT_HELP);
                ui.label(
                    egui::RichText::new(if new {
                        "A new point cloud of the project."
                    } else {
                        "The points are added to this point cloud (blocks already there are merged)."
                    })
                    .small()
                    .weak(),
                );
                // What earlier imports into this cloud warned about.
                if !new {
                    if self.cloud_notes.as_ref().is_none_or(|(n, _)| *n != self.cloud) {
                        let notes = ohl_pointcloud::Store::open(&file)
                            .and_then(|s| s.cloud(Some(&self.cloud)).and_then(|c| s.notes(&c)))
                            .unwrap_or_default();
                        self.cloud_notes = Some((self.cloud.clone(), notes));
                    }
                    if let Some((_, notes)) = &self.cloud_notes {
                        for n in notes {
                            ui.colored_label(
                                crate::check_help::note_colour(ui, n),
                                egui::RichText::new(format!("⚠ {n}")).small(),
                            );
                        }
                    }
                }
                if !new && !self.files.is_empty() {
                    overlap_ui(ui, self, &file);
                } else {
                    self.overlap = ohl_pointcloud::overlap::Overlap::AddAll;
                }
                if let Some(e) = &self.error {
                    crate::menu::error_label(ui, e);
                }
                if ui
                    .add_enabled(!self.files.is_empty() && !self.cloud.trim().is_empty(), egui::Button::new("Import"))
                    .clicked()
                {
                    // A class scheme that cannot be used never stops the
                    // import: the standard classes then, said when done.
                    let (scheme, unused) = match &self.scheme {
                        Some(p) => match ohl_lidar::ClassScheme::text_for_import(p) {
                            Ok(t) => (Some(t), None),
                            Err(e) => (None, Some(e)),
                        },
                        None => (None, None),
                    };
                    let (files, name, crs, chunk, overlap) = (
                        self.files.clone(),
                        self.cloud.trim().to_owned(),
                        self.crs.clone(),
                        self.chunk,
                        self.overlap,
                    );
                    job = Some(Job::start(
                        format!(
                            "Importing {} into \"{name}\"",
                            crate::check_ui::count(files.len(), "file")
                        ),
                        true,
                        ctx,
                        move |report| {
                            import_converting(&file, &files, &name, &crs, chunk, scheme.as_deref(), overlap, report).map(|done| match &unused {
                                Some(e) => format!(
                                    "{done}\n⚠ class scheme not used ({e}): imported with the standard classes; \
                                     choose a scheme in Project › Terrain"
                                ),
                                None => done,
                            })
                        },
                    ));
                }
            });
        job
    }
}

/// Imports `files` into point cloud `name` of project `file`
/// ([`import_converting`]).
#[cfg(test)]
pub(crate) fn import(
    file: &Path,
    files: &[PathBuf],
    name: &str,
    crs: &str,
    chunk: f64,
    scheme: Option<&str>,
    report: &dyn Fn(String, f32),
) -> Result<String, String> {
    import_converting(
        file,
        files,
        name,
        crs,
        chunk,
        scheme,
        ohl_pointcloud::overlap::Overlap::AddAll,
        report,
    )
}

/// Imports `files` into point cloud `name` of project `file`: their
/// coordinate systems checked against the project's first
/// ([`ohl_lidar::crs::check`]: another refused, converted when one datum
/// and `convert`; none given warned, in the result and the cloud's notes).
///
/// Expected cost: ~1 min per 10⁸ points (LAZ decompression); exit clause
/// 2 h a file.
#[allow(clippy::too_many_arguments)]
pub(crate) fn import_converting(
    file: &Path,
    files: &[PathBuf],
    name: &str,
    crs: &str,
    chunk: f64,
    scheme: Option<&str>,
    overlap: ohl_pointcloud::overlap::Overlap,
    report: &dyn Fn(String, f32),
) -> Result<String, String> {
    let started = std::time::Instant::now();
    let session = ohl_session::Session::open(file)
        .ok()
        .filter(|s| s.has_line());
    // Tiles far from the line: said so, read anyway.
    let far = session
        .as_ref()
        .map(|s| ohl_lidar::far_tile_warnings(files, s.line()))
        .unwrap_or_default();
    let mut store = ohl_pointcloud::Store::open(file).map_err(|e| e.to_string())?;
    // The files' coordinate systems against the project's (help review
    // 2026-12-06, Q13): another refused (or converted when exact and
    // asked), none given warned.
    let existing = store.cloud(Some(name)).ok();
    let label = existing.as_ref().map_or(crs, |c| c.crs.as_str());
    let project = ohl_lidar::crs::ProjectCrs::of_line(session.as_ref().map(|s| s.line()), label);
    report("reading the files' coordinate systems".into(), 0.0);
    let checked = ohl_lidar::crs::check_tiles(files, &project)?;
    let conversion = checked.conversion(&project)?;
    let moved = conversion
        .as_ref()
        .map(|t| move |p: &mut [[f64; 3]]| t.points(p));
    let crs = checked.label(&project, crs);
    let budget = ohl_core::budget::Budget::new().time_limit(std::time::Duration::from_secs(7200));
    let total = files.len();
    if overlap == ohl_pointcloud::overlap::Overlap::Replace {
        report(
            "withholding the stored points in the files' footprints".into(),
            0.0,
        );
    }
    let (cloud, stats, overlapped) = store
        .import_tiles_with(
            name,
            files,
            &crs,
            scheme,
            chunk,
            ohl_pointcloud::DEFAULT_SCALE,
            moved.as_ref().map(|m| m as ohl_pointcloud::Move<'_>),
            overlap,
            &budget,
            |k, tile, n| {
                report(
                    format!(
                        "{}/{total} {} ({n} points)",
                        k + 1,
                        tile.file_name()
                            .map_or(String::new(), |f| f.to_string_lossy().into_owned())
                    ),
                    (k + 1) as f32 / total as f32,
                );
            },
        )
        .map_err(|e| e.to_string())?;
    let mut done = format!(
        "{} points from {} imported into \"{}\" in {:.0?}; it now has {} points",
        stats.points_read,
        crate::check_ui::count(stats.read, "file"),
        cloud.name,
        started.elapsed(),
        cloud.points
    );
    let words = |m: &std::collections::BTreeMap<u8, u64>| {
        m.iter()
            .map(|(c, n)| format!("class {c}: {n}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    if !overlapped.skipped.is_empty() {
        done.push_str(&format!(
            "\n{} points already stored exactly not added ({})",
            overlapped.skipped.values().sum::<u64>(),
            words(&overlapped.skipped)
        ));
    }
    if !overlapped.withheld.is_empty() {
        done.push_str(&format!(
            "\n{} stored points in the files' footprints withheld ({}): kept in the project, \
             restorable with Edit LiDAR points › restore withheld",
            overlapped.withheld.values().sum::<u64>(),
            words(&overlapped.withheld)
        ));
    }
    if let Some(from) = &checked.convert_from {
        // From which to which, the largest shift (decided 2026-12-08).
        let shift = ohl_lidar::crs::largest_shift(from, &project.horizontal, files);
        let words = ohl_lidar::crs::conversion_words(
            from,
            &project.horizontal,
            checked.convert_exact,
            shift,
        );
        store
            .add_notes(&cloud, std::slice::from_ref(&words))
            .map_err(|e| e.to_string())?;
        done.push('\n');
        done.push_str(&words);
    }
    // Kept with the cloud too: its notes say it later.
    store
        .add_notes(&cloud, &checked.notes)
        .map_err(|e| e.to_string())?;
    for w in &checked.notes {
        done.push_str("\n⚠ ");
        done.push_str(w);
    }
    for w in far {
        done.push_str("\n⚠ ");
        done.push_str(&w);
    }
    Ok(done)
}

impl ExportDialog {
    /// The window; `Some(job)` once started.
    pub fn ui(&mut self, ctx: &egui::Context, model: &Model, open: &mut bool) -> Option<Job> {
        let mut job = None;
        crate::menu::window("Export LAS/LAZ")
            .open(open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                crate::help::guide_button(ui, "Export LAS/LAZ", EXPORT_HELP);
                let Some((file, name)) = crate::chunks::cloud_of(model) else {
                    let none = crate::cloud_choice::words(model.clouds_unchosen());
                    let none = none.unwrap_or_else(|| "no point cloud in this project".into());
                    crate::menu::error_label(ui, none);
                    return;
                };
                ui.radio_value(&mut self.only_shown, false, "every class");
                ui.radio_value(
                    &mut self.only_shown,
                    true,
                    format!(
                        "only the classes shown ({} hidden)",
                        model.hidden_classes.len()
                    ),
                );
                ui.separator();
                ui.radio_value(&mut self.around_line, false, "the whole survey");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.around_line, true, "only around the line, ");
                    ui.add_enabled(
                        self.around_line,
                        egui::DragValue::new(&mut self.margin)
                            .range(0.0..=10_000.0)
                            .suffix(" m"),
                    );
                    ui.label("beyond its structures");
                });
                ui.separator();
                ui.checkbox(&mut self.scheme, "the class scheme next to it (.ohlc)");
                ui.label(
                    egui::RichText::new(
                        "LAS 1.4, point format 6 (classes 0–255); .laz compressed. Coordinates on \
                         the survey's scale, classes, intensities and returns as imported. Only \
                         around the line: the north-up rectangle round all the line's structures, \
                         grown by the margin — not a band along the spans (a line that turns gets \
                         the corners between; never too little).",
                    )
                    .small()
                    .weak(),
                );
                if let Some(e) = &self.error {
                    crate::menu::error_label(ui, e);
                }
                if ui.button("Choose where and export…").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("LAZ (compressed)", &["laz"])
                        .add_filter("LAS", &["las"])
                        .set_file_name(format!(
                            "{}.laz",
                            name.clone().unwrap_or_else(|| "survey".into())
                        ))
                        .save_file()
                {
                    let classes: Option<Vec<u8>> = self.only_shown.then(|| {
                        (0..=255u8)
                            .filter(|c| !model.hidden_classes.contains(c))
                            .collect()
                    });
                    let area = self
                        .around_line
                        .then(|| line_area(model, self.margin))
                        .flatten();
                    if self.around_line && area.is_none() {
                        self.error = Some("the line has no structures".into());
                        return;
                    }
                    let scheme = self.scheme;
                    job = Some(Job::start(
                        format!(
                            "Exporting to {}",
                            path.file_name()
                                .map_or(String::new(), |n| n.to_string_lossy().into_owned())
                        ),
                        false,
                        ctx,
                        move |report| {
                            export(
                                &file,
                                name.as_deref(),
                                &path,
                                classes.as_deref(),
                                area,
                                scheme,
                                report,
                            )
                        },
                    ));
                }
            });
        job
    }
}

/// The plan area of the line's structures grown by `margin`, m.
fn line_area(model: &Model, margin: f64) -> Option<([f64; 2], [f64; 2])> {
    let b = ohl_core::grid::Bounds::of_points(model.line.structures.iter().map(|s| &s.position))?;
    let g = b.grown(margin);
    Some((g.min, g.max))
}

/// Writes point cloud `name` of project `file` to `path` (and its class
/// scheme next to it when asked).
///
/// Expected cost: ~1 µs per point for LAZ; exit clause 2 h.
pub(crate) fn export(
    file: &Path,
    name: Option<&str>,
    path: &Path,
    classes: Option<&[u8]>,
    area: Option<([f64; 2], [f64; 2])>,
    scheme: bool,
    report: &dyn Fn(String, f32),
) -> Result<String, String> {
    let started = std::time::Instant::now();
    let store = ohl_pointcloud::Store::open(file).map_err(|e| e.to_string())?;
    let cloud = store.cloud(name).map_err(|e| e.to_string())?;
    whole(&store, &cloud)?;
    let budget = ohl_core::budget::Budget::new().time_limit(std::time::Duration::from_secs(7200));
    let stats = store
        .export_las(&cloud, path, classes, area, &budget, |done, total| {
            report(
                format!("{done} of {total} points"),
                if total > 0 {
                    done as f32 / total as f32
                } else {
                    1.0
                },
            );
        })
        .map_err(|e| e.to_string())?;
    let mut extra = String::new();
    if scheme && let Some(text) = &cloud.class_scheme {
        let ohlc = path.with_extension(ohl_lidar::classes::CLASS_FILE_EXTENSION);
        std::fs::write(&ohlc, text).map_err(|e| format!("{}: {e}", ohlc.display()))?;
        extra = format!(" and its class scheme {}", ohlc.display());
    }
    let missing = (store.said_beside(&cloud, path)?).map_or_else(String::new, |n| format!("\n{n}"));
    Ok(format!(
        "{} points written to {}{extra} in {:.0?}{missing}",
        stats.points_visited,
        path.display(),
        started.elapsed()
    ))
}

/// Refused where files of an import are not in the cloud yet: what is
/// written would be a part of it without a word.
fn whole(store: &ohl_pointcloud::Store, cloud: &ohl_pointcloud::CloudInfo) -> Result<(), String> {
    let files = store.unfinished(cloud).map_err(|e| e.to_string())?;
    ohl_pointcloud::importing::words(&files).map_or(Ok(()), Err)
}

/// The job's window: progress, then its report (Close).
pub fn job_window(ctx: &egui::Context, job: &mut Job) -> bool {
    job.poll();
    let mut close = false;
    crate::menu::window(&job.title)
        .collapsible(false)
        .resizable(false)
        .max_width(640.0)
        .show(ctx, |ui| match &job.done {
            None => {
                ui.add(
                    egui::ProgressBar::new(job.progress.1)
                        .show_percentage()
                        .animate(true),
                );
                ui.label(egui::RichText::new(&job.progress.0).small());
                ui.label(
                    egui::RichText::new("Runs in the background: the views stay usable.")
                        .small()
                        .weak(),
                );
            }
            Some(Ok(report)) => {
                // (What the result goes without, in red: 2027-01-01.)
                let (red, plain): (Vec<&str>, Vec<&str>) =
                    (report.lines()).partition(|l| ohl_document::is_warning(l));
                crate::menu::message(ui, plain.join("\n").as_str(), None);
                for (k, n) in red.iter().enumerate() {
                    crate::check_help::told_here(ui, ("job-without", k), n);
                }
                if job.refresh {
                    ui.label("What was imported is read into the views now.");
                }
                close = ui.button("Close").clicked();
            }
            Some(Err(e)) => {
                crate::menu::error_label(ui, e);
                close = ui.button("Close").clicked();
            }
        });
    close
}
