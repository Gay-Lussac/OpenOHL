// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Edit tool on a LiDAR point: its window changes the point's
//! coordinates and class (from the project's class scheme, by name). The
//! point clicked is drawn to the millimetre; the window finds the stored
//! point behind it and applies one session command
//! ([`ohl_session::Command::ChangePoints`]: logged, undoable as one step,
//! sent to the server when joined). Viewers see the window read-only.
//!
//! After a change (its undo, someone else's), the views read the points
//! again, the clearances are checked again, and the ground built from the
//! cloud's ground classes when the project opened is built again
//! ([`frame`]); the checks run on demand (vegetation, as-built wires,
//! vertical and radial clearances) read the cloud when they run.
//!
//! The window also **withholds** the points (O41, decided 2026-12-08:
//! delete as *withheld*, the LAS flag): they stay in the project, gone
//! for every view and check — each check says how many it left out
//! ([`withheld_note`]) — and an undo restores them. An action on more
//! than [`ohl_session::points::MAX_POINTS`] points is several commands in
//! one batch (one undo step); from [`BACKGROUND`] points on it runs in
//! the background with its progress and Stop ([`PointsRun`]), as does
//! the undo or redo of such an action.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use eframe::egui;
use ohl_pointcloud::edit::StoredPoint;
use ohl_session::Command;
use ohl_session::points::{CloudPoint, PointChange};
use ohl_terrain::Terrain;

use crate::model::{LidarPoint, Model};
use crate::selection::Selection;

/// Distance within which the stored point behind a point drawn is looked
/// for, m (drawn coordinates are rounded to the millimetre).
const FIND_WITHIN: f64 = 0.002;

/// Points of the cloud changed (an edit, its undo, someone else's).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PointsChanged {
    /// The classes they had and have.
    pub classes: BTreeSet<u8>,
    /// Each point as drawn before and after (a selection follows).
    pub moved: Vec<(LidarPoint, LidarPoint)>,
    /// Points withheld (no longer drawn: a selection of one goes).
    pub gone: Vec<LidarPoint>,
}

/// From this many points on, an action (or its undo, its redo) runs in
/// the background with its progress and Stop: below, it takes well under
/// a second.
pub const BACKGROUND: usize = 100_000;

/// Measured seconds per million points of an action (withhold, restore,
/// class change; 2026-12-13, the synthetic country's cloud): the estimate
/// shown before Apply.
pub const SECONDS_PER_MILLION: f64 = 1.5;

/// The time an action on `n` points is estimated to take, in words.
pub fn estimate(n: usize) -> String {
    let s = n as f64 / 1e6 * SECONDS_PER_MILLION;
    if s < 1.0 {
        "under a second".into()
    } else {
        format!("about {s:.0} s")
    }
}

pub use ohl_pointcloud::of_spec::{withheld_note, withheld_of};

/// One point in the window: as stored, and as edited.
#[derive(Debug, Clone, PartialEq)]
pub struct EditedPoint {
    /// The point exactly as stored.
    pub stored: StoredPoint,
    /// Its index in its block.
    pub index: u64,
    /// Coordinates as edited, m.
    pub xyz: [f64; 3],
    /// Class as edited.
    pub class: u8,
}

/// The window of the Edit tool on LiDAR points.
#[derive(Debug, Clone, PartialEq)]
pub struct PointsForm {
    /// The point cloud (its name in the project file).
    pub cloud: String,
    /// Its coordinate scale, m.
    pub scale: f64,
    /// Its chunk size in units of the scale (a point's block: its chunk
    /// and class).
    pub units: i64,
    /// The points.
    pub points: Vec<EditedPoint>,
    /// Classes of the points selected left as they are (several points:
    /// the class filter).
    pub skip: BTreeSet<u8>,
    /// Why it cannot be changed (a viewer, a cloud outside the project):
    /// shown read-only.
    pub read_only: Option<String>,
    /// The action: withhold the points (delete as withheld, O41) instead
    /// of changing them.
    pub withhold: bool,
}

/// The page and section the LiDAR point window's intro opens (the Edit
/// tool on a LiDAR point, or on a box or lasso of them): its one help
/// entry.
pub const HELP: (&str, &str) = ("user-guide/lidar-points", "editing-lidar-points");

/// Points selected up to this many are looked for one by one (within
/// [`FIND_WITHIN`]); more, by reading their blocks once.
const ONE_BY_ONE: usize = 8;

/// The points drawn `drawn` as stored: the blocks they lie in read once,
/// each stored point drawn as the views draw it (mm from the model's
/// origin) matched to those selected; points not matched so (a few) are
/// looked for one by one within [`FIND_WITHIN`].
///
/// Cost: decoding the blocks (~10⁷ points a second) and a hash look-up
/// per stored point in them.
fn find_many(
    model: &Model,
    source: &ohl_pointcloud::CloudSource,
    cloud: &ohl_pointcloud::CloudInfo,
    drawn: &[LidarPoint],
) -> Result<Vec<EditedPoint>, String> {
    use std::collections::HashMap;
    let mut wanted: HashMap<LidarPoint, usize> = HashMap::with_capacity(drawn.len());
    let mut keys = BTreeSet::new();
    for p in drawn {
        *wanted.entry(*p).or_default() += 1;
        let at = crate::selection::lidar_xyz(model, &p.0);
        for dx in [-FIND_WITHIN, FIND_WITHIN] {
            for dy in [-FIND_WITHIN, FIND_WITHIN] {
                keys.insert(ohl_pointcloud::edit::block_of(
                    cloud,
                    [at[0] + dx, at[1] + dy, at[2]],
                    p.1,
                ));
            }
        }
    }
    let keys: Vec<_> = keys.into_iter().collect();
    let blocks = source
        .store()
        .block_points(&cloud.name, &keys)
        .map_err(|e| e.to_string())?;
    let origin = model.origin;
    let mut out = Vec::with_capacity(drawn.len());
    for points in &blocks {
        for (i, sp) in points.iter().enumerate() {
            let at = sp.position(cloud);
            let q = (
                [0, 1, 2].map(|k| ((at[k] - origin[k]) * 1000.0).round() as i32),
                sp.class,
            );
            if let Some(n) = wanted.get_mut(&q)
                && *n > 0
            {
                *n -= 1;
                out.push(EditedPoint {
                    stored: *sp,
                    index: i as u64,
                    xyz: at,
                    class: sp.class,
                });
            }
        }
    }
    let missing: Vec<(LidarPoint, usize)> = wanted.into_iter().filter(|w| w.1 > 0).collect();
    let n: usize = missing.iter().map(|m| m.1).sum();
    if n > 100 {
        return Err(format!(
            "{n} of the {} points selected are not stored as drawn (changed since?)",
            drawn.len()
        ));
    }
    for ((q, class), _) in missing {
        let at = crate::selection::lidar_xyz(model, &q);
        let (stored, index) = source
            .store()
            .find_point(&cloud.name, at, Some(class), FIND_WITHIN)
            .map_err(|e| e.to_string())?
            .filter(|f| !out.iter().any(|p| p.stored == f.0 && p.index == f.1))
            .ok_or_else(|| {
                format!(
                    "no stored point of class {class} at {:.3}, {:.3}, {:.3} (changed since?)",
                    at[0], at[1], at[2]
                )
            })?;
        out.push(EditedPoint {
            stored,
            index,
            xyz: stored.position(cloud),
            class: stored.class,
        });
    }
    Ok(out)
}

/// The project's cloud of `model`, editable or not: the cloud's file and
/// name, or why its points cannot be changed here.
pub(crate) fn cloud_of(model: &Model) -> Result<(std::path::PathBuf, Option<String>), String> {
    let spec = model
        .cloud
        .as_deref()
        .ok_or("no point cloud in the project (LiDAR files given at start are read as they are)")?;
    let (file, name) = ohl_lidar::cloud_spec(spec);
    if ohl_pointcloud::copc::is_copc(file) {
        return Err(
            "a COPC file is read as it is: import it into the project (File › Import › LiDAR \
             points) to change its points"
                .into(),
        );
    }
    Ok((file.to_path_buf(), name.map(str::to_owned)))
}

