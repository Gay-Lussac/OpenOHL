// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **LiDAR editing window** (O41 phase 2; the tool *Edit LiDAR
//! points* of the Terrain theme): Select, Action, Preview, Apply.
//!
//! - **Select**: a selection as a description ([`ohl_pointcloud::select`])
//!   — areas in plan, their corners clicked on the ground in the 3D view
//!   as it is (decided 2026-11-14: "we could do in 3d from above"; the
//!   plan and profile keep no tool; since 2026-12-15 taking the tool
//!   leaves the camera where it is, *Look down* in the tool's hint turns
//!   it straight down), inside or outside; a
//!   height band above or below a terrain surface; classes, an intensity
//!   range, return numbers; steps added, subtracted, intersected, the
//!   whole inverted. It reaches every point of the cloud, read from the
//!   project file, not only the points drawn.
//! - **Action**: change the class (B1), withhold (B2, delete as
//!   *withheld*, decided 2026-12-08), crop (B3: withhold everything not
//!   selected), restore the withheld points selected.
//! - **Preview**: the points per class and the time the action is
//!   estimated to take, counted in the background (blocks wholly out not
//!   read, wholly in counted from their stored counts). Apply needs a
//!   preview of the selection and action as they are.
//! - **Apply**: the points read again and changed by one action (one undo
//!   step), in the background with progress and Stop from
//!   [`crate::lidar_edit::BACKGROUND`] points on ([`crate::lidar_edit`]).
//!   More than [`MAX_ACTION`] points are split by area into several
//!   actions, each its own undo step, offered and ticked before Apply (O41
//!   question 9, taken as recommended).
//!
//! - **Clean** (O41 phase 3): duplicate points found over the whole
//!   cloud, checked by hand, the exact copies withheld
//!   ([`crate::lidar_clean`]).
//!
//! Taking the tool opens nothing and moves no camera (2026-12-15): its
//! clicks are the first area's corners, and **Enter closes the area and
//! only then opens the window** with it ([`LidarWindow::open`]; fewer than
//! three corners: nothing opens, the status line says why). A box or
//! lasso (Alt + drag) is an area finished already: its points open in the
//! LiDAR points window at once ([`crate::lidar_edit::area_picked`]).
//!
//! Escape steps back one level at a time ([`frame`], 2026-12-14): what
//! lies over the window first (a box or lasso being dragged, a window of
//! LiDAR points, a menu), then the corners being clicked, then the window
//! (closed as Cancel: nothing changes, the tool stays held, the next
//! corners and Enter open it again), then the tool. Enter closes the area
//! being drawn, so it never applies (the action changes up to millions of
//! points: only the button applies it). While the tool is held the mouse
//! is never captured ([`crate::view3d::View3d::no_capture`]): the corners
//! are clicked where the pointer is and the view moves meanwhile.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use eframe::egui;
use ohl_pointcloud::select::{
    Area, Band, Counts, Filter, Of, Op, Picked, Returns, Selection, Step,
};
use ohl_session::Command;
use ohl_session::points::{CloudPoint, MAX_ACTION, PointChange, Watch};
use ohl_terrain::Terrain;

use crate::model::Model;

/// The window's help entry: the tool's section of the Terrain tools page.
pub const HELP: (&str, &str) = ("user-guide/tools-terrain", "edit-lidar-points");

/// The name a band gives the ground (the surface the views and checks
/// use, or the ground built from the LiDAR ground classes).
pub const GROUND: &str = "the ground";

/// What is done to the points selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Their class changed (B1) to this one.
    ChangeClass(u8),
    /// Withheld (B2): kept in the project, gone for every view and check.
    Withhold,
    /// Crop (B3): everything *not* selected withheld.
    Crop,
    /// The withheld points selected restored.
    Restore,
}

impl Action {
    /// In words, as the window names it.
    pub fn verb(self) -> &'static str {
        match self {
            Action::ChangeClass(_) => "changed the class of",
            Action::Withhold => "withheld",
            Action::Crop => "cropped to the selection, withholding",
            Action::Restore => "restored",
        }
    }
}

/// A preview: what the selection and action held when counted.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    /// The selection and action counted.
    pub of: (Selection, Action),
    /// The counts.
    pub counts: Counts,
    /// How long counting took.
    pub took: Duration,
}

/// What a job in the background gives.
#[derive(Debug)]
pub enum JobOut {
    /// A preview's counts.
    Counted(Counts),
    /// The changes of an action (split into actions when asked), counted.
    Changes(Counts, Vec<Vec<PointChange>>),
}

/// A job in the background: a preview, or the points read for Apply.
#[derive(Debug)]
pub struct Job {
    /// Counting for a preview (else reading for Apply).
    pub preview: bool,
    /// The selection and action it is for.
    pub of: (Selection, Action),
    /// Its progress (points looked at) and Stop.
    pub watch: Watch,
    /// The points looked at in all.
    pub total: u64,
    /// When it started.
    pub started: Instant,
    handle: Option<std::thread::JoinHandle<Result<JobOut, String>>>,
}

