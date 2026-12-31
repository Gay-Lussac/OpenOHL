// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Project › Terrain › **Contour lines** (O37 part 2): the contour lines
//! of the ground (or of another surface shown) every interval, every n-th
//! an index contour, drawn in the plan (the **Contour lines** layer) and
//! written as DXF or a zipped shapefile with their heights.
//!
//! A drawing only, never an input to a check: the lines are where the
//! levels cut the surface's triangles ([`ohl_terrain::contours`]), made in
//! the background and kept per surface and settings ([`Contours::frame`]);
//! made again only when the surface or the settings change. The plan draws
//! a thinned copy where the view is zoomed out (points closer than a
//! pixel or so left out, [`THINNING`]): only the drawing is coarsened,
//! never a height, and the files hold every point.

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Weak};

use eframe::egui;
use ohl_terrain::Terrain;
use ohl_terrain::contours::Contour;

use crate::model::Model;

/// The window's section of the manual.
pub const HELP: (&str, &str) = ("user-guide/terrain-surfaces", "contour-lines");

/// The thinning of the plan's copies, m: each keeps the points at least
/// this far from the last kept (and every line's ends). The plan draws the
/// coarsest whose step is under 1.5 pixels.
pub const THINNING: [f64; 4] = [0.5, 2.0, 8.0, 32.0];

/// The settings (this user's, for the session).
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Levels every this many metres.
    pub interval: f64,
    /// Every n-th level an index contour (0: none).
    pub index_every: u32,
    /// The surface: empty for the ground, else a surface shown by name.
    pub surface: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            interval: 1.0,
            index_every: 5,
            surface: String::new(),
        }
    }
}

/// The contour lines made, with their plan copies.
#[derive(Debug)]
pub struct Drawn {
    /// The surface they are of (made again when it is another; not held:
    /// the lines hidden, a ground replaced would stay in memory).
    pub terrain: Weak<Terrain>,
    /// Its name in words (the ground, or a surface's name).
    pub label: String,
    /// The settings they were made with.
    pub interval: f64,
    /// Every n-th an index contour.
    pub index_every: u32,
    /// Every line, every point.
    pub lines: Vec<Contour>,
    /// Each line's plan extent.
    pub extents: Vec<[f64; 4]>,
    /// The thinned copies, one per [`THINNING`] step: each line's points.
    pub thinned: Vec<Vec<Vec<[f64; 2]>>>,
    /// The time to make them, s.
    pub seconds: f64,
}

/// `points` keeping those at least `step` from the last kept, and the
/// last.
fn thin(points: &[[f64; 2]], step: f64) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::new();
    for (k, p) in points.iter().enumerate() {
        let far = out
            .last()
            .is_none_or(|q| (p[0] - q[0]).hypot(p[1] - q[1]) >= step);
        if far || k + 1 == points.len() {
            out.push(*p);
        }
    }
    out
}

impl Drawn {
    /// The contours of `terrain` with these settings (in the background).
    pub fn make(
        terrain: Arc<Terrain>,
        label: String,
        interval: f64,
        index_every: u32,
    ) -> Result<Self, String> {
        let t0 = std::time::Instant::now();
        // The contours take a ground in pieces put together in one, as large
        // again: made on a surface of its own of the same pieces, let go
        // with it (the ground drawn would keep it).
        let own = match terrain.pieces() {
            p if p.is_empty() => None,
            p => Terrain::of_pieces(p).ok(),
        };
        let lines = own
            .as_ref()
            .unwrap_or(&terrain)
            .contours(interval, index_every)
            .map_err(|e| e.to_string())?;
        drop(own);
        let extents = lines.iter().map(Contour::extent).collect();
        let thinned = THINNING
            .iter()
            .map(|s| lines.iter().map(|l| thin(&l.points, *s)).collect())
            .collect();
        Ok(Self {
            terrain: Arc::downgrade(&terrain),
            label,
            interval,
            index_every,
            lines,
            extents,
            thinned,
            seconds: t0.elapsed().as_secs_f64(),
        })
    }

    /// The number of points of every line.
    pub fn points(&self) -> usize {
        self.lines.iter().map(|l| l.points.len()).sum()
    }
}