impl PointsForm {
    /// The window for the points drawn `drawn` (mm from the model's origin
    /// and class): each found as stored. Read-only when the model cannot
    /// be edited (a viewer) or the cloud is not the project's own.
    pub fn of(model: &Model, drawn: &[LidarPoint]) -> Result<Self, String> {
        let (file, name) = cloud_of(model)?;
        let source =
            ohl_pointcloud::CloudSource::open(&file, name.as_deref()).map_err(|e| e.to_string())?;
        let cloud = source.cloud().clone();
        let mut points = Vec::new();
        let one_by_one = if drawn.len() > ONE_BY_ONE {
            points = find_many(model, &source, &cloud, drawn)?;
            &[]
        } else {
            drawn
        };
        for (q, class) in one_by_one {
            let at = crate::selection::lidar_xyz(model, q);
            let (stored, index) = source
                .store()
                .find_point(&cloud.name, at, Some(*class), FIND_WITHIN)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| {
                    format!(
                        "no stored point of class {class} at {:.3}, {:.3}, {:.3} (changed since?)",
                        at[0], at[1], at[2]
                    )
                })?;
            points.push(EditedPoint {
                stored,
                index,
                xyz: stored.position(&cloud),
                class: stored.class,
            });
        }
        if points.is_empty() {
            return Err("no LiDAR point selected".into());
        }
        let ours = file == model.sources.file;
        let read_only = match model.can_edit() {
            Err(why) => Some(why),
            Ok(()) if !ours => Some(format!(
                "the point cloud of {} is not this project's own",
                file.display()
            )),
            Ok(()) => None,
        };
        Ok(Self {
            units: (cloud.chunk_size / cloud.scale).round() as i64,
            cloud: cloud.name,
            scale: cloud.scale,
            points,
            skip: BTreeSet::new(),
            read_only,
            withhold: false,
        })
    }

    /// The points per class of those selected (as stored).
    pub fn classes(&self) -> std::collections::BTreeMap<u8, usize> {
        let mut out = std::collections::BTreeMap::new();
        for p in &self.points {
            *out.entry(p.stored.class).or_default() += 1;
        }
        out
    }

    /// The (first) point as it is drawn once changed: mm from the model's
    /// origin, class.
    pub fn drawn_after(&self, model: &Model) -> Option<LidarPoint> {
        let p = self.points.first()?;
        let q = |v: f64| (v / self.scale).round() * self.scale;
        Some((
            [0, 1, 2].map(|k| ((q(p.xyz[k]) - model.origin[k]) * 1000.0).round() as i32),
            p.class,
        ))
    }

    /// The points the action changes (of the classes ticked; changing:
    /// those whose class changes).
    pub fn changing(&self) -> usize {
        self.points
            .iter()
            .filter(|p| !self.skip.contains(&p.stored.class))
            .filter(|p| self.withhold || p.class != p.stored.class || self.points.len() == 1)
            .count()
    }

    /// Every class of the points ticked (**All**), or none (**None**:
    /// nothing changes until one is ticked again).
    pub fn tick_all(&mut self, on: bool) {
        self.skip = if on {
            BTreeSet::new()
        } else {
            self.classes().into_keys().collect()
        };
    }

    /// **Withhold all (delete)**: every class ticked, the action withhold
    /// — then applied as Apply applies it (one action, one undo step).
    pub fn withhold_all(&mut self) {
        self.tick_all(true);
        self.withhold = true;
    }

    /// Window title.
    pub fn title(&self) -> String {
        match self.points.len() {
            1 => "LiDAR point".into(),
            n => format!("LiDAR points ({n})"),
        }
    }

    /// The command changing the points edited (those unchanged left out).
    pub fn command(&self) -> Result<(String, Command), String> {
        if let Some(why) = &self.read_only {
            return Err(format!("read-only: {why}"));
        }
        let q = |v: f64| (v / self.scale).round() as i64;
        let one = self.points.len() == 1;
        // (block, index, change)
        let mut changes = Vec::new();
        for p in &self.points {
            if self.skip.contains(&p.stored.class) {
                continue;
            }
            if p.xyz.iter().any(|v| !v.is_finite()) {
                return Err("coordinates must be numbers".into());
            }
            // Withheld as they are; else (several points) their class
            // only.
            let to = if self.withhold {
                StoredPoint {
                    withheld: true,
                    ..p.stored
                }
            } else {
                StoredPoint {
                    xyz: if one { p.xyz.map(q) } else { p.stored.xyz },
                    class: p.class,
                    ..p.stored
                }
            };
            if to != p.stored {
                let s = &p.stored;
                let block = (
                    s.xyz[0].div_euclid(self.units.max(1)),
                    s.xyz[1].div_euclid(self.units.max(1)),
                    s.class,
                );
                changes.push((
                    block,
                    p.index,
                    PointChange {
                        from: CloudPoint::of(&p.stored, Some(p.index)),
                        to: CloudPoint::of(&to, None),
                    },
                ));
            }
        }
        if changes.is_empty() {
            return Err("nothing changed".into());
        }
        // Block by block, from the highest index down: each point is then
        // found at its index as it is taken out (quick for many points).
        changes.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
        let changes: Vec<PointChange> = changes.into_iter().map(|c| c.2).collect();
        let verb = if self.withhold { "withheld" } else { "changed" };
        let what = match changes.len() {
            1 => format!("{verb} a LiDAR point of {}", self.cloud),
            n => format!("{verb} {n} LiDAR points of {}", self.cloud),
        };
        // More than one command takes: several in one batch (one undo
        // step).
        let command = ohl_session::points::action(&self.cloud, changes)?;
        Ok((what, command))
    }
}

/// The class's number and name in the scheme.
fn class_text(model: &Model, code: u8) -> String {
    match model.scheme.class(code) {
        Some(d) => format!("{code} {}", d.name),
        None => format!("{code} (not in the scheme)"),
    }
}

/// The window's content.
pub fn points_ui(ui: &mut egui::Ui, f: &mut PointsForm, model: &Model) {
    let editable = f.read_only.is_none();
    if let Some(why) = &f.read_only {
        crate::menu::message(
            ui,
            egui::RichText::new(format!("Read-only: {why}")).small(),
            Some(ui.visuals().warn_fg_color),
        );
    }
    ui.horizontal(|ui| {
        ui.label("action");
        ui.add_enabled_ui(editable, |ui| {
            ui.radio_value(&mut f.withhold, false, "change")
                .on_hover_text("change the coordinates (one point) or the class");
            ui.radio_value(&mut f.withhold, true, "withhold (delete)")
                .on_hover_text(
                    "the points stay in the project, gone for every view and check (each says \
                     how many it left out); Edit › Undo restores them",
                );
        });
    });
    // The values are changed only by the action "change".
    let values = editable && !f.withhold;
    let mut classes: Vec<(u8, String)> = model
        .scheme
        .classes
        .iter()
        .map(|c| (c.code, format!("{} {}", c.code, c.name)))
        .collect();
    for p in &f.points {
        if !classes.iter().any(|c| c.0 == p.stored.class) {
            classes.push((p.stored.class, class_text(model, p.stored.class)));
        }
    }
    classes.sort_by_key(|c| c.0);
    let class_box = |ui: &mut egui::Ui, id: &str, class: &mut u8| {
        ui.add_enabled_ui(values, |ui| {
            egui::ComboBox::from_id_salt(id)
                .selected_text(class_text(model, *class))
                .height(400.0)
                .show_ui(ui, |ui| {
                    for (code, text) in &classes {
                        ui.selectable_value(class, *code, text);
                    }
                });
        });
    };
    let step = f.scale.max(0.001);
    let decimals = (-step.log10()).ceil().max(0.0) as usize;
    if let [p] = f.points.as_mut_slice() {
        egui::Grid::new("lidar-point-form")
            .num_columns(2)
            .show(ui, |ui| {
                for (k, name) in ["easting", "northing", "height"].into_iter().enumerate() {
                    ui.label(name);
                    ui.add_enabled(
                        values,
                        egui::DragValue::new(&mut p.xyz[k])
                            .speed(0.01)
                            .min_decimals(decimals)
                            .max_decimals(decimals)
                            .suffix(" m"),
                    );
                    ui.end_row();
                }
                ui.label("class");
                class_box(ui, "lidar-point-class", &mut p.class);
                ui.end_row();
                if let Some(def) = model.scheme.class(p.class)
                    && !def.roles.is_empty()
                {
                    ui.label("roles");
                    ui.label(def.roles.join(", "));
                    ui.end_row();
                }
                ui.label("as stored");
                ui.label(
                    egui::RichText::new(format!(
                        "intensity {}, return {} of {} (kept)",
                        p.stored.intensity,
                        p.stored.returns >> 4,
                        p.stored.returns & 0x0f
                    ))
                    .small(),
                );
                ui.end_row();
            });
    } else {
        // Several points: one class for all of them (coordinates are
        // changed one point at a time), those of the classes ticked.
        let counts = f.classes();
        let mut class = f
            .points
            .iter()
            .find(|p| !f.skip.contains(&p.stored.class))
            .map_or(f.points[0].class, |p| p.class);
        let before = class;
        ui.horizontal(|ui| {
            if f.withhold {
                ui.label(format!("{} points selected", f.points.len()));
            } else {
                ui.label(format!("{} points selected — new class", f.points.len()));
                class_box(ui, "lidar-points-class", &mut class);
            }
        });
        if class != before {
            for p in &mut f.points {
                p.class = class;
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(if f.withhold {
                "withhold the points of class:"
            } else {
                "change the points of class:"
            });
            ohl_ui::in_row::whole_enabled(ui, "all-none", editable, |ui| {
                if ui
                    .small_button("All")
                    .on_hover_text("tick every class")
                    .clicked()
                {
                    f.tick_all(true);
                }
                if ui
                    .small_button("None")
                    .on_hover_text("untick every class (nothing changes until one is ticked)")
                    .clicked()
                {
                    f.tick_all(false);
                }
            });
            for (code, n) in &counts {
                let mut on = !f.skip.contains(code);
                if ui
                    .add_enabled(
                        editable,
                        egui::Checkbox::new(&mut on, format!("{} ({n})", class_text(model, *code))),
                    )
                    .changed()
                {
                    if on {
                        f.skip.remove(code);
                    } else {
                        f.skip.insert(*code);
                    }
                }
            }
        });
        let changing = f.changing();
        ui.label(if f.withhold {
            format!(
                "{changing} points are withheld (of the classes ticked) — {}",
                estimate(changing)
            )
        } else {
            format!(
                "{changing} points change class (of the classes ticked, not of the new class \
                 already) — {}",
                estimate(changing)
            )
        });
        if changing > ohl_session::points::MAX_ACTION {
            crate::menu::message(
                ui,
                format!(
                    "at most {} points are changed by one action: untick classes or select a \
                     smaller area",
                    ohl_session::points::MAX_ACTION
                ),
                Some(ui.visuals().error_fg_color),
            );
        }
        let row = ui.text_style_height(&egui::TextStyle::Small) + 2.0;
        egui::ScrollArea::vertical().max_height(160.0).show_rows(
            ui,
            row,
            f.points.len(),
            |ui, rows| {
                for p in &f.points[rows] {
                    ui.label(
                        egui::RichText::new(format!(
                            "{:.3}, {:.3}, {:.3} — {}",
                            p.xyz[0],
                            p.xyz[1],
                            p.xyz[2],
                            class_text(model, p.stored.class)
                        ))
                        .small(),
                    );
                }
            },
        );
    }
    ui.label(
        egui::RichText::new(format!(
            "Point cloud {}, coordinates to {} m. Applied as one action (one undo step; from \
             {BACKGROUND} points on in the background, with its progress and Stop); the \
             clearances are checked again and the ground built from the cloud again; results \
             computed from the points (vegetation, as-built wires, clearance windows) show \
             they are out of date. Withheld points stay in the project, gone for every view \
             and check (each says how many it left out); Edit › Undo restores them.",
            f.cloud, f.scale
        ))
        .small()
        .weak(),
    );
}