/// The LiDAR editing window.
#[derive(Debug, Default)]
pub struct LidarWindow {
    /// The selection.
    pub selection: Selection,
    /// The action (change class, withhold, crop, restore).
    pub action: Option<Action>,
    /// The step whose area the tool's clicks draw (its corners so far in
    /// `corners`).
    pub drawing: Option<usize>,
    /// The corners clicked so far (project coordinates, at the ground).
    pub corners: Vec<[f64; 3]>,
    /// The last preview.
    pub preview: Option<Preview>,
    /// A job running.
    pub job: Option<Job>,
    /// More than [`MAX_ACTION`] points: split into several actions by
    /// area (ticked by the user, said before Apply).
    pub split: bool,
    /// What the last job said; whether it is an error.
    pub status: Option<(String, bool)>,
    /// Its window is shown: from the first area closed by Enter on
    /// (before, the tool's corners are clicked with no window open).
    pub open: bool,
    /// The Clean section (duplicate points).
    pub clean: crate::lidar_clean::Clean,
}

/// What the window asks the application for.
#[derive(Debug)]
pub enum Asked {
    /// Apply these actions in order (each one undo step): what each does
    /// in words, and its command.
    Apply(Vec<(String, Command)>),
    /// Select these points (a pair of duplicates) and bring the 3D view to
    /// them.
    GoTo(Vec<crate::selection::Selection>),
    /// Close the window.
    Close,
}

/// A terrain surface as a selection's band reads it.
struct Tin(Arc<Terrain>);

impl ohl_pointcloud::select::Surface for Tin {
    fn height(&self, x: f64, y: f64) -> Option<f64> {
        self.0.height(x, y)
    }
}

impl LidarWindow {
    /// A window with one step: inside an area (drawn next), withholding;
    /// not shown until that area is closed.
    pub fn new() -> Self {
        Self {
            selection: Selection {
                steps: vec![Step {
                    op: Op::Add,
                    filter: Filter::default(),
                }],
                invert: false,
            },
            action: Some(Action::Withhold),
            drawing: Some(0),
            ..Self::default()
        }
    }

    /// The window shown at once with its Clean section open (Project ›
    /// Terrain › Find duplicate LiDAR points…, 2026-12-15): one step with
    /// no area and none to draw ("in an area" unticked), withholding. The
    /// tool is not taken and the camera does not move.
    pub fn at_clean() -> Self {
        let mut w = Self::new();
        w.drawing = None;
        w.open = true;
        w.clean.reveal = true;
        w
    }

    /// The window of `r` shown at its Clean section ([`Self::at_clean`]):
    /// one open already keeps its selection (the section opened); one not
    /// shown yet (an area's corners being clicked) gives them up for it.
    pub fn show_clean(r: &mut crate::app::Ready) {
        match &mut r.lidar_window {
            Some(w) if w.open => w.clean.reveal = true,
            w => *w = Some(Self::at_clean()),
        }
        r.status = Some((
            "Find duplicate LiDAR points: the LiDAR points window at Clean — Find duplicates \
             searches the whole cloud"
                .into(),
            false,
        ));
    }

    /// The selection and points the action acts on: crop selects
    /// everything else; a class change leaves the points of the new class
    /// as they are; restore looks at the withheld points.
    pub fn effective(&self) -> (Selection, Of) {
        let mut sel = self.selection.clone();
        match self.action {
            Some(Action::Crop) => {
                sel.invert = !sel.invert;
                (sel, Of::Points)
            }
            Some(Action::ChangeClass(c)) => {
                sel.steps.push(Step {
                    op: Op::Subtract,
                    filter: Filter {
                        classes: Some(vec![c]),
                        ..Filter::default()
                    },
                });
                (sel, Of::Points)
            }
            Some(Action::Restore) => (sel, Of::Withheld),
            _ => (sel, Of::Points),
        }
    }

    /// The preview, when it is of the selection and action as they are.
    pub fn current_preview(&self) -> Option<&Preview> {
        let action = self.action?;
        self.preview
            .as_ref()
            .filter(|p| p.of == (self.selection.clone(), action))
    }

    /// A corner clicked at `at` (the ground under the pointer) for the
    /// area being drawn; refused (said) when none is being drawn.
    pub fn corner(&mut self, at: [f64; 3]) -> Result<(), String> {
        if self.drawing.is_none() {
            return Err(
                "Edit LiDAR points: press Draw at an area in the window to draw its corners".into(),
            );
        }
        self.corners.push(at);
        Ok(())
    }

    /// The area being drawn closed (Enter): its corners into its step
    /// (inside, unless that step's area was outside); refused with fewer
    /// than three corners.
    pub fn close_area(&mut self) -> Result<(), String> {
        let Some(k) = self.drawing else {
            return Ok(());
        };
        if self.corners.len() < 3 {
            return Err(format!(
                "an area needs at least three corners ({} clicked)",
                self.corners.len()
            ));
        }
        let corners: Vec<[f64; 2]> = self.corners.iter().map(|c| [c[0], c[1]]).collect();
        if let Some(s) = self.selection.steps.get_mut(k) {
            let inside = s.filter.area.as_ref().is_none_or(|a| a.inside);
            s.filter.area = Some(Area { corners, inside });
        }
        self.drawing = None;
        self.corners.clear();
        Ok(())
    }

    /// Whether Escape has a drawing to give up: corners clicked, or an
    /// area being drawn again (its step holds one).
    pub fn drawing_to_give_up(&self) -> bool {
        self.drawing.is_some_and(|k| {
            !self.corners.is_empty()
                || self
                    .selection
                    .steps
                    .get(k)
                    .is_some_and(|s| s.filter.area.is_some())
        })
    }