/// The surface `settings` name in `model`: the ground, or a surface shown.
pub fn surface_of(model: &Model, settings: &Settings) -> Option<(Arc<Terrain>, String)> {
    if settings.surface.is_empty() {
        let label = if model.ground.as_ref().is_some_and(|g| g.is_part()) {
            "the ground near the routes worked on".to_owned()
        } else if model.ground_source.is_empty() {
            "the ground".to_owned()
        } else {
            format!("the ground ({})", model.ground_source)
        };
        return model.ground_drawn().map(|g| (g, label));
    }
    model
        .other_surfaces
        .iter()
        .find(|s| s.name == settings.surface)
        .map(|s| (Arc::clone(&s.terrain), format!("surface {}", s.name)))
}

/// Lines being made: for which surface and settings, where they come.
type Job = (Weak<Terrain>, Settings, Receiver<Result<Drawn, String>>);

/// The contour lines of the plan: made in the background, kept.
#[derive(Default)]
pub struct Contours {
    /// What is drawn (none: nothing made yet).
    pub drawn: Option<Arc<Drawn>>,
    /// Being made: for which surface and settings.
    job: Option<Job>,
    /// Why the last could not be made.
    pub error: Option<String>,
    /// The surface and settings last asked for (one that failed is not
    /// asked again every frame).
    last_try: Option<(Weak<Terrain>, Settings)>,
}

impl std::fmt::Debug for Contours {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Contours")
            .field("drawn", &self.drawn.as_ref().map(|d| d.lines.len()))
            .field("making", &self.job.is_some())
            .finish()
    }
}

impl Contours {
    /// Every frame while the layer is shown (or the window is open): made
    /// again in the background when the surface or the settings changed;
    /// true when new lines came.
    pub fn frame(&mut self, model: &Model, settings: &Settings, ctx: &egui::Context) -> bool {
        let mut came = false;
        if let Some((_, _, rx)) = &self.job {
            match rx.try_recv() {
                Ok(r) => {
                    self.job = None;
                    match r {
                        Ok(d) => {
                            self.drawn = Some(Arc::new(d));
                            self.error = None;
                        }
                        Err(e) => {
                            self.drawn = None;
                            self.error = Some(e);
                        }
                    }
                    came = true;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint(),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.job = None,
            }
        }
        let Some((terrain, label)) = surface_of(model, settings) else {
            if self.drawn.take().is_some() {
                came = true;
            }
            return came;
        };
        let of = Arc::downgrade(&terrain);
        let wanted = |t: &Weak<Terrain>, interval: f64, index: u32| {
            Weak::ptr_eq(t, &of) && interval == settings.interval && index == settings.index_every
        };
        let current = self
            .drawn
            .as_ref()
            .is_some_and(|d| wanted(&d.terrain, d.interval, d.index_every));
        let making = self
            .job
            .as_ref()
            .is_some_and(|(t, s, _)| wanted(t, s.interval, s.index_every));
        let failed = self.error.is_some() && self.drawn.is_none() && self.job.is_none();
        let tried = self
            .last_try
            .as_ref()
            .is_some_and(|(t, s)| Weak::ptr_eq(t, &of) && s == settings);
        if !current && !making && !(failed && tried) {
            let (tx, rx) = channel();
            let (t, s) = (terrain, settings.clone());
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                // (Refused where a piece of the ground could not be made.)
                let _ = tx.send(crate::job::on_ground(|| {
                    Drawn::make(t, label, s.interval, s.index_every)
                }));
                ctx.request_repaint();
            });
            self.last_try = Some((of.clone(), settings.clone()));
            self.job = Some((of, settings.clone(), rx));
        }
        came
    }

    /// Being made.
    pub fn making(&self) -> bool {
        self.job.is_some()
    }
}

/// The colour of the contours: brown, index contours darker.
const BROWN: egui::Color32 = egui::Color32::from_rgb(176, 120, 70);