/// The button **Withhold all (delete)** of the window of several points
/// (beside Apply): whether it was pressed. Greyed when read-only.
pub fn withhold_all_button(ui: &mut egui::Ui, f: &PointsForm) -> bool {
    let n = f.points.len();
    let b = ui
        .add_enabled(
            f.read_only.is_none(),
            egui::Button::new("Withhold all (delete)"),
        )
        .on_hover_text(format!(
            "every class ticked, withhold chosen and applied: the {n} points selected \
             withheld as one action (one undo step: Edit › Undo restores them; from \
             {BACKGROUND} points on in the background, with its progress and Stop; at most \
             {} points in one action) — {}",
            ohl_session::points::MAX_ACTION,
            estimate(n)
        ));
    let b = match &f.read_only {
        Some(why) => b.on_disabled_hover_text(format!("read-only: {why}")),
        None => b,
    };
    b.clicked()
}

/// What a run in the background does.
#[derive(Debug)]
pub enum RunKind {
    /// Applies an action.
    Do(Command),
    /// Applies actions in order, each its own undo step (a selection
    /// split by area, [`crate::lidar_window`]): what each does in words
    /// and its command; one refused or stopped, the next not started.
    DoAll(Vec<(String, Command)>),
    /// The user's undo.
    Undo,
    /// The user's redo.
    Redo,
}

/// What the session's thread hands back: the session and its answers
/// (what each action did in words, its answer; the last refused when
/// any).
type RunOut = (
    crate::model::Editing,
    Vec<(
        String,
        Result<ohl_session::Applied, ohl_session::SessionError>,
    )>,
);

/// An action on many LiDAR points (or its undo, its redo) applied in the
/// background: the session lent to a thread meanwhile (editing waits,
/// said as the reason), its work counted for the progress, a Stop
/// refusing it (nothing changed: one transaction, rolled back).
#[derive(Debug)]
pub struct PointsRun {
    /// What it does, in words.
    pub what: String,
    /// The points it changes.
    pub points: usize,
    /// Its progress and Stop.
    pub watch: ohl_session::points::Watch,
    /// When it started.
    pub started: Instant,
    handle: Option<std::thread::JoinHandle<RunOut>>,
}

/// Why nothing can be edited while a run is under way.
pub const BUSY: &str = "an action on LiDAR points is being applied (Stop in its window)";

/// Whether `command` (an action on points) runs in the background: from
/// [`BACKGROUND`] points on, not when joined to a server (the server
/// applies it; the answer is waited for).
pub fn in_background(model: &Model, command: &Command) -> bool {
    model.remote.is_none() && ohl_session::points::points_in(command) >= BACKGROUND
}

/// Starts `kind` in the background ([`PointsRun`]); refused when the
/// model cannot be edited (a run under way, a viewer).
pub fn start(
    r: &mut crate::app::Ready,
    what: String,
    kind: RunKind,
    points: usize,
) -> Result<(), String> {
    if r.points_run.is_some() {
        return Err(BUSY.into());
    }
    if let Some(written) = r.model.points_written {
        return Err(written.words());
    }
    let mut e = match std::mem::replace(&mut r.model.editing, Err(BUSY.into())) {
        Ok(e) => e,
        Err(why) => {
            r.model.editing = Err(why.clone());
            return Err(why);
        }
    };
    let watch = ohl_session::points::Watch::default();
    let w = watch.clone();
    log::info!("{what}: {points} points, in the background");
    let said = what.clone();
    let handle = std::thread::spawn(move || {
        let user = e.user.clone();
        let out = e.session.with_points_watch(w, |s| match kind {
            RunKind::Do(c) => vec![(said, s.apply(&user, c))],
            RunKind::DoAll(list) => {
                let mut out = Vec::with_capacity(list.len());
                for (what, c) in list {
                    let a = s.apply(&user, c);
                    let refused = a.is_err();
                    out.push((what, a));
                    if refused {
                        break;
                    }
                }
                out
            }
            RunKind::Undo => vec![(said, s.undo(&user))],
            RunKind::Redo => vec![(said, s.redo(&user))],
        });
        (e, out)
    });
    r.model.points_written = Some(crate::cloud_watch::PointsWritten::Applying);
    r.points_run = Some(PointsRun {
        what,
        points,
        watch,
        started: Instant::now(),
        handle: Some(handle),
    });
    Ok(())
}

/// The undo (`redo` false) or redo the user asks for, when it reverses
/// an action on [`BACKGROUND`] points or more made in this run of the
/// app: its points ([`Model::point_entries`]). Joined to a server, none:
/// the server undoes it and the answer is waited for ([`in_background`]).
pub fn long_undo(model: &Model, redo: bool) -> Option<usize> {
    if model.remote.is_some() {
        return None;
    }
    let e = model.editing.as_ref().ok()?;
    let line = e.session.current_line();
    let seq = if redo {
        e.session.redo_entry(&e.user, line).ok()??
    } else {
        e.session.undo_entry(&e.user, line).ok()??
    };
    model.point_entries.get(&seq).copied()
}

