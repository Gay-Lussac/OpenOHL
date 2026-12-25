// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **Clean** section of the LiDAR editing window (O41 phase 3, C1):
//! duplicate points found over the whole cloud
//! ([`ohl_pointcloud::dedup`]; decided 2026-12-08: "duplicates within
//! 5 mm, the first imported kept, same-place points of another class
//! reported only").
//!
//! *Find duplicates* reads every block of the cloud in the background
//! (progress, Stop) and shows the points per kind and class — exact
//! copies, same place with another class, near within 5 mm — and pairs
//! to look at: each row's ⤴ selects both points and brings the 3D view
//! to them, so the result can be checked by hand before anything is
//! changed (asked 2026-11-14: "also a duplicate detection then I'll
//! validate it before moving forward with it"). *Withhold the exact
//! copies* is then one action (one undo step; above
//! [`MAX_ACTION`] points split by area, ticked first, as the window's
//! Apply is), the first imported point of each place kept. The other
//! kinds are reported only. A result is out of date once the cloud's
//! points change (counts per class or withheld): Find again.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use eframe::egui;
use ohl_pointcloud::CloudInfo;
use ohl_pointcloud::dedup::{Example, Kind, NEAR, Report};
use ohl_pointcloud::select::Picked;
use ohl_session::points::{MAX_ACTION, Watch};

use crate::lidar_window::{Action, Asked};
use crate::model::Model;

/// Seconds a million points take to look through (measured 2026-12-13:
/// 0.05 s, 0.3 s the first time after opening, the file read from disk;
/// the latter taken; the estimate shown
/// before Find).
pub const SECONDS_PER_MILLION: f64 = 0.3;

/// A cloud's points per class and withheld points per class.
pub type CloudCounts = (Vec<(u8, u64)>, Vec<(u8, u64)>);

/// What a search's thread gives: the report, the exact copies, the cloud.
type Searched = Result<(Report, Vec<Picked>, CloudInfo), String>;

/// What a search found.
#[derive(Debug, Clone)]
pub struct Found {
    /// The counts and pairs.
    pub report: Report,
    /// The exact copies, block by block (what the action withholds).
    pub copies: Vec<Picked>,
    /// The cloud searched.
    pub cloud: CloudInfo,
    /// How long it took.
    pub took: Duration,
    /// The cloud's counts when found (points, withheld): out of date when
    /// they change.
    pub of: CloudCounts,
}

/// A search running in the background.
#[derive(Debug)]
pub struct Search {
    /// Progress (points looked at) and Stop.
    pub watch: Watch,
    /// The cloud's points.
    pub total: u64,
    /// When it started.
    pub started: Instant,
    handle: Option<std::thread::JoinHandle<Searched>>,
}

/// The section's state.
#[derive(Debug, Default)]
pub struct Clean {
    /// A search running.
    pub search: Option<Search>,
    /// The last result.
    pub found: Option<Found>,
    /// More than [`MAX_ACTION`] copies: split into several actions by
    /// area (ticked).
    pub split: bool,
    /// What the last search or action said; whether it is an error.
    pub status: Option<(String, bool)>,
    /// The section is to open (a search started while it was closed).
    pub reveal: bool,
}

/// The estimate of a search over `n` points, in words.
pub fn estimate(n: u64) -> String {
    let s = n as f64 / 1e6 * SECONDS_PER_MILLION;
    if s < 1.0 {
        "under a second".into()
    } else {
        format!("about {s:.0} s")
    }
}

impl Clean {
    /// Starts a search of the model's cloud in the background.
    pub fn start(&mut self, model: &Model) -> Result<(), String> {
        crate::cloud_counts::known(model)?;
        let (file, name) = crate::lidar_edit::cloud_of(model)?;
        let watch = Watch::default();
        let w = watch.clone();
        let handle = std::thread::spawn(move || {
            let store = ohl_pointcloud::Store::open(&file).map_err(|e| e.to_string())?;
            let cloud = store.cloud(name.as_deref()).map_err(|e| e.to_string())?;
            let (r, copies) = store
                .duplicates(&cloud.name, NEAR, true, Some(&w))
                .map_err(|e| e.to_string())?;
            Ok((r, copies, cloud))
        });
        self.search = Some(Search {
            watch,
            total: model.class_counts.iter().map(|c| c.1).sum(),
            started: Instant::now(),
            handle: Some(handle),
        });
        self.status = None;
        self.reveal = true;
        Ok(())
    }