    /// The area being drawn given up (Escape): the corners clicked go, an
    /// area drawn before stays.
    pub fn give_up_drawing(&mut self) {
        self.drawing = None;
        self.corners.clear();
    }

    /// What the 3D view draws: the corners clicked (closed back to the
    /// first), else nothing.
    pub fn draft(&self) -> Vec<[f64; 3]> {
        let mut d = self.corners.clone();
        if d.len() >= 3 {
            d.push(d[0]);
        }
        d
    }

    /// The areas of the steps, drawn while the window is open (closed
    /// polylines at height `z`).
    pub fn areas(&self, z: impl Fn(f64, f64) -> f64) -> Vec<Vec<[f64; 3]>> {
        self.selection
            .steps
            .iter()
            .filter_map(|s| s.filter.area.as_ref())
            .map(|a| {
                let mut l: Vec<[f64; 3]> = a
                    .corners
                    .iter()
                    .map(|c| [c[0], c[1], z(c[0], c[1])])
                    .collect();
                if let Some(f) = l.first().copied() {
                    l.push(f);
                }
                l
            })
            .collect()
    }

    /// Starts counting (`preview`) or reading the points for Apply in the
    /// background: the cloud's file opened on its own thread, the surfaces
    /// of the bands read there.
    pub fn start(&mut self, model: &Model, preview: bool) -> Result<(), String> {
        let action = self.action.ok_or("choose an action")?;
        self.selection.check()?;
        crate::cloud_counts::known(model)?;
        let (file, name) = crate::lidar_edit::cloud_of(model)?;
        let (sel, of) = self.effective();
        let total = match of {
            Of::Points => model.class_counts.iter().map(|c| c.1).sum(),
            Of::Withheld => model.withheld_counts.iter().map(|c| c.1).sum(),
        };
        // The surfaces the bands name: the ground held, the others read
        // from the project file on the job's thread.
        let names: Vec<String> = sel.surfaces().into_iter().map(str::to_owned).collect();
        let ground = names.iter().any(|n| n == GROUND);
        if ground && model.ground.is_none() {
            return Err("a band above the ground: the project has no ground".into());
        }
        let held_ground = model.ground.clone().filter(|_| ground);
        let named =
            crate::model::NamedSurfaces::of(model, names.into_iter().filter(|n| n != GROUND));
        let watch = Watch::default();
        let w = watch.clone();
        let cloud = name.unwrap_or_default();
        let split = self.split;
        // (Refused where a piece of the ground could not be made.)
        let handle = std::thread::spawn(move || {
            crate::job::on_ground(|| -> Result<JobOut, String> {
                let mut surfaces: Vec<(String, Tin)> =
                    named.read().into_iter().map(|(n, t)| (n, Tin(t))).collect();
                if let Some(g) = held_ground {
                    surfaces.push((GROUND.to_owned(), Tin(g)));
                }
                for n in sel.surfaces() {
                    if !surfaces.iter().any(|s| s.0 == n) {
                        return Err(format!("the surface {n} of the band could not be read"));
                    }
                }
                let refs: Vec<(&str, &dyn ohl_pointcloud::select::Surface)> = surfaces
                    .iter()
                    .map(|(n, t)| (n.as_str(), t as &dyn ohl_pointcloud::select::Surface))
                    .collect();
                let store = ohl_pointcloud::Store::open(&file).map_err(|e| e.to_string())?;
                let cloud = store
                    .cloud(Some(&cloud).filter(|c| !c.is_empty()).map(String::as_str))
                    .map_err(|e| e.to_string())?;
                let (counts, picked) = store
                    .select(&cloud.name, &sel, &refs, of, !preview, Some(&w))
                    .map_err(|e| e.to_string())?;
                if preview {
                    return Ok(JobOut::Counted(counts));
                }
                let n = counts.total() as usize;
                if n > MAX_ACTION && !split {
                    return Err(format!(
                        "{n} points: more than {MAX_ACTION} in one action — tick the split by area"
                    ));
                }
                Ok(JobOut::Changes(
                    counts,
                    split_changes(&picked, action, MAX_ACTION),
                ))
            })
        });
        self.job = Some(Job {
            preview,
            of: (self.selection.clone(), action),
            watch,
            total,
            started: Instant::now(),
            handle: Some(handle),
        });
        self.status = None;
        Ok(())
    }

    /// A job done: taken (a preview kept; the actions of Apply asked for).
    fn poll(&mut self, cloud: &str) -> Option<Asked> {
        let done = self.job.as_ref()?.handle.as_ref()?.is_finished();
        if !done {
            return None;
        }
        let mut job = self.job.take()?;
        let out = job
            .handle
            .take()?
            .join()
            .unwrap_or_else(|_| Err("the selection failed".into()));
        let took = job.started.elapsed();
        match out {
            Ok(JobOut::Counted(counts)) => {
                log::info!(
                    "LiDAR editing: preview of {} points in {took:.2?} ({} blocks read, {} whole, {} skipped)",
                    counts.total(),
                    counts.blocks_read,
                    counts.blocks_whole,
                    counts.blocks_skipped
                );
                self.preview = Some(Preview {
                    of: job.of,
                    counts,
                    took,
                });
                None
            }
            Ok(JobOut::Changes(counts, actions)) => {
                let (sel, action) = job.of;
                if actions.is_empty() {
                    self.status = Some(("no point selected: nothing to apply".into(), true));
                    return None;
                }
                let k = actions.len();
                let mut out = Vec::with_capacity(k);
                for (i, changes) in actions.into_iter().enumerate() {
                    let n = changes.len();
                    let part = if k > 1 {
                        format!(" (part {} of {k})", i + 1)
                    } else {
                        String::new()
                    };
                    let what = format!(
                        "{} {n} LiDAR points of {cloud}{part}: {}",
                        action.verb(),
                        sel.describe()
                    );
                    match ohl_session::points::action(cloud, changes) {
                        Ok(c) => out.push((what, c)),
                        Err(e) => {
                            self.status = Some((e, true));
                            return None;
                        }
                    }
                }
                log::info!(
                    "LiDAR editing: {} points read for {k} action(s) in {took:.2?}",
                    counts.total()
                );
                self.preview = None;
                Some(Asked::Apply(out))
            }
            Err(e) => {
                let e = if ohl_pointcloud::edit::Watch::stopped(&e) {
                    "stopped: nothing was changed".to_owned()
                } else {
                    e
                };
                self.status = Some((e, true));
                None
            }
        }
    }
}