/// Every frame while a run is under way: its window (progress, Stop);
/// once it is done, the session back and the model brought up to it.
fn run_frame(ctx: &egui::Context, r: &mut crate::app::Ready) {
    let Some(run) = &mut r.points_run else {
        return;
    };
    if !run.handle.as_ref().is_some_and(|h| h.is_finished()) {
        let done = run.watch.done.load(std::sync::atomic::Ordering::Relaxed) as f32
            / (2 * run.points.max(1)) as f32;
        let stopping = run.watch.stop.is_cancelled();
        crate::menu::window("Applying to LiDAR points")
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(&run.what);
                ui.add(egui::ProgressBar::new(done.min(1.0)).show_percentage());
                ui.label(format!(
                    "{:.0?} of {} — nothing else can be edited until it is done",
                    run.started.elapsed(),
                    estimate(run.points)
                ));
                let stop = ui
                    .add_enabled(!stopping, egui::Button::new("Stop"))
                    .on_hover_text("stops it: nothing is changed (one transaction, rolled back)");
                if stop.clicked() {
                    run.watch.stop.cancel();
                }
            });
        ctx.request_repaint_after(Duration::from_millis(100));
        return;
    }
    let mut run = r.points_run.take().expect("a run");
    r.model.points_written = None;
    let joined = run.handle.take().expect("a thread").join();
    let Ok((e, out)) = joined else {
        r.model.editing = Err("an action on LiDAR points failed: open the project again".into());
        r.status = Some((
            "the action on LiDAR points failed (nothing was changed): open the project again"
                .into(),
            true,
        ));
        return;
    };
    r.model.editing = Ok(e);
    let k = out.len();
    let mut done = 0;
    for (what, answer) in out {
        match answer {
            Ok(applied) => {
                done += 1;
                let notice = applied.notice.clone();
                match r.model.sync(&what, applied, run.started) {
                    Ok(m) => {
                        let m = match notice {
                            Some(n) => format!("{m}\n{n}"),
                            None => m,
                        };
                        log::info!("{m}");
                        r.status = Some((m, false));
                    }
                    Err(e) => r.status = Some((e.to_string(), true)),
                }
                r.clearances.stale = true;
                r.refresh_views();
            }
            Err(e) => {
                let e = e.to_string();
                let m = if ohl_session::points::Watch::stopped(&e) {
                    format!(
                        "{what}: stopped after {:.0?}, nothing was changed",
                        run.started.elapsed()
                    )
                } else {
                    e
                };
                // Of several actions, those done stay (each its own undo
                // step): said.
                let m = if done > 0 {
                    format!("{m} ({done} action(s) before it applied, each its own undo step)")
                } else {
                    m
                };
                log::warn!("{m}");
                r.status = Some((m, true));
            }
        }
    }
    if k > 1 {
        log::info!("{done} of {k} actions on LiDAR points applied");
    }
    take_libraries_owed(r);
}

/// The library files saved while the project was lent to an action
/// ([`Model::store_libraries`]) kept in it now, and read again.
pub(crate) fn take_libraries_owed(r: &mut crate::app::Ready) {
    let Some(dir) = r.model.library_dir.clone() else {
        return;
    };
    if !std::mem::take(&mut r.model.store_owed) {
        return;
    }
    let of_action = r.status.take();
    r.library_saved(
        crate::library::LibraryKind::StructureTypes,
        crate::library::PageAction::Saved(dir),
    );
    let (kept, failed) = r.status.take().unwrap_or_default();
    let kept = if failed {
        kept
    } else {
        "the libraries saved meanwhile are kept in the project".to_owned()
    };
    r.status = Some(match of_action {
        Some((m, e)) => (format!("{m}\n{kept}"), e || failed),
        None => (kept, failed),
    });
}

impl Model {
    /// Takes changed points (an edit, its undo, someone else's) into the
    /// points held in memory and the counts per class; the views read the
    /// cloud again next frame ([`frame`]).
    pub(crate) fn take_point_changes(&mut self, changed: &[(String, Vec<PointChange>)]) {
        let Ok((file, name)) = cloud_of(self) else {
            return;
        };
        let source = match ohl_pointcloud::CloudSource::open(&file, name.as_deref()) {
            Ok(s) => s,
            // (The points held and their counts are of before the change:
            // everything on them is out of date, no check runs until they
            // are read again.)
            Err(e) => {
                self.counts_wait = Some(crate::cloud_counts::CountsWait::NotRead {
                    why: e.to_string(),
                    again: false,
                });
                self.revisions.points = crate::revision::fresh();
                self.revisions.ground_points = crate::revision::fresh();
                return;
            }
        };
        let cloud = source.cloud().clone();
        let origin = self.origin;
        let mm = |p: &CloudPoint| -> LidarPoint {
            let at = p.stored().position(&cloud);
            (
                [0, 1, 2].map(|k| ((at[k] - origin[k]) * 1000.0).round() as i32),
                p.class,
            )
        };
        let mut done = self.points_changed.take().unwrap_or_default();
        let ground: BTreeSet<u8> = self.scheme.codes_with_role("ground").into_iter().collect();
        // The points in memory by what they are (many changes: found at
        // once, not looked for one by one).
        let many = changed.iter().map(|c| c.1.len()).sum::<usize>() > 16;
        let mut at: std::collections::HashMap<LidarPoint, Vec<usize>> = Default::default();
        if many {
            for (k, p) in self.points.iter().enumerate() {
                at.entry(*p).or_default().push(k);
            }
        }
        let mut counts: std::collections::BTreeMap<u8, u64> =
            self.class_counts.iter().copied().collect();
        let mut withheld: std::collections::BTreeMap<u8, u64> =
            self.withheld_counts.iter().copied().collect();
        // Points in memory withheld: taken out after the changes (their
        // places stay valid meanwhile).
        let mut gone: Vec<usize> = Vec::new();
        for (c, changes) in changed {
            if *c != cloud.name {
                continue;
            }
            for ch in changes {
                self.revisions
                    .point_changed(c, &ch.from.stored(), &ch.to.stored(), |k| {
                        ground.contains(&k)
                    });
                done.classes.insert(ch.from.class);
                done.classes.insert(ch.to.class);
                let (from, to) = (mm(&ch.from), mm(&ch.to));
                // A withheld point is not drawn: none to find before, none
                // to draw after.
                let k = if ch.from.withheld {
                    None
                } else if many {
                    at.get_mut(&from).and_then(Vec::pop)
                } else {
                    self.points
                        .iter()
                        .enumerate()
                        .position(|(i, p)| *p == from && !gone.contains(&i))
                };
                match (k, ch.from.withheld, ch.to.withheld) {
                    (Some(k), _, false) => {
                        done.moved.push((from, to));
                        self.points[k] = to;
                        if many {
                            at.entry(to).or_default().push(k);
                        }
                    }
                    (Some(k), _, true) => {
                        done.gone.push(from);
                        gone.push(k);
                    }
                    // Restored (an undo of a withhold: it was drawn).
                    (None, true, false) => self.points.push(to),
                    _ => {}
                }
                // (Not counted yet, or not at all: read afterwards, with
                // this change, [`crate::cloud_counts`].)
                if self.counts_wait.is_some() {
                    continue;
                }
                let (kept, held) = (&mut counts, &mut withheld);
                let from_counts = if ch.from.withheld {
                    &mut *held
                } else {
                    &mut *kept
                };
                if let Some(n) = from_counts.get_mut(&ch.from.class) {
                    *n = n.saturating_sub(1);
                }
                let to_counts = if ch.to.withheld { held } else { kept };
                *to_counts.entry(ch.to.class).or_default() += 1;
            }
        }
        if !gone.is_empty() {
            let gone: std::collections::HashSet<usize> = gone.into_iter().collect();
            let mut k = 0;
            self.points.retain(|_| {
                k += 1;
                !gone.contains(&(k - 1))
            });
        }
        self.class_counts = counts.into_iter().filter(|n| n.1 > 0).collect();
        self.withheld_counts = withheld.into_iter().filter(|n| n.1 > 0).collect();
        if !done.classes.is_empty() {
            self.points_changed = Some(done);
        }
    }
}

/// The ground from the ground classes of the cloud `spec` within
/// `corridor` m of the spans of `line`, as the project builds it when it
/// opens ([`ground_of`]).
pub fn lidar_ground(
    spec: &str,
    classes: &[u8],
    line: &ohl_line::Line,
    corridor: f64,
) -> Result<Option<std::sync::Arc<Terrain>>, String> {
    let source = ohl_pointcloud::open_source(spec)?;
    let corridor = ohl_lidar::Corridor::along_spans(line, corridor);
    let kept = ohl_io::ground_file::in_use();
    ground_of(source.as_ref(), classes, &corridor, kept, &mut |m| {
        log::info!("{m}");
    })
}

/// What making the ground in the background gave.
pub struct GroundMade {
    /// The ground by the tiles it is drawn in; none without ground points.
    pub tiles: Option<std::sync::Arc<crate::chunks::GroundTiles>>,
    /// Why the pieces near the routes worked on are not there.
    pub refused: Option<String>,
    /// The routes its pieces are there for (none: every one).
    routes: BTreeSet<String>,
    /// How many pieces are there, and of how many.
    pieces: (usize, usize),
}