    /// A search done: its result kept (every frame while the window is
    /// open).
    pub fn poll(&mut self, model: &Model) {
        let done = self
            .search
            .as_ref()
            .and_then(|s| s.handle.as_ref())
            .is_some_and(|h| h.is_finished());
        if !done {
            return;
        }
        let Some(mut s) = self.search.take() else {
            return;
        };
        let out = s
            .handle
            .take()
            .map(|h| h.join().unwrap_or_else(|_| Err("the search failed".into())));
        match out {
            Some(Ok((report, copies, cloud))) => {
                let took = s.started.elapsed();
                log::info!(
                    "LiDAR duplicates: {} points in {took:.2?}: {} exact copies, {} same place \
                     another class, {} near",
                    report.points,
                    report.total(Kind::Exact),
                    report.total(Kind::OtherClass),
                    report.total(Kind::Near)
                );
                self.found = Some(Found {
                    report,
                    copies,
                    cloud,
                    took,
                    of: (model.class_counts.clone(), model.withheld_counts.clone()),
                });
            }
            Some(Err(e)) => {
                let e = if Watch::stopped(&e) {
                    "stopped: nothing found, nothing changed".to_owned()
                } else {
                    e
                };
                self.status = Some((e, true));
            }
            None => {}
        }
    }

    /// Whether the result is of the cloud as it is.
    pub fn current(&self, model: &Model) -> bool {
        self.found
            .as_ref()
            .is_some_and(|f| f.of == (model.class_counts.clone(), model.withheld_counts.clone()))
    }

    /// The actions withholding the exact copies found (several when split
    /// by area), each with its words.
    pub fn actions(&self) -> Result<Vec<(String, ohl_session::Command)>, String> {
        let f = self.found.as_ref().ok_or("Find duplicates first")?;
        let n = f.report.total(Kind::Exact) as usize;
        if n == 0 {
            return Err("no exact copies to withhold".into());
        }
        if n > MAX_ACTION && !self.split {
            return Err(format!(
                "{n} copies: more than {MAX_ACTION} in one action — tick the split by area"
            ));
        }
        let parts = crate::lidar_window::split_changes(&f.copies, Action::Withhold, MAX_ACTION);
        let k = parts.len();
        parts
            .into_iter()
            .enumerate()
            .map(|(i, changes)| {
                let part = if k > 1 {
                    format!(" (part {} of {k})", i + 1)
                } else {
                    String::new()
                };
                let what = format!(
                    "withheld {} exact duplicate LiDAR points of {}{part} (the first imported of \
                     each place kept)",
                    changes.len(),
                    f.cloud.name
                );
                ohl_session::points::action(&f.cloud.name, changes).map(|c| (what, c))
            })
            .collect()
    }
}

/// A pair's points as the views select them (mm from the model's
/// origin, class).
pub fn pair(model: &Model, cloud: &CloudInfo, e: &Example) -> Vec<crate::selection::Selection> {
    let q = |p: &ohl_pointcloud::edit::StoredPoint| {
        let at = p.position(cloud);
        let mm = |k: usize| ((at[k] - model.origin[k]) * 1000.0).round() as i32;
        crate::selection::Selection::LidarPoint(([mm(0), mm(1), mm(2)], p.class))
    };
    vec![q(&e.a), q(&e.b)]
}

/// The class's number and name in the scheme.
fn class_text(model: &Model, code: u8) -> String {
    match model.scheme.class(code) {
        Some(d) => format!("{code} {}", d.name),
        None => format!("{code} (not in the scheme)"),
    }
}