/// The changes of `action` on the points `picked`, in actions of at most
/// `per` points: block by block (by chunk: the actions split the cloud by
/// area), each block's points from the highest index down (each found at
/// its index as it is taken out).
pub fn split_changes(picked: &[Picked], action: Action, per: usize) -> Vec<Vec<PointChange>> {
    let mut all: Vec<PointChange> = Vec::new();
    for p in picked {
        for (i, sp) in p.points.iter().rev() {
            let to = match action {
                Action::ChangeClass(c) => ohl_pointcloud::edit::StoredPoint { class: c, ..*sp },
                Action::Withhold | Action::Crop => ohl_pointcloud::edit::StoredPoint {
                    withheld: true,
                    ..*sp
                },
                Action::Restore => ohl_pointcloud::edit::StoredPoint {
                    withheld: false,
                    ..*sp
                },
            };
            if to != *sp {
                all.push(PointChange {
                    from: CloudPoint::of(sp, Some(*i)),
                    to: CloudPoint::of(&to, None),
                });
            }
        }
    }
    if all.is_empty() {
        return Vec::new();
    }
    all.chunks(per.max(1))
        .map(<[PointChange]>::to_vec)
        .collect()
}

/// The class's number and name in the scheme.
fn class_text(model: &Model, code: u8) -> String {
    match model.scheme.class(code) {
        Some(d) => format!("{code} {}", d.name),
        None => format!("{code} (not in the scheme)"),
    }
}

/// The classes the window offers: the scheme's and those in the cloud.
fn classes(model: &Model) -> Vec<u8> {
    let mut c: Vec<u8> = model.scheme.classes.iter().map(|c| c.code).collect();
    c.extend(model.class_counts.iter().map(|c| c.0));
    c.extend(model.withheld_counts.iter().map(|c| c.0));
    c.sort_unstable();
    c.dedup();
    c
}