#[cfg(test)]
impl GroundMade {
    /// `whole` as an answer, for every route.
    pub(crate) fn of(whole: std::sync::Arc<Terrain>) -> Self {
        let pieces = (whole.pieces().len(), whole.num_parts());
        Self {
            tiles: Some(std::sync::Arc::new(crate::chunks::GroundTiles::of(whole))),
            refused: None,
            routes: BTreeSet::new(),
            pieces,
        }
    }
}

/// What the ground's pieces were last made for.
#[derive(Default)]
pub struct GroundFor {
    /// The ground, and the routes worked on then.
    of: Option<(std::sync::Weak<Terrain>, BTreeSet<String>)>,
    /// The ground there is not, or no longer, that of the points now: what
    /// needs it waits until one made after the change is there.
    outdated: bool,
    /// Pieces that could not be made, seen ([`ohl_terrain::pieces::failures`]).
    failed: usize,
    /// What the profile drew the ground along then
    /// ([`crate::profile::ProfileView::ground_boxes`]).
    shown: u64,
    /// The memory its pieces could take then.
    room: Room,
    /// How many pieces were there then; how many since, and since when.
    there: usize,
    grown: Option<(usize, std::time::Instant)>,
    /// The ground with the pieces far from the routes now worked on let
    /// go, sent before those near them are made ([`ground_there`]).
    first: Option<std::sync::mpsc::Receiver<GroundMade>>,
    /// Stops the making when the project is closed.
    stop: StopAtEnd,
}

/// A token cancelled when it is dropped.
#[derive(Default)]
pub(crate) struct StopAtEnd(pub(crate) ohl_core::budget::CancelToken);