/// The section, every frame: what it asks for.
pub fn ui(ui: &mut egui::Ui, c: &mut Clean, model: &Model, editable: bool) -> Option<Asked> {
    let mut asked = None;
    ohl_ui::tool_window::heading(
        ui,
        "Clean: duplicate points",
        "Over the whole cloud, block by block. Exact duplicates (same stored coordinates and class): the first imported point of each place is kept, the copies can be withheld. Same place with another class, and near points of one class within 5 mm: reported only (which class is right is not for a rule to decide; overlapping flight strips are real data). Check the pairs by hand (⤴) before withholding.",
    );
    let points: u64 = model.class_counts.iter().map(|c| c.1).sum();
    if let Some(s) = &c.search {
        let done = s.watch.done.load(Ordering::Relaxed) as f32 / s.total.max(1) as f32;
        ui.horizontal(|ui| {
            ui.label("finding duplicates…");
            ui.add(
                egui::ProgressBar::new(done.min(1.0))
                    .show_percentage()
                    .desired_width(200.0),
            );
            if ui
                .add_enabled(!s.watch.stop.is_cancelled(), egui::Button::new("Stop"))
                .on_hover_text("stops it: nothing is found, nothing changed")
                .clicked()
            {
                s.watch.stop.cancel();
            }
        });
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    } else if !crate::cloud_counts::said_instead(ui, model) {
        ui.horizontal(|ui| {
            if ui
                .button("Find duplicates")
                .on_hover_text(format!(
                    "reads all {points} points in the background ({}); changes nothing",
                    estimate(points)
                ))
                .clicked()
                && let Err(e) = c.start(model)
            {
                c.status = Some((e, true));
            }
            ui.label(egui::RichText::new(format!("{points} points: {}", estimate(points))).weak());
        });
    }
    if let Some((s, error)) = &c.status {
        let colour = error.then(|| ui.visuals().error_fg_color);
        crate::menu::message(ui, s.clone(), colour);
    }
    let current = c.current(model);
    let Some(f) = &c.found else {
        return None;
    };
    let r = &f.report;
    let line = format!(
        "{} points looked at in {:.1?} ({} chunks; {} near a chunk's edge compared across it)",
        r.points, f.took, r.chunks, r.border
    );
    if current {
        ui.label(egui::RichText::new(line).small());
    } else {
        ui.label(
            egui::RichText::new(format!(
                "{line} — out of date: the points changed, Find again"
            ))
            .small()
            .weak(),
        );
    }
    // Points per kind and class.
    let mut classes: Vec<u8> = r
        .exact
        .keys()
        .chain(r.other_class.keys())
        .chain(r.near.keys())
        .copied()
        .collect();
    classes.sort_unstable();
    classes.dedup();
    egui::Grid::new("lidar-duplicates")
        .striped(true)
        .num_columns(4)
        .show(ui, |ui| {
            ui.strong("class");
            ui.strong("exact copies")
                .on_hover_text("same stored coordinates and class: withheld by the action, the first imported of each place kept");
            ui.strong("same place, another class")
                .on_hover_text("reported only");
            ui.strong(format!("near, within {:.0} mm", r.tolerance * 1000.0))
                .on_hover_text("same class, not at the same place: reported only");
            ui.end_row();
            for k in &classes {
                ui.label(class_text(model, *k));
                for kind in [Kind::Exact, Kind::OtherClass, Kind::Near] {
                    ui.label(r.of(kind).get(k).copied().unwrap_or(0).to_string());
                }
                ui.end_row();
            }
            ui.strong("all");
            for kind in [Kind::Exact, Kind::OtherClass, Kind::Near] {
                ui.strong(r.total(kind).to_string());
            }
            ui.end_row();
        });
    if !r.examples.is_empty() {
        egui::CollapsingHeader::new(format!("Pairs to look at ({})", r.examples.len()))
            .id_salt("lidar-duplicate-pairs")
            .default_open(true)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(160.0)
                    .id_salt("lidar-duplicate-pairs-scroll")
                    .show(ui, |ui| {
                        for e in &r.examples {
                            ui.horizontal(|ui| {
                                if ui
                                    .small_button("⤴")
                                    .on_hover_text(
                                        "select both points, the 3D view brought to them",
                                    )
                                    .clicked()
                                {
                                    asked = Some(Asked::GoTo(pair(model, &f.cloud, e)));
                                }
                                let p = e.a.position(&f.cloud);
                                let classes = if e.a.class == e.b.class {
                                    class_text(model, e.a.class)
                                } else {
                                    format!(
                                        "{} / {}",
                                        class_text(model, e.a.class),
                                        class_text(model, e.b.class)
                                    )
                                };
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{}: {classes}, {:.1} mm apart, at {:.2}, {:.2}, {:.2}",
                                        e.kind.name(),
                                        e.distance(&f.cloud) * 1000.0,
                                        p[0],
                                        p[1],
                                        p[2]
                                    ))
                                    .small(),
                                );
                            });
                        }
                    });
            });
    }
    let n = r.total(Kind::Exact) as usize;
    if n > MAX_ACTION {
        let k = n.div_ceil(MAX_ACTION);
        crate::menu::message(
            ui,
            format!(
                "{n} copies: one action withholds at most {MAX_ACTION}. Withheld split by area into {k} actions, each its own undo step."
            ),
            Some(ui.visuals().warn_fg_color),
        );
        ui.checkbox(
            &mut c.split,
            format!("split into {k} actions ({k} undo steps)"),
        );
    }
    let why_not = if !editable {
        Some("read-only")
    } else if !current {
        Some("out of date: Find again")
    } else if n == 0 {
        Some("no exact copies")
    } else if n > MAX_ACTION && !c.split {
        Some("more copies than one action takes: tick the split by area")
    } else {
        None
    };
    ui.horizontal(|ui| {
        let b = ui.add_enabled(
            why_not.is_none(),
            egui::Button::new(format!("Withhold the {n} exact copies")),
        );
        let b = match why_not {
            Some(t) => b.on_disabled_hover_text(t),
            None => b.on_hover_text(
                "one undo step; the first imported point of each place kept; restorable",
            ),
        };
        if b.clicked() {
            match c.actions() {
                Ok(a) => asked = Some(Asked::Apply(a)),
                Err(e) => c.status = Some((e, true)),
            }
        }
        if n > 0 {
            ui.label(
                egui::RichText::new(crate::lidar_edit::estimate(n))
                    .small()
                    .weak(),
            );
        }
    });
    if matches!(asked, Some(Asked::Apply(_))) {
        // Applied: the result describes the cloud before.
        c.found = None;
        c.status = Some((
            format!("{n} exact copies sent to be withheld (one undo step): Find again to check"),
            false,
        ));
    }
    asked
}