/// One step's criteria.
fn step_ui(
    ui: &mut egui::Ui,
    k: usize,
    step: &mut Step,
    drawing: &mut Option<usize>,
    corners: &mut Vec<[f64; 3]>,
    model: &Model,
    surfaces: &[String],
) -> bool {
    let mut remove = false;
    let f = &mut step.filter;
    ui.horizontal(|ui| {
        if k == 0 {
            ui.label(egui::RichText::new("Points").strong());
        } else {
            egui::ComboBox::from_id_salt(("lidar-step-op", k))
                .selected_text(step.op.name())
                .show_ui(ui, |ui| {
                    for op in [Op::Add, Op::Subtract, Op::Intersect] {
                        ui.selectable_value(&mut step.op, op, op.name());
                    }
                })
                .response
                .on_hover_text(
                    "add: these points too; subtract: not these; intersect: only those also here",
                );
            ui.label("the points");
        }
        if k > 0
            && ui
                .small_button("×")
                .on_hover_text("remove this step")
                .clicked()
        {
            remove = true;
        }
    });
    // Each criterion on a line, its fields beside it when ticked.
    ui.vertical(|ui| {
        // A1: the area.
        let mut on = f.area.is_some() || *drawing == Some(k);
        if ui
            .checkbox(&mut on, "in an area")
            .on_hover_text(
                "an area in plan: click its corners on the ground in the 3D view, Enter closes it",
            )
            .changed()
        {
            if on {
                *drawing = Some(k);
                corners.clear();
            } else {
                f.area = None;
                if *drawing == Some(k) {
                    *drawing = None;
                    corners.clear();
                }
            }
        }
        ui.horizontal(|ui| {
            if on {
                let mut inside = f.area.as_ref().is_none_or(|a| a.inside);
                ui.radio_value(&mut inside, true, "inside");
                ui.radio_value(&mut inside, false, "outside");
                if let Some(a) = &mut f.area {
                    a.inside = inside;
                }
                if *drawing == Some(k) {
                    ui.label(
                        egui::RichText::new(format!(
                            "drawing: {} corners — Enter closes it, Escape gives it up",
                            corners.len()
                        ))
                        .color(ui.visuals().warn_fg_color),
                    );
                } else {
                    let n = f.area.as_ref().map_or(0, |a| a.corners.len());
                    ui.label(format!("{n} corners"));
                    if ui
                        .button("Draw again")
                        .on_hover_text(
                            "click its corners on the ground in the 3D view, Enter closes it",
                        )
                        .clicked()
                    {
                        *drawing = Some(k);
                        corners.clear();
                    }
                }
            }
        });
        // A4: the height band.
        let mut on = f.band.is_some();
        if ui
            .checkbox(&mut on, "in a height band")
            .on_hover_text("between two heights above (or below) a terrain surface, m")
            .changed()
        {
            f.band = on.then(|| Band {
                surface: surfaces
                    .first()
                    .cloned()
                    .unwrap_or_else(|| GROUND.to_owned()),
                from: 0.0,
                to: 2.0,
            });
        }
        ui.horizontal(|ui| {
            if let Some(b) = &mut f.band {
                ui.add(egui::DragValue::new(&mut b.from).speed(0.1).suffix(" m"));
                ui.label("to");
                ui.add(egui::DragValue::new(&mut b.to).speed(0.1).suffix(" m"));
                ui.label("above");
                egui::ComboBox::from_id_salt(("lidar-band-surface", k))
                    .selected_text(b.surface.clone())
                    .show_ui(ui, |ui| {
                        for s in surfaces {
                            ui.selectable_value(&mut b.surface, s.clone(), s);
                        }
                    });
            }
        });
        // A5: classes.
        let mut on = f.classes.is_some();
        let known = crate::cloud_counts::known(model);
        let tick = ui.add_enabled(
            known.is_ok(),
            egui::Checkbox::new(&mut on, "of the classes"),
        );
        if tick.changed() {
            f.classes = on.then(|| model.class_counts.iter().map(|c| c.0).collect());
        }
        if let Err(why) = known {
            tick.on_disabled_hover_text(why);
        }
        ui.horizontal_wrapped(|ui| {
            if let Some(cs) = &mut f.classes {
                // The classes in the cloud (and any ticked): the
                // scheme's others hold no point.
                let mut shown: Vec<u8> = model
                    .class_counts
                    .iter()
                    .chain(&model.withheld_counts)
                    .map(|c| c.0)
                    .chain(cs.iter().copied())
                    .collect();
                shown.sort_unstable();
                shown.dedup();
                for code in shown {
                    let mut t = cs.contains(&code);
                    if ui.checkbox(&mut t, class_text(model, code)).changed() {
                        if t {
                            cs.push(code);
                            cs.sort_unstable();
                        } else {
                            cs.retain(|c| *c != code);
                        }
                    }
                }
            }
        });
        let mut on = f.intensity.is_some();
        if ui.checkbox(&mut on, "of an intensity").changed() {
            f.intensity = on.then_some((0, u16::MAX));
        }
        ui.horizontal(|ui| {
            if let Some((lo, hi)) = &mut f.intensity {
                ui.add(egui::DragValue::new(lo).range(0..=u16::MAX));
                ui.label("to");
                ui.add(egui::DragValue::new(hi).range(0..=u16::MAX));
                ui.label("(both included)");
            }
        });
        let mut on = f.returns.is_some();
        if ui.checkbox(&mut on, "of the returns").changed() {
            f.returns = on.then_some(Returns::Numbers(1, 1));
        }
        ui.horizontal(|ui| {
            if let Some(r) = &mut f.returns {
                let mut last = *r == Returns::Last;
                ui.radio_value(&mut last, false, "numbers");
                ui.radio_value(&mut last, true, "last of each pulse");
                if last {
                    *r = Returns::Last;
                } else {
                    let (mut lo, mut hi) = match *r {
                        Returns::Numbers(lo, hi) => (lo, hi),
                        Returns::Last => (1, 1),
                    };
                    ui.add(egui::DragValue::new(&mut lo).range(1..=15));
                    ui.label("to");
                    ui.add(egui::DragValue::new(&mut hi).range(1..=15));
                    *r = Returns::Numbers(lo, hi);
                }
            }
        });
    });
    remove
}