/// Draws the contour lines in the plan, under the line: those meeting
/// the view `seen` (lowest x, y, highest x, y, m) at `scale` pixels per
/// metre, from the coarsest copy whose step stays under 1.5 pixels; the
/// index contours heavier and labelled with their height where they are
/// long enough on the screen.
pub fn paint_plan(
    painter: &egui::Painter,
    to_screen: &impl Fn([f64; 3]) -> egui::Pos2,
    scale: f64,
    seen: [f64; 4],
    drawn: Option<&Drawn>,
) {
    let Some(d) = drawn else { return };
    let step = 1.5 / scale.max(1e-9);
    let copy = THINNING.iter().rposition(|s| *s <= step);
    let thin = egui::Stroke::new(0.8, BROWN.gamma_multiply(0.75));
    let heavy = egui::Stroke::new(1.6, BROWN);
    for (k, line) in d.lines.iter().enumerate() {
        let e = d.extents[k];
        if e[2] < seen[0] || e[0] > seen[2] || e[3] < seen[1] || e[1] > seen[3] {
            continue;
        }
        let points = match copy {
            Some(c) => &d.thinned[c][k],
            None => &line.points,
        };
        if points.len() < 2 {
            continue;
        }
        let screen: Vec<egui::Pos2> = points
            .iter()
            .map(|p| to_screen([p[0], p[1], 0.0]))
            .collect();
        painter.add(egui::Shape::line(
            screen.clone(),
            if line.index { heavy } else { thin },
        ));
        if line.index {
            let wide = (e[2] - e[0]).max(e[3] - e[1]) * scale;
            if wide > 160.0 {
                let at = screen[screen.len() / 2];
                if painter.clip_rect().contains(at) {
                    painter.text(
                        at,
                        egui::Align2::CENTER_BOTTOM,
                        format!("{:.0}", line.z),
                        egui::FontId::proportional(10.0),
                        BROWN,
                    );
                }
            }
        }
    }
}

/// What the window asks the app to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// Show or hide the Contour lines layer.
    Show(bool),
    /// Write the lines to this file (.dxf or .zip).
    Write(std::path::PathBuf),
}

/// The window (Project › Terrain › Contour lines…).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ContoursWindow {
    /// The last file written, or why not; whether it is an error.
    pub status: Option<(String, bool)>,
}