impl Drop for StopAtEnd {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

/// How far from a span the ground is made before what needs it may run, m:
/// more than the checks look for it. What lies beyond is made when it is
/// asked for.
const GROUND_REACH: f64 = 100.0;

/// A box in plan: its lowest and highest corner.
pub(crate) type Box2 = ([f64; 2], [f64; 2]);

/// The boxes of the spans of `line` whose section `on` holds (every one
/// without), [`GROUND_REACH`] around.
pub(crate) fn span_boxes(line: &ohl_line::Line, on: Option<&BTreeSet<String>>) -> Vec<Box2> {
    span_boxes_by(line, &ohl_line::index::LineIndex::of(line), on)
}

/// [`span_boxes`] by the line's `index` (the one the model keeps: made
/// anew, 0.14 s on a country network, at every change of the routes).
pub(crate) fn span_boxes_by(
    line: &ohl_line::Line,
    index: &ohl_line::index::LineIndex,
    on: Option<&BTreeSet<String>>,
) -> Vec<Box2> {
    line.sections
        .iter()
        .filter(|s| on.is_none_or(|on| on.contains(&s.id)))
        .flat_map(|s| {
            let at: Vec<[f64; 3]> = s
                .points
                .iter()
                .filter_map(|p| index.wire_point(line, p))
                .map(|w| w.position)
                .collect();
            at.windows(2)
                .map(|w| {
                    (
                        [0, 1].map(|k| w[0][k].min(w[1][k]) - GROUND_REACH),
                        [0, 1].map(|k| w[0][k].max(w[1][k]) + GROUND_REACH),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// About what a piece takes in memory, with what is drawn of it, bytes
/// (112 pieces of a country's ground: 961 MB and 95 MB drawn).
pub(crate) const PIECE_BYTES: u64 = 9_500_000;

/// The pieces there (by [`PIECE_BYTES`]) beyond which those far from the
/// routes worked on and from what the profile shows are let go, bytes
/// (decided 2026-12-20: on a country every piece made stayed; 0.96 GB for
/// one route).
const PIECES_KEPT_BYTES: u64 = 1_450_000_000;

/// The memory the ground's pieces may take (roadmap O52: one rule for the
/// ground and the points, [`crate::memory_limit::views`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Room {
    /// All of them, bytes: the ground near the routes worked on is refused
    /// where it alone would take more.
    pub most: u64,
    /// Beyond this, bytes, those far from the routes worked on are let go.
    pub kept: u64,
}

impl Room {
    /// What the limit set gives: at most half of it to what is far.
    pub fn now() -> Self {
        Self {
            most: crate::memory_limit::ground_most(),
            kept: PIECES_KEPT_BYTES.min(crate::memory_limit::views() / 2),
        }
    }

    /// Whether `pieces` fit in it.
    fn holds(&self, pieces: usize) -> bool {
        pieces as u64 * PIECE_BYTES <= self.most
    }
}

/// Every one of `a` and of `b`, in order.
fn both(
    a: &[ohl_terrain::pieces::Key],
    b: &[ohl_terrain::pieces::Key],
) -> BTreeSet<ohl_terrain::pieces::Key> {
    a.iter().chain(b).copied().collect()
}

/// Why the ground along the boxes `shown` (what the profile shows) is not
/// made: with that of the routes worked on it would take more than `room`
/// has. None where it fits, or where nothing of it would have to be made.
pub(crate) fn beyond_the_room(
    model: &crate::model::Model,
    ground: &Terrain,
    shown: &[Box2],
    room: Room,
) -> Option<String> {
    if !ground.is_part() {
        return None;
    }
    let on = model.scope_kept();
    let boxes = span_boxes_by(
        &model.line,
        &model.line_index(),
        on.as_deref().map(|s| &s.sections),
    );
    let all = both(&ground.keys_near(&boxes), &ground.keys_near(shown)).len();
    (!room.holds(all)).then(|| {
        format!(
            "with that of the routes worked on it would take about {:.1} GB of memory\n({all} \
             pieces of 1 km), more than the {:.1} GB set for the ground and the LiDAR points.\n\
             Show a route worked on, or set more in Project › Criteria › Calculation options…, Memory",
            (all as u64 * PIECE_BYTES) as f64 / 1e9,
            room.most as f64 / 1e9
        )
    })
}

/// How long no piece came before those far from the routes worked on are
/// looked for again.
const SETTLED: std::time::Duration = std::time::Duration::from_secs(2);

/// `ground` without its pieces far from the routes worked on and from what
/// the profile shows (those among neither `near` nor `shown`, both in
/// order) when those there with those of `near` still to make would take
/// more than `budget` bytes ([`PIECES_KEPT_BYTES`]): made again when asked
/// about, the same to the last bit (from the folder of pieces made before,
/// else from the points); else `ground` itself.
pub(crate) fn far_pieces_let_go(
    ground: std::sync::Arc<Terrain>,
    near: &[ohl_terrain::pieces::Key],
    shown: &[ohl_terrain::pieces::Key],
    budget: u64,
) -> std::sync::Arc<Terrain> {
    let far = far_pieces(&ground, near, shown, budget);
    if far == 0 {
        return ground;
    }
    let kept =
        ground.keeping(&|k| near.binary_search(&k).is_ok() || shown.binary_search(&k).is_ok());
    kept.map_or(ground, |g| {
        log::info!("ground: {far} pieces far from the routes worked on let go");
        std::sync::Arc::new(g)
    })
}

/// How many pieces of `ground` [`far_pieces_let_go`] lets go.
fn far_pieces(
    ground: &Terrain,
    near: &[ohl_terrain::pieces::Key],
    shown: &[ohl_terrain::pieces::Key],
    budget: u64,
) -> usize {
    let there = ground.pieces();
    let missing = ground.missing(near).len();
    if (there.len() + missing) as u64 * PIECE_BYTES <= budget {
        return 0;
    }
    there
        .iter()
        .filter(|p| near.binary_search(&p.key).is_err() && shown.binary_search(&p.key).is_err())
        .count()
}

/// The pieces of `ground` near the spans `boxes` made and what is to be
/// drawn of them; refused, and none of them kept, where they alone would
/// take more than `room` has. Those far from them and from where the
/// profile shows the ground (`shown`, where that fits too) let go beyond
/// what `room` keeps ([`far_pieces_let_go`]): first, the ground without
/// them sent to `first` (with what is to be drawn of it) before the others
/// are made
/// (2026-12-21: on a country both routes' pieces were held at once, 249
/// of them, some 2 GB); again once they are made (those asked for
/// meanwhile).
///
/// Cost: about 0.4 s a piece on one core, 0.05 s taken from the folder.
/// Exit clause: 10 minutes.
pub(crate) fn ground_there(
    ground: std::sync::Arc<Terrain>,
    boxes: &[Box2],
    shown: &[Box2],
    routes: BTreeSet<String>,
    room: Room,
    first: Option<&dyn Fn(GroundMade)>,
    stop: &ohl_core::budget::CancelToken,
) -> Result<GroundMade, String> {
    let t = std::time::Instant::now();
    let budget = room.kept;
    let mut keys = ground.keys_near(boxes);
    let refused = (!room.holds(keys.len())).then(|| {
        format!(
            "the ground of the routes worked on ({} pieces of 1 km) would take about {:.1} GB \
             of memory, more than the {:.1} GB set for the ground and the LiDAR points. Tick \
             fewer routes in Versions › Working on…, or set more in Project › Criteria › \
             Calculation options…, Memory",
            keys.len(),
            (keys.len() as u64 * PIECE_BYTES) as f64 / 1e9,
            room.most as f64 / 1e9
        )
    });
    if refused.is_some() {
        keys.clear();
    }
    let mut shown = ground.keys_near(shown);
    if !room.holds(both(&keys, &shown).len()) {
        shown.clear();
    }
    let ground = match first {
        Some(send) if !ground.missing(&keys).is_empty() => {
            let kept = far_pieces_let_go(ground.clone(), &keys, &shown, budget);
            if !std::sync::Arc::ptr_eq(&kept, &ground) {
                let before = std::sync::Arc::downgrade(&ground);
                drop(ground);
                send(GroundMade {
                    tiles: Some(std::sync::Arc::new(crate::chunks::GroundTiles::of(
                        kept.clone(),
                    ))),
                    refused: None,
                    routes: routes.clone(),
                    pieces: (kept.pieces().len(), kept.num_parts()),
                });
                // Those let go are freed first (the window takes the other
                // ground at its next frame), or both are held at once; not
                // waited for long: a check may run on the one before.
                let since = std::time::Instant::now();
                while before.strong_count() > 0 && since.elapsed() < LET_GO_WAIT {
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
            }
            kept
        }
        _ => ground,
    };
    let missing = ground.missing(&keys).len();
    let there = ground.pieces().len();
    if refused.is_none() {
        ground.prepare(&keys, &|| t.elapsed() < GROUND_MOST && !stop.is_cancelled())?;
        log::info!(
            "ground: {missing} pieces made or taken in {:.1?}, {there} there before",
            t.elapsed()
        );
    }
    // Those far let go once those near are made: made on the ground there
    // (what asks for them meanwhile makes each once).
    let ground = far_pieces_let_go(ground, &keys, &shown, budget);
    let pieces = (ground.pieces().len(), ground.num_parts());
    Ok(GroundMade {
        tiles: Some(std::sync::Arc::new(crate::chunks::GroundTiles::of(ground))),
        refused,
        routes,
        pieces,
    })
}

/// How long the pieces near the routes wait for those let go to be freed.
const LET_GO_WAIT: std::time::Duration = std::time::Duration::from_millis(500);

/// Exit clause of a ground made from the LiDAR points.
const GROUND_MOST: std::time::Duration = std::time::Duration::from_secs(600);

/// [`lidar_ground`] made in the background: of a stored cloud the pieces
/// near the spans `boxes`, the others when they are asked about; of
/// another the whole.
fn ground_asked(
    spec: &str,
    classes: &[u8],
    corridor: &ohl_lidar::Corridor,
    boxes: &[Box2],
    routes: BTreeSet<String>,
    room: Room,
    stop: &ohl_core::budget::CancelToken,
) -> Result<GroundMade, String> {
    let source = ohl_pointcloud::open_source(spec)?;
    let kept = ohl_io::ground_file::in_use();
    let build = crate::surfaces::LidarBuild::default();
    let by = (Some(build.cell), build.max_edge);
    let none = |routes| GroundMade {
        tiles: None,
        refused: None,
        routes,
        pieces: (0, 0),
    };
    if let Some(m) =
        ohl_io::ground_pieces::Maker::new(source.as_ref(), corridor, classes, by, kept)?
    {
        let Some(ground) = m.asked() else {
            return Ok(none(routes));
        };
        let made = ground_there(
            std::sync::Arc::new(ground),
            boxes,
            &[],
            routes,
            room,
            None,
            stop,
        )?;
        // (All of it there, and no triangle: no ground.)
        let empty = made.refused.is_none()
            && made
                .tiles
                .as_ref()
                .is_some_and(|t| !t.whole.is_part() && t.of.num_triangles() == 0);
        return Ok(if empty { none(made.routes) } else { made });
    }
    let ground = ground_of(source.as_ref(), classes, corridor, kept, &mut |m| {
        log::info!("{m}");
    })?;
    Ok(GroundMade {
        tiles: ground.map(|g| std::sync::Arc::new(crate::chunks::GroundTiles::of(g))),
        ..none(routes)
    })
}

/// The ground from the points of `classes` of `source` inside `corridor`:
/// the lowest point per cell, triangulated
/// ([`crate::surfaces::LidarBuild`]); none with fewer than three cells. Of
/// a stored cloud it is made piece by piece on every core
/// ([`ohl_io::ground_pieces`]), those an earlier run made from the same
/// points taken from the folder `kept`, the same to the last bit; those
/// made now are kept there.
///
/// Cost: some 4 s per 10⁷ cells and 10⁸ points on ten cores, and less than
/// half of it from the folder. Exit clause: 10 minutes.
pub fn ground_of(
    source: &dyn ohl_pointcloud::PointSource,
    classes: &[u8],
    corridor: &ohl_lidar::Corridor,
    kept: Option<&std::path::Path>,
    step: &mut dyn FnMut(String),
) -> Result<Option<std::sync::Arc<Terrain>>, String> {
    const MOST: std::time::Duration = GROUND_MOST;
    let build = crate::surfaces::LidarBuild::default();
    let t = std::time::Instant::now();
    let by = (Some(build.cell), build.max_edge);
    if let Some(maker) = ohl_io::ground_pieces::Maker::new(source, corridor, classes, by, kept)? {
        let ground = maker
            .ground(&|| t.elapsed() < MOST)
            .map_err(|e| e.to_string())?;
        if let Some(g) = &ground {
            let (made, taken) = maker.counts();
            step(format!(
                "ground: {} triangles from LiDAR in {:.1?}: {made} pieces made, {taken} as made \
                 at an earlier opening",
                g.num_triangles(),
                t.elapsed()
            ));
        }
        return Ok(ground.map(std::sync::Arc::new));
    }
    let budget = ohl_core::budget::Budget::new().time_limit(MOST);
    let mut ground = ohl_lidar::LowestPerCell::new(Some(build.cell));
    let stats = source.visit(Some(corridor), Some(classes), &budget, &mut |x, y, z, _| {
        ground.add(x, y, z);
    })?;
    if ground.points().len() < 3 {
        return Ok(None);
    }
    let read = t.elapsed();
    let t = std::time::Instant::now();
    let g = ground
        .terrain(Some(build.max_edge))
        .map_err(|e| e.to_string())?;
    step(format!(
        "ground: {} points read in {read:.1?}, {} cells, {} triangles in {:.1?}",
        stats.points_read,
        ground.points().len(),
        g.num_triangles(),
        t.elapsed()
    ));
    Ok(Some(std::sync::Arc::new(g)))
}

/// The LiDAR points a box or lasso selected in a view (`picked`: at most
/// one more than a command takes, `total` in it, found in `took`): the
/// Edit window of LiDAR points on them, or why not (none drawn there,
/// too many).
pub fn area_picked(
    r: &mut crate::app::Ready,
    (picked, total, took): (Vec<LidarPoint>, usize, std::time::Duration),
) {
    use ohl_session::points::MAX_ACTION;
    if total == 0 {
        r.status = Some((
            "no LiDAR point drawn in the box (only points drawn can be selected: of a class \
             shown with a colour, within the share and distance drawn)"
                .into(),
            true,
        ));
        return;
    }
    if total > MAX_ACTION {
        r.status = Some((
            format!(
                "{total} LiDAR points in the box: at most {MAX_ACTION} are changed at once — \
                 select a smaller area or hide classes"
            ),
            true,
        ));
        return;
    }
    let started = std::time::Instant::now();
    match PointsForm::of(&r.model, &picked) {
        Ok(f) => {
            r.status = Some((
                format!(
                    "{total} LiDAR points selected in {took:.1?}, found as stored in {:.1?}",
                    started.elapsed()
                ),
                false,
            ));
            log::info!(
                "{total} LiDAR points selected in {took:.1?}, found as stored in {:.1?}",
                started.elapsed()
            );
            r.editor = Some(crate::editors::Form::Points(f));
        }
        Err(e) => r.status = Some((e, true)),
    }
}

/// The ground was not built: said; where the project has none yet, what
/// needs it stays refused with the reason, never run without it.
fn not_built(r: &mut crate::app::Ready, why: String) {
    // (Asked for again meanwhile: that one is waited for.)
    if r.model.ground_wait.is_some() && !r.lidar_ground_again {
        r.model.ground_wait = Some(crate::model::GroundWait::Failed(why.clone()));
    }
    r.status = Some((format!("ground from LiDAR not built: {why}"), true));
}

/// Why no piece is made any more of a ground begun before its points
/// changed.
const BEING_MADE_AGAIN: &str = "the ground is being made again: its points changed meanwhile";

/// The ground built from the LiDAR points is built again, the one there
/// being of other points (`why`).
///
/// The one there is drawn until the new one comes. What computes with the
/// ground waits for the new one (Run greyed, with the reason), as at the
/// opening: a piece still to be made would now fail, and a ground made whole
/// would give a result of points no longer there without a word (2026-12-28:
/// only the ground in pieces was waited for).
fn make_ground_again(r: &mut crate::app::Ready, why: &str) {
    r.lidar_ground_again = true;
    r.lidar_ground_for.outdated = true;
    r.model.ground_wait = Some(crate::model::GroundWait::Making);
    if let Some(g) = &r.model.ground {
        g.close(why);
    }
    r.drawings.invalidate_preview();
}

/// Another class scheme is in use; `was`: the classes that were the ground.
/// Where they are others now, the ground built from the LiDAR points is
/// built again from them (2026-12-26: it stayed that of the classes before).
pub fn scheme_changed(r: &mut crate::app::Ready, was: &[u8]) {
    if r.model.ground_from_lidar
        && r.model.ground_source.is_empty()
        && r.model.scheme.codes_with_role("ground") != was
    {
        make_ground_again(
            r,
            "the ground is of other LiDAR classes now, and is being made again",
        );
    }
}

/// Every frame: after points changed, the 3D view and the profile read
/// them again, the clearances are checked again (when checked after every
/// edit), and the ground built from the cloud is built again in the
/// background when ground points changed; its answer taken. While LiDAR
/// points are edited (the tool held, its window or a window of points
/// open) a click in the 3D view does not capture the mouse. `editor_open`:
/// an object's window was open when the frame began (it takes Escape
/// first).
pub fn frame(ctx: &egui::Context, r: &mut crate::app::Ready, editor_open: bool) {
    use crate::scene::Layer;
    let _span = crate::perf::span("lidar and ground");
    crate::cloud_counts::frame(ctx, r);
    run_frame(ctx, r);
    crate::lidar_window::frame(ctx, r, editor_open);
    // A box or lasso drawn in a view: its points in the Edit window.
    for picked in [r.view3d.area_picked.take(), r.profile.area_picked.take()]
        .into_iter()
        .flatten()
    {
        area_picked(r, picked);
    }
    r.view3d.no_capture = r.hotbar.tool() == crate::tools::Tool::LidarEdit
        || r.lidar_window.is_some()
        || matches!(r.editor, Some(crate::editors::Form::Points(_)));
    let ground_changed = r.model.ground_points_changed();
    if let Some(changed) = r.model.points_changed.take() {
        // A point selected follows.
        for (from, to) in &changed.moved {
            if r.selection == Selection::LidarPoint(*from) {
                r.selection = Selection::LidarPoint(*to);
            }
        }
        // A point withheld is no longer there to select.
        if changed
            .gone
            .iter()
            .any(|p| r.selection == Selection::LidarPoint(*p))
        {
            r.selection = Selection::None;
        }
        r.view3d.recolor_points();
        r.profile.invalidate();
        r.xsections.invalidate_points();
        r.clearances.stale = true;
        if ground_changed {
            make_ground_again(
                r,
                "the LiDAR points changed, and their ground is being made again",
            );
        }
    }
    // No ground at all (the active surface deleted, a class scheme with
    // ground classes chosen, ground points classified): built from the
    // LiDAR ground classes, once for each revision of the ground points
    // and set of ground classes.
    // (None is made of a part of the points while they are imported: it is
    // made once they are read.)
    if r.model.ground.is_some() {
        r.lidar_ground_tried = None;
    } else if r.model.points_written != Some(crate::cloud_watch::PointsWritten::Importing)
        && r.model.ground_source.is_empty()
        && r.model.cloud.is_some()
    {
        let tried = (
            r.model.revisions.ground_points,
            r.model.scheme.codes_with_role("ground"),
        );
        if !tried.1.is_empty() && r.lidar_ground_tried.as_ref() != Some(&tried) {
            r.lidar_ground_tried = Some(tried);
            r.lidar_ground_again = true;
            // (Waited for, so that nothing runs as if there were none; not
            // where the points' file is gone: nothing is made then.)
            let there = |spec: &String| ohl_lidar::cloud_spec(spec).0.is_file();
            if r.model.cloud.as_ref().is_some_and(there) {
                r.model.ground_wait = Some(crate::model::GroundWait::Making);
            }
        }
    }
    // The ground built again (once the build under way, if any, is done:
    // it read the points before this change).
    // (After the index of the blocks, where that is being made: each
    // would look over every block without it.)
    if r.lidar_ground_again
        && !r.lidar_ground.running()
        && r.model.index_being_made().is_none()
        && let Some(spec) = r.model.cloud.clone()
    {
        r.lidar_ground_again = false;
        let ground: Vec<u8> = r.model.scheme.codes_with_role("ground");
        // (What the routes worked on hold is worked out with it: 0.2 s of a
        // frame on a country, the first time.)
        let model = r.model.shared_copy();
        let corridor = r.model.sources.corridor;
        let routes = r.model.work_routes.clone();
        let stop = r.lidar_ground_for.stop.0.clone();
        let room = Room::now();
        r.lidar_ground_for.room = room;
        r.lidar_ground.start(ctx, move || {
            let on = model.scope_kept();
            let line = model.line.clone();
            drop(model);
            let boxes = span_boxes(&line, on.as_deref().map(|s| &s.sections));
            let corridor = ohl_lidar::Corridor::along_spans(&line, corridor);
            ground_asked(&spec, &ground, &corridor, &boxes, routes, room, &stop)
        });
    }
    // A surface became the ground, or the points' ground is there: nothing
    // waits any more.
    // (One in pieces: when those near the routes worked on are there.)
    // (Not one of points changed since: until the one made after is there.)
    if !r.model.ground_source.is_empty() {
        r.model.ground_wait = None;
        r.lidar_ground_for.outdated = false;
    } else if !r.lidar_ground_for.outdated && r.model.ground.as_ref().is_some_and(|g| !g.is_part())
    {
        r.model.ground_wait = None;
    }
    // The tiles of a ground no longer there hold its memory: let go (off
    // the window's thread on a large line, as the chunk indexes are: a
    // ground of a hundred pieces holds some 0.9 GB).
    if let Some(t) = &r.model.ground_tiles
        && !r
            .model
            .ground
            .as_ref()
            .is_some_and(|g| std::sync::Arc::ptr_eq(g, &t.whole))
    {
        crate::off_thread::dropped(r.model.ground_tiles.take());
    }
    // The ground with the pieces far from the routes now worked on let go,
    // before those near them are made: taken at once (what was drawn of
    // those let go goes with them), what needs the ground still waiting.
    if let Some(first) = &r.lidar_ground_for.first {
        match first.try_recv() {
            Ok(GroundMade {
                tiles: Some(tiles), ..
            }) if r.model.ground_source.is_empty() => {
                let whole = tiles.whole.clone();
                if r.lidar_ground_for.outdated {
                    whole.close(BEING_MADE_AGAIN);
                }
                crate::off_thread::dropped((
                    r.model.ground.replace(whole),
                    r.model.ground_tiles.replace(tiles),
                ));
                r.view3d
                    .dirty
                    .extend([Layer::Ground, Layer::GroundLines, Layer::Alignment]);
                r.xsections.invalidate();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            _ => r.lidar_ground_for.first = None,
        }
    }
    let running = r.lidar_ground.running();
    r.lidar_ground.poll();
    if running && !r.lidar_ground.running() {
        // Begun before the points or classes it is made of changed: drawn
        // if it is a ground, but what needs the ground goes on waiting for
        // the one asked for since (2026-12-28: this answer ended the wait,
        // and checks ran on the ground of before).
        let before = r.lidar_ground_again;
        match r.lidar_ground.result.take() {
            // Taken unless a surface became the ground meanwhile.
            Some(Ok(GroundMade {
                tiles: Some(tiles),
                refused,
                routes,
                pieces: (there, all),
            })) if r.model.ground_source.is_empty() => {
                let whole = tiles.whole.clone();
                // The ground that was there, with more pieces or with far
                // ones let go (the same answers everywhere): what was
                // worked out on it stays.
                let same = r
                    .model
                    .ground
                    .as_ref()
                    .is_some_and(|g| g.same_ground(&whole));
                r.lidar_ground_for.of = Some((std::sync::Arc::downgrade(&whole), routes));
                r.lidar_ground_for.there = there;
                // (The ground and tiles of before freed off the window's
                // thread.)
                crate::off_thread::dropped((
                    r.model.ground.replace(whole),
                    r.model.ground_tiles.replace(tiles),
                ));
                r.model.ground_from_lidar = true;
                r.lidar_ground_for.outdated = before;
                if before {
                    if let Some(g) = &r.model.ground {
                        g.close(BEING_MADE_AGAIN);
                    }
                    r.model.ground_wait = Some(crate::model::GroundWait::Making);
                } else {
                    r.model.ground_wait = refused.clone().map(crate::model::GroundWait::Failed);
                }
                // (It may have no such point any more.)
                if matches!(r.selection, Selection::SurveyPoint(_)) {
                    r.selection = Selection::None;
                }
                // What is drawn from the ground (the line's own drawing is
                // not: the profile takes the ground on its own).
                // (The alignments are draped on the pieces there.)
                r.view3d
                    .dirty
                    .extend([Layer::Ground, Layer::GroundLines, Layer::Alignment]);
                r.xsections.invalidate();
                if !same {
                    r.model.revisions.ground_made = crate::revision::fresh();
                    r.clearances.stale = true;
                    r.drawings.invalidate_preview();
                }
                r.status = Some(match refused {
                    Some(e) => (format!("ground from LiDAR not built: {e}"), true),
                    None if there < all => (
                        format!(
                            "the ground near the routes worked on was built from the LiDAR \
                             ground classes ({there} of {all} pieces of 1 km; drawn there only)"
                        ),
                        false,
                    ),
                    None => (
                        "the ground was built from the LiDAR ground classes".into(),
                        false,
                    ),
                });
            }
            Some(Ok(GroundMade { tiles: Some(_), .. })) => {}
            // Asked for again meanwhile.
            Some(Ok(GroundMade { tiles: None, .. })) if before => {}
            // Fewer than three cells: a project without a ground. (One of
            // points no longer there goes, 2026-12-28: it stayed the ground
            // of the checks.)
            Some(Ok(GroundMade { tiles: None, .. })) => {
                if no_ground_any_more(r) {
                    r.status = Some((
                        "no ground any more: the LiDAR points hold too few of a ground class"
                            .into(),
                        true,
                    ));
                }
            }
            // What waits for it stays refused, with the reason.
            Some(Err(e)) => not_built(r, e),
            None => not_built(r, "the work stopped".into()),
        }
    }
    r.profile.ground_now(r.model.ground.as_ref());
    pieces_for_the_routes(ctx, r);
    crate::check_ui::tell_ground_waits(ctx, r.model.checks_wait());
}

/// The ground made from the LiDAR points goes, with what was drawn and
/// computed on it; whether there was one.
fn no_ground_any_more(r: &mut crate::app::Ready) -> bool {
    use crate::scene::Layer;
    r.model.ground_wait = None;
    r.lidar_ground_for.outdated = false;
    if !r.model.ground_source.is_empty() || r.model.ground.is_none() {
        return false;
    }
    crate::off_thread::dropped((r.model.ground.take(), r.model.ground_tiles.take()));
    // (Not tried again for the same points.)
    r.lidar_ground_tried = Some((
        r.model.revisions.ground_points,
        r.model.scheme.codes_with_role("ground"),
    ));
    r.model.revisions.ground_made = crate::revision::fresh();
    r.clearances.stale = true;
    r.drawings.invalidate_preview();
    r.view3d
        .dirty
        .extend([Layer::Ground, Layer::GroundLines, Layer::Alignment]);
    r.xsections.invalidate();
    true
}

/// No point cloud is read any more (several now, and none chosen; or none
/// there): the ground made from the points before goes too, and none of them
/// is made any more.
pub(crate) fn no_points_any_more(r: &mut crate::app::Ready) {
    r.lidar_ground.stop();
    r.lidar_ground_again = false;
    no_ground_any_more(r);
}

/// Other routes are worked on than the ground's pieces were made for: those
/// near their spans are made, in the background; what needs the ground
/// waits for them. And a piece that could not be made when it was asked
/// for: what needs the ground is refused, with the reason. The same where
/// the memory for the ground was set anew, or a check made pieces far away
/// beyond what is kept.
fn pieces_for_the_routes(ctx: &egui::Context, r: &mut crate::app::Ready) {
    let (failed, why) = ohl_terrain::pieces::failures();
    let new = failed > r.lidar_ground_for.failed;
    r.lidar_ground_for.failed = failed;
    let room = Room::now();
    // (Every piece there: looked at only where they are too many.)
    let Some(ground) = r
        .model
        .ground
        .clone()
        .filter(|g| g.is_part() || !room.holds(g.pieces().len()))
    else {
        return;
    };
    if r.lidar_ground.running() || r.lidar_ground_again {
        return;
    }
    if new {
        r.model.ground_wait = Some(crate::model::GroundWait::Failed(why));
        r.clearances.stale = true;
    }
    let of = std::sync::Arc::downgrade(&ground);
    let (shown_key, shown) = r.profile.ground_boxes();
    // Pieces made since (a check that reached far, a height asked for):
    // looked at once none came for a while.
    let there = ground.pieces().len();
    let last = r.lidar_ground_for.grown.map(|g| g.0);
    if last.unwrap_or(r.lidar_ground_for.there) != there {
        r.lidar_ground_for.grown = Some((there, std::time::Instant::now()));
    }
    // (Beyond all of the limit: at once. What makes them holds them until
    // it ends, the project no longer.)
    let too_many = there as u64 * PIECE_BYTES > room.kept
        && r.lidar_ground_for.grown.is_some_and(|(_, at)| {
            if !room.holds(there) {
                return true;
            }
            let waits = SETTLED.checked_sub(at.elapsed());
            if let Some(d) = waits {
                ctx.request_repaint_after(d);
            }
            waits.is_none()
        });
    let same = r.lidar_ground_for.room == room
        && r.lidar_ground_for
            .of
            .as_ref()
            .is_some_and(|(g, routes)| g.ptr_eq(&of) && *routes == r.model.work_routes);
    if same && r.lidar_ground_for.shown == shown_key && !too_many {
        return;
    }
    let _s = crate::perf::span("the LiDAR ground: pieces for the routes");
    let routes = r.model.work_routes.clone();
    let on = r.model.scope_kept();
    let boxes = span_boxes_by(
        &r.model.line,
        &r.model.line_index(),
        on.as_deref().map(|s| &s.sections),
    );
    let near = ground.keys_near(&boxes);
    // What the profile shows beyond the limit is not kept: the profile does
    // not ask for it either ([`beyond_the_room`]).
    let mut shown_keys = ground.keys_near(&shown);
    if !room.holds(both(&near, &shown_keys).len()) {
        shown_keys.clear();
    }
    r.lidar_ground_for.shown = shown_key;
    r.lidar_ground_for.room = room;
    r.lidar_ground_for.there = there;
    r.lidar_ground_for.grown = None;
    // Refused already, for these routes and this limit: only the profile
    // shows something else.
    if same
        && !room.holds(near.len())
        && there as u64 * PIECE_BYTES <= room.kept
        && matches!(
            r.model.ground_wait,
            Some(crate::model::GroundWait::Failed(_))
        )
    {
        return;
    }
    if r.model.ground_wait.is_none()
        && ground.missing(&near).is_empty()
        && room.holds(near.len())
        && far_pieces(&ground, &near, &shown_keys, room.kept) == 0
    {
        r.lidar_ground_for.of = Some((of, routes));
        return;
    }
    r.model.ground_wait = Some(crate::model::GroundWait::Making);
    let (tx, rx) = std::sync::mpsc::channel();
    r.lidar_ground_for.first = Some(rx);
    let stop = r.lidar_ground_for.stop.0.clone();
    let ctx2 = ctx.clone();
    r.lidar_ground.start(ctx, move || {
        let send = |made| {
            let _ = tx.send(made);
            ctx2.request_repaint();
        };
        ground_there(ground, &boxes, &shown, routes, room, Some(&send), &stop)
    });
}