/// The window, every frame while it is open: what it asks for.
pub fn ui(ctx: &egui::Context, w: &mut LidarWindow, model: &Model) -> Option<Asked> {
    let cloud = crate::lidar_edit::cloud_of(model).map(|(_, n)| {
        n.unwrap_or_else(|| {
            ohl_pointcloud::Store::open(&model.sources.file)
                .and_then(|s| s.cloud(None))
                .map(|c| c.name)
                .unwrap_or_default()
        })
    });
    let mut asked = w.poll(cloud.as_deref().unwrap_or(""));
    // The Clean section's search, even while the section is closed.
    w.clean.poll(model);
    let mut open = true;
    let mut surfaces: Vec<String> = Vec::new();
    if model.ground.is_some() {
        surfaces.push(GROUND.to_owned());
    }
    surfaces.extend(crate::surfaces::names(model));
    crate::menu::window("Edit LiDAR points")
        .open(&mut open)
        .default_width(520.0)
        .show(ctx, |ui| {
            crate::tool_ui::intro(
                ui,
                "Select points of the whole cloud — by areas in plan, a height band, classes, intensity or returns — then change their class, withhold, crop or restore them.",
                "The selection is a description evaluated against every point stored in the project, not only those drawn: a block of the cloud wholly outside is not read, one wholly inside is taken whole, the others point by point. A point on an area's edge (within half a millimetre) is inside. Withheld points stay in the project, gone for every view and check (each says how many it left out); Edit › Undo restores them. Preview counts the points per class and estimates the time; Apply is one undo step, run in the background with progress and Stop.",
                HELP,
            );
            if let Err(why) = &cloud {
                crate::menu::message(ui, why.clone(), Some(ui.visuals().error_fg_color));
            }
            crate::cloud_counts::said_instead(ui, model);
            let read_only = model.can_edit().err();
            if let Some(why) = &read_only {
                crate::menu::message(ui, format!("Read-only: {why}"), Some(ui.visuals().warn_fg_color));
            }
            let busy = w.job.is_some();
            ui.add_enabled_ui(!busy, |ui| {
                ohl_ui::tool_window::heading(
                    ui,
                    "Select",
                    "Steps in order, from no point: the first step's points, then each next step added, subtracted or intersected. A step holds the points meeting all it ticks (nothing ticked: every point). Invert takes everything else of the cloud.",
                );
                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                    let mut remove = None;
                    let LidarWindow { selection, drawing, corners, .. } = w;
                    for (k, step) in selection.steps.iter_mut().enumerate() {
                        ui.group(|ui| {
                            if step_ui(ui, k, step, drawing, corners, model, &surfaces) {
                                remove = Some(k);
                            }
                        });
                    }
                    if let Some(k) = remove {
                        selection.steps.remove(k);
                        match *drawing {
                            Some(d) if d == k => {
                                *drawing = None;
                                corners.clear();
                            }
                            Some(d) if d > k => *drawing = Some(d - 1),
                            _ => {}
                        }
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("Add a step").on_hover_text("another area, band or filter: added, subtracted or intersected").clicked() {
                        w.selection.steps.push(Step { op: Op::Add, filter: Filter::default() });
                    }
                    ui.checkbox(&mut w.selection.invert, "invert (everything else)");
                });
                ohl_ui::tool_window::heading(
                    ui,
                    "Action",
                    "Change class: the points of the selection get the new class (those of it already stay). Withhold: kept in the project, gone for every view and check. Crop: everything not selected withheld. Restore: the withheld points of the selection back.",
                );
                ui.add_enabled_ui(read_only.is_none(), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let class = match w.action {
                            Some(Action::ChangeClass(c)) => c,
                            _ => model.class_counts.first().map_or(1, |c| c.0),
                        };
                        ui.radio_value(&mut w.action, Some(Action::ChangeClass(class)), "change class to");
                        if let Some(Action::ChangeClass(c)) = &mut w.action {
                            egui::ComboBox::from_id_salt("lidar-new-class")
                                .selected_text(class_text(model, *c))
                                .height(400.0)
                                .show_ui(ui, |ui| {
                                    for code in classes(model) {
                                        ui.selectable_value(c, code, class_text(model, code));
                                    }
                                });
                        }
                        ui.radio_value(&mut w.action, Some(Action::Withhold), "withhold (delete)");
                        ui.radio_value(&mut w.action, Some(Action::Crop), "crop (withhold everything else)");
                        ui.radio_value(&mut w.action, Some(Action::Restore), "restore withheld");
                    });
                });
            });
            ohl_ui::tool_window::heading(
                ui,
                "Preview",
                "Counts the points the action would change, per class, reading the cloud in the background, and estimates the time Apply takes. Apply needs the preview of the selection and action as they are.",
            );
            preview_ui(ui, w, model, cloud.is_ok());
            ui.separator();
            egui::CollapsingHeader::new("Clean")
                .id_salt("lidar-clean")
                .default_open(w.clean.found.is_some() || w.clean.search.is_some())
                .open(std::mem::take(&mut w.clean.reveal).then_some(true))
                .show(ui, |ui| {
                    if let Some(a) = crate::lidar_clean::ui(ui, &mut w.clean, model, read_only.is_none() && cloud.is_ok()) {
                        asked = Some(a);
                    }
                });
            let current = w.current_preview().map(|p| p.counts.total() as usize);
            let why_not = if read_only.is_some() {
                Some("read-only")
            } else if busy {
                Some("wait for the job under way (or Stop it)")
            } else if w.drawing.is_some() {
                Some("close the area being drawn first (Enter)")
            } else if current.is_none() {
                Some("Preview first: the counts and the time are shown before Apply")
            } else if current == Some(0) {
                Some("no point selected")
            } else if current.is_some_and(|n| n > MAX_ACTION) && !w.split {
                Some("more points than one action takes: tick the split by area")
            } else {
                None
            };
            match ohl_ui::tool_window::buttons(ui, "Apply", why_not.is_none(), why_not, ohl_ui::tool_window::Keys::Escape) {
                Some(ohl_ui::tool_window::Pressed::Action) => {
                    if let Err(e) = w.start(model, false) {
                        w.status = Some((e, true));
                    }
                }
                Some(ohl_ui::tool_window::Pressed::Cancel) => asked = Some(Asked::Close),
                None => {}
            }
        });
    if !open {
        asked = Some(Asked::Close);
    }
    if asked.as_ref().is_some_and(|a| matches!(a, Asked::Close)) {
        if let Some(j) = &w.job {
            j.watch.stop.cancel();
        }
        if let Some(s) = &w.clean.search {
            s.watch.stop.cancel();
        }
    }
    asked
}