impl ContoursWindow {
    /// The window: the surface, the interval, the index contours, the
    /// layer shown, the files; what the app is asked to do.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        open: &mut bool,
        model: &Model,
        settings: &mut Settings,
        contours: &Contours,
        shown: bool,
    ) -> Option<Asked> {
        let mut asked = None;
        let mut close = false;
        crate::menu::window("Contour lines")
            .open(open)
            .default_width(460.0)
            .show(ctx, |ui| {
                crate::tool_ui::intro(
                    ui,
                    "The contour lines of the ground (or of another surface shown) every \
                     interval, drawn in the plan and written as DXF or a shapefile with their \
                     heights.",
                    "Where each level (a multiple of the interval) cuts the surface's \
                     triangles: exact on the surface, nothing smoothed. A drawing only, never \
                     used by a check. Made in the background and kept until the surface or \
                     the settings change; a zoomed-out plan draws a thinned copy (only the \
                     drawing is coarsened, the files hold every point).",
                    HELP,
                );
                egui::Grid::new("contour-settings")
                    .num_columns(2)
                    .show(ui, |ui| {
                        ohl_ui::tool_window::label(
                            ui,
                            "Surface",
                            "The ground (the surface or LiDAR ground the views and checks \
                             use), or another surface shown (Terrain surfaces: Show).",
                        );
                        let name = |s: &str| {
                            if s.is_empty() {
                                "the ground".to_owned()
                            } else {
                                s.to_owned()
                            }
                        };
                        egui::ComboBox::from_id_salt("contour-surface")
                            .selected_text(name(&settings.surface))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut settings.surface,
                                    String::new(),
                                    "the ground",
                                );
                                for o in &model.other_surfaces {
                                    ui.selectable_value(
                                        &mut settings.surface,
                                        o.name.clone(),
                                        &o.name,
                                    );
                                }
                            });
                        ui.end_row();
                        ohl_ui::tool_window::label(
                            ui,
                            "Interval",
                            "A level every this many metres (at its multiples). A smaller \
                             interval: more lines, longer to make (measured: a million-point \
                             surface at 1 m in well under a second; see the guide).",
                        );
                        ui.add(
                            egui::DragValue::new(&mut settings.interval)
                                .range(0.05..=500.0)
                                .speed(0.05)
                                .suffix(" m"),
                        );
                        ui.end_row();
                        ohl_ui::tool_window::label(
                            ui,
                            "Index contour every",
                            "Every n-th level drawn heavier and labelled with its height \
                             (0: none); in the files, the layer CONTOUR_INDEX (DXF) or INDEX = \
                             1 (shapefile).",
                        );
                        ui.add(
                            egui::DragValue::new(&mut settings.index_every)
                                .range(0..=100)
                                .suffix(" th"),
                        );
                        ui.end_row();
                    });
                let mut show = shown;
                if ui
                    .checkbox(&mut show, "Show in the plan")
                    .on_hover_text("The Contour lines layer (also in the Layers list)")
                    .changed()
                {
                    asked = Some(Asked::Show(show));
                }
                let made = contours.drawn.as_deref().filter(|d| {
                    surface_of(model, settings)
                        .is_some_and(|(t, _)| std::ptr::eq(Arc::as_ptr(&t), d.terrain.as_ptr()))
                        && d.interval == settings.interval
                        && d.index_every == settings.index_every
                });
                match (made, &contours.error) {
                    _ if contours.making() => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("making the contour lines…");
                        });
                    }
                    (Some(d), _) => {
                        ui.label(format!(
                            "{}: {} lines ({} index), {} points, made in {:.2} s",
                            d.label,
                            d.lines.len(),
                            d.lines.iter().filter(|l| l.index).count(),
                            d.points(),
                            d.seconds
                        ));
                    }
                    (None, Some(e)) => {
                        ohl_ui::messages::error_label(ui, e);
                    }
                    (None, None) if surface_of(model, settings).is_none() => {
                        ui.label(
                            "No surface: import or build one in Terrain surfaces (TIN), or \
                             open a project with a ground.",
                        );
                    }
                    (None, None) => {
                        ui.label("Tick Show in the plan, or write a file, to make them.");
                    }
                }
                ui.horizontal(|ui| {
                    let ready = made.is_some();
                    for (label, ext, filter) in [
                        ("Write DXF…", "dxf", "DXF"),
                        ("Write shapefile…", "zip", "Shapefile (zipped)"),
                    ] {
                        if ui
                            .add_enabled(ready, egui::Button::new(label))
                            .on_hover_text(if ext == "dxf" {
                                "A DXF (R12): a 3D polyline per line at its height, layers \
                                 CONTOUR and CONTOUR_INDEX"
                            } else {
                                "A zipped shapefile: PolyLineZ, columns ELEV (m) and INDEX, a \
                                 .prj in the project's coordinate system"
                            })
                            .on_disabled_hover_text(
                                "Made first: tick Show in the plan (they are made in the \
                                 background)",
                            )
                            .clicked()
                            && let Some(path) = rfd::FileDialog::new()
                                .add_filter(filter, &[ext])
                                .set_file_name(format!("contours.{ext}"))
                                .save_file()
                        {
                            asked = Some(Asked::Write(path));
                        }
                    }
                });
                if let Some((s, bad)) = &self.status {
                    if *bad {
                        ohl_ui::messages::error_label(ui, s);
                    } else {
                        ui.label(s);
                    }
                }
                ui.separator();
                close =
                    ui.button("Close").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
            });
        if close {
            *open = false;
        }
        asked
    }
}

/// Writes `drawn` to `path`: a DXF (`.dxf`) or a zipped shapefile (any
/// other extension) with a `.prj` in the project's system `crs`; what was
/// written, in words.
pub fn write(drawn: &Drawn, path: &std::path::Path, crs: &str) -> Result<String, String> {
    let dxf = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("dxf"));
    let (bytes, prj) = if dxf {
        (ohl_io::contours::dxf(&drawn.lines).into_bytes(), false)
    } else {
        ohl_io::contours::shapefile_zip(&drawn.lines, crs)?
    };
    std::fs::write(path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(format!(
        "{} lines written to {}{}",
        drawn.lines.len(),
        path.display(),
        if dxf || prj {
            ""
        } else {
            " (no .prj: the project names no coordinate system with a known WKT)"
        }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Thinning keeps the ends and points a step apart.
    #[test]
    fn thinning_keeps_the_ends() {
        let p: Vec<[f64; 2]> = (0..=10).map(|k| [f64::from(k) * 0.3, 0.0]).collect();
        let t = thin(&p, 1.0);
        assert_eq!(t.first(), p.first());
        assert_eq!(t.last(), p.last());
        assert!(
            t.windows(2)
                .take(t.len() - 2)
                .all(|w| w[1][0] - w[0][0] >= 1.0 - 1e-12)
        );
        assert!(t.len() < p.len());
    }
}