/// The preview section: Preview (or the job's progress and Stop), the
/// counts per class, the estimate, the split offer.
fn preview_ui(ui: &mut egui::Ui, w: &mut LidarWindow, model: &Model, cloud: bool) {
    if let Some(j) = &w.job {
        let done = j.watch.done.load(Ordering::Relaxed) as f32 / j.total.max(1) as f32;
        ui.horizontal(|ui| {
            ui.label(if j.preview {
                "counting…"
            } else {
                "reading the points for Apply…"
            });
            ui.add(
                egui::ProgressBar::new(done.min(1.0))
                    .show_percentage()
                    .desired_width(200.0),
            );
            if ui
                .add_enabled(!j.watch.stop.is_cancelled(), egui::Button::new("Stop"))
                .on_hover_text("stops it: nothing is changed")
                .clicked()
            {
                j.watch.stop.cancel();
            }
        });
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    } else {
        let waits = crate::cloud_counts::known(model).err();
        let why = if !cloud {
            Some("no point cloud of the project")
        } else if let Some(why) = &waits {
            Some(why.as_str())
        } else if w.action.is_none() {
            Some("choose an action")
        } else if w.drawing.is_some() {
            Some("close the area being drawn first (Enter)")
        } else {
            None
        };
        let b = ui.add_enabled(why.is_none(), egui::Button::new("Preview"));
        let b = match why {
            Some(t) => b.on_disabled_hover_text(t),
            None => b.on_hover_text("count the points per class and estimate the time"),
        };
        if b.clicked()
            && let Err(e) = w.start(model, true)
        {
            w.status = Some((e, true));
        }
    }
    if let Some((s, error)) = &w.status {
        let colour = error.then(|| ui.visuals().error_fg_color);
        crate::menu::message(ui, s.clone(), colour);
    }
    let Some(p) = w.preview.clone() else {
        return;
    };
    let current = w.current_preview().is_some();
    let n = p.counts.total();
    let verb = match p.of.1 {
        Action::ChangeClass(c) => format!("change to class {}", class_text(model, c)),
        Action::Withhold => "are withheld".into(),
        Action::Crop => "are withheld (all not selected)".into(),
        Action::Restore => "are restored".into(),
    };
    let text = format!(
        "{n} points {verb} — Apply {} (counted in {:.1?}: {} blocks read, {} whole, {} skipped)",
        crate::lidar_edit::estimate(n as usize),
        p.took,
        p.counts.blocks_read,
        p.counts.blocks_whole,
        p.counts.blocks_skipped
    );
    if current {
        ui.label(text);
    } else {
        ui.label(egui::RichText::new(format!("{text} — out of date: Preview again")).weak());
    }
    let per: BTreeMap<u8, u64> = p.counts.per_class.clone();
    ui.horizontal_wrapped(|ui| {
        for (c, k) in per {
            ui.label(egui::RichText::new(format!("{}: {k}", class_text(model, c))).small());
        }
    });
    if p.counts.no_surface > 0 {
        let crop = p.of.1 == Action::Crop;
        crate::menu::message(
            ui,
            format!(
                "{} points lie where a band's surface has no height: never in the band{}",
                p.counts.no_surface,
                if crop {
                    " — so a crop withholds them (NOT ON THE SAFE SIDE: real points outside the surface go from every check; safe when the surface covers the corridor, else restore them)"
                } else {
                    ""
                }
            ),
            Some(match crop {
                true => ui.visuals().error_fg_color,
                false => ui.visuals().warn_fg_color,
            }),
        );
    }
    if n as usize > MAX_ACTION {
        let k = (n as usize).div_ceil(MAX_ACTION);
        crate::menu::message(
            ui,
            format!(
                "{n} points: one action changes at most {MAX_ACTION}. Applied split by area into {k} actions, each its own undo step (Stop keeps the actions done)."
            ),
            Some(ui.visuals().warn_fg_color),
        );
        ui.checkbox(
            &mut w.split,
            format!("split into {k} actions ({k} undo steps)"),
        );
    }
}

/// What the status line says when the tool is taken: what to do, since
/// nothing opens and the view stays.
pub const TAKEN: &str = "Edit LiDAR points: click the corners of an area on the ground in the 3D \
     view (the view moves between clicks), then Enter opens the window with it — Look down in \
     the hint below turns the view straight down";

/// Every frame: the corners being clicked (the tool held, no window yet)
/// or the window when open, its area drawn, its keys, what it asks.
///
/// Taking the tool moves no camera and opens nothing; its first click
/// keeps a [`LidarWindow`] not shown yet. Enter closes the area being
/// drawn: the first time, the window opens with it; with fewer than three
/// corners nothing opens and the status line says why. Backspace takes a
/// corner back; the last one taken back, or the tool left, the corners go.
///
/// Escape, one level at a time: it waits while something over the window
/// takes it — a box or lasso being dragged, an object's window open when
/// the frame began (`editor_open`: the LiDAR points of a box), the mouse
/// captured, a menu —; then it gives up the corners being clicked; then
/// it closes the window as Cancel, the tool staying held (the next
/// Escape leaves it, as every tool).
pub fn frame(ctx: &egui::Context, r: &mut crate::app::Ready, editor_open: bool) {
    use crate::tools::Tool;
    let held = r.hotbar.tool() == Tool::LidarEdit;
    if held && !r.lidar_tool_was {
        r.status = Some((TAKEN.into(), false));
    }
    r.lidar_tool_was = held;
    let typing = ctx.egui_wants_keyboard_input();
    let Some(mut w) = r.lidar_window.take() else {
        // No corner clicked yet: Enter says what it needs.
        if held
            && !typing
            && !editor_open
            && !egui::Popup::is_any_open(ctx)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
        {
            r.status = Some((
                "Edit LiDAR points: no corner clicked — click at least three corners of an \
                 area in the 3D view, then Enter opens the window"
                    .into(),
                true,
            ));
        }
        return;
    };
    // The area being drawn: Enter closes it (the first time, the window
    // opens with it), Backspace takes a corner back (not while a field is
    // typed in).
    if w.drawing.is_some() && !ctx.text_edit_focused() {
        let (enter, back) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace),
            )
        });
        if enter {
            match w.close_area() {
                Ok(()) if !w.open => {
                    w.open = true;
                    r.status = Some((
                        "Edit LiDAR points: the area closed, its window open — choose what else \
                         selects the points, Preview, then Apply"
                            .into(),
                        false,
                    ));
                }
                Ok(()) => {}
                Err(e) if !w.open => {
                    r.status = Some((
                        format!(
                            "Edit LiDAR points: {e} — the window opens once the area is closed"
                        ),
                        true,
                    ));
                }
                Err(e) => r.status = Some((format!("Edit LiDAR points: {e}"), true)),
            }
        }
        if back {
            w.corners.pop();
        }
    }
    let waits = editor_open
        || r.view3d.area.is_some()
        || r.profile.area.is_some()
        || r.view3d.captured
        || r.context_menu.is_some()
        || egui::Popup::is_any_open(ctx);
    let mut escape =
        !waits && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    // Not shown yet: its corners go with the last one taken back, the
    // tool left or Escape.
    let mut gone = !w.open && (!held || w.corners.is_empty());
    if escape && w.drawing_to_give_up() {
        w.give_up_drawing();
        escape = false;
        gone |= !w.open;
        r.status = Some((
            if w.open {
                "Edit LiDAR points: the area being drawn given up (Escape again closes the window)"
            } else {
                "Edit LiDAR points: the corners given up (Escape again leaves the tool)"
            }
            .into(),
            false,
        ));
    }
    // Not shown yet (the corners being clicked): no window drawn.
    let asked = if gone || !w.open {
        None
    } else if escape {
        Some(Asked::Close)
    } else {
        ui(ctx, &mut w, &r.model)
    };
    let mut keep = !gone;
    match asked {
        Some(Asked::Close) => {
            if let Some(j) = &w.job {
                j.watch.stop.cancel();
            }
            if let Some(s) = &w.clean.search {
                s.watch.stop.cancel();
            }
            keep = false;
            // The tool stays held (as every tool's window): a click in the
            // 3D view opens the window again, Escape leaves the tool.
            r.status = Some((
                if held {
                    "Edit LiDAR points: closed, nothing changed — click the corners of an area \
                     and press Enter to open it again, Escape leaves the tool"
                } else {
                    "Edit LiDAR points: closed, nothing changed"
                }
                .into(),
                false,
            ));
        }
        Some(Asked::Apply(actions)) => apply(r, actions),
        Some(Asked::GoTo(points)) => {
            r.go_to_all(points);
            // Close enough to tell two points millimetres apart.
            if let Some(c) = &mut r.view3d.camera {
                c.distance = c.distance.min(GO_TO_DISTANCE);
            }
        }
        None => {}
    }
    let draft = if keep { w.draft() } else { Vec::new() };
    let areas = if keep {
        let model = &r.model;
        w.areas(|x, y| model.ground_at(x, y).unwrap_or(model.origin[2]))
    } else {
        Vec::new()
    };
    if r.view3d.lidar_areas != areas
        || (r.new_alignment.is_empty()
            && r.chain.is_empty()
            && r.view3d.draft != draft
            && (keep || !r.view3d.draft.is_empty()))
    {
        if r.new_alignment.is_empty() && r.chain.is_empty() {
            r.view3d.draft = draft;
        }
        r.view3d.lidar_areas = areas;
        r.view3d.dirty.insert(crate::scene::Layer::Draft);
    }
    if keep {
        r.lidar_window = Some(w);
    }
}

/// How far the camera stands from a pair of duplicates gone to, m.
pub const GO_TO_DISTANCE: f64 = 3.0;

/// The camera's pitch looking straight down (Look down in the tool's hint): as far as it turns
/// ([`ohl_render::Camera::orbit`] keeps it below 1.55 rad, 88.8°).
pub const STRAIGHT_DOWN: f64 = 1.55;

/// The actions asked applied, in order: in the background (progress,
/// Stop) when large and not joined to a server, else one by one.
fn apply(r: &mut crate::app::Ready, actions: Vec<(String, Command)>) {
    let n: usize = actions
        .iter()
        .map(|a| ohl_session::points::points_in(&a.1))
        .sum();
    let what = actions.first().map(|a| a.0.clone()).unwrap_or_default();
    let background = actions
        .iter()
        .any(|a| crate::lidar_edit::in_background(&r.model, &a.1));
    if background {
        let kind = crate::lidar_edit::RunKind::DoAll(actions);
        if let Err(e) = crate::lidar_edit::start(r, what, kind, n) {
            r.status = Some((e, true));
        }
        return;
    }
    let k = actions.len();
    for (i, (what, command)) in actions.into_iter().enumerate() {
        if !r.perform(crate::edit::Action::Command { what, command }) {
            if i > 0 {
                r.status = Some((
                    format!("{i} of {k} actions applied; the next was refused (see above)"),
                    true,
                ));
            }
            return;
        }
    }
}
