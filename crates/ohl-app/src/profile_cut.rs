// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Project › Terrain › **Profile between two points** (O37 part 2): the
//! ground, the other surfaces shown and the wires crossing a vertical cut
//! from A to B — two points picked in the plan (two clicks) or typed —
//! drawn with the distances along from A.
//!
//! The ground and surfaces are their TINs cut exactly at every triangle
//! edge ([`ohl_terrain::Terrain::profile`]); the wires are the cross
//! section's ([`crate::xsection::contents`]) in the plane through A and B:
//! every span and jumper of the weather cases drawn with the case shown,
//! where it crosses the cut between A and B. Made again every frame while
//! the window is open, as the cross-section panels are (it follows edits
//! and re-solves). The height of a wire above the ground is the vertical
//! distance at that place: a reading, not a clearance check.

use eframe::egui;
use ohl_line::route::Plane;

use crate::model::Model;

/// The window's section of the manual.
pub const HELP: (&str, &str) = ("user-guide/terrain-surfaces", "profile-between-two-points");

/// A wire crossing the cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Crossing {
    /// Its circuit and phase (or the jumper).
    pub label: String,
    /// Its colour.
    pub color: [u8; 3],
    /// Distance from A, m.
    pub along: f64,
    /// Its height, m.
    pub z: f64,
    /// The ground's height under it (none: no ground there), m.
    pub ground: Option<f64>,
}

/// Runs of (distance from A, height), broken where there is no surface.
pub type Runs = Vec<Vec<[f64; 2]>>;

/// What the cut shows: (distance from A, height) everywhere.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cut {
    /// From A to B in plan, m.
    pub length: f64,
    /// The ground's runs (broken where there is none).
    pub ground: Vec<Vec<[f64; 2]>>,
    /// The other surfaces shown: name, colour, runs.
    pub surfaces: Vec<(String, [u8; 3], Runs)>,
    /// The wires crossing it, by distance.
    pub wires: Vec<Crossing>,
    /// What is said of those crossing it that are not calculated (their
    /// routes not worked on); none: every wire is shown.
    pub left_out: Option<String>,
}

/// The runs of `t` under A–B as (distance, height).
fn runs(t: &ohl_terrain::Terrain, a: [f64; 2], b: [f64; 2], length: f64) -> Vec<Vec<[f64; 2]>> {
    t.profile(a, b)
        .into_iter()
        .map(|run| run.iter().map(|g| [g.t * length, g.point[2]]).collect())
        .collect()
}

/// The height of `runs` at distance `s` (none: outside every run).
pub fn height_at(runs: &[Vec<[f64; 2]>], s: f64) -> Option<f64> {
    for r in runs {
        for w in r.windows(2) {
            let (p, q) = (w[0], w[1]);
            if s >= p[0] && s <= q[0] {
                let f = if q[0] > p[0] {
                    (s - p[0]) / (q[0] - p[0])
                } else {
                    0.0
                };
                return Some(p[1] + f * (q[1] - p[1]));
            }
        }
    }
    None
}

/// The cut from `a` to `b` in `model`, weather case `case`.
pub fn cut(model: &Model, case: usize, a: [f64; 2], b: [f64; 2]) -> Cut {
    let d = [b[0] - a[0], b[1] - a[1]];
    let length = d[0].hypot(d[1]);
    let mut out = Cut {
        length,
        ..Cut::default()
    };
    if length <= 0.0 {
        return out;
    }
    if let Some(g) = model.ground.as_deref() {
        out.ground = runs(g, a, b, length);
    }
    for s in &model.other_surfaces {
        out.surfaces
            .push((s.name.clone(), s.color, runs(&s.terrain, a, b, length)));
    }
    // The plane through A and B: its offset is the distance from A.
    let u = [d[0] / length, d[1] / length];
    let plane = Plane {
        origin: a,
        ahead: [-u[1], u[0]],
    };
    let contents = crate::xsection::contents(model, case, &plane, 0.5, length);
    out.left_out = contents.left_out();
    for w in contents.wires {
        for c in w.crossings {
            if c[0] < 0.0 || c[0] > length {
                continue;
            }
            out.wires.push(Crossing {
                label: w.label.clone(),
                color: w.color,
                along: c[0],
                z: c[1],
                ground: height_at(&out.ground, c[0]),
            });
        }
    }
    out.wires.sort_by(|p, q| p.along.total_cmp(&q.along));
    out
}

/// A tick step of about `span / 8`: 1, 2 or 5 times a power of ten.
fn step(span: f64) -> f64 {
    let raw = (span / 8.0).max(1e-6);
    let p = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|k| k * p)
        .find(|s| *s >= raw)
        .unwrap_or(10.0 * p)
}

/// The window.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProfileWindow {
    /// A and B as typed: x, y each.
    pub typed: [[String; 2]; 2],
    /// A and B taken (picked or typed).
    pub ends: Option<[[f64; 2]; 2]>,
    /// Waiting for two clicks in the plan.
    pub picking: bool,
    /// Why the typed points were not taken.
    pub error: Option<String>,
}

/// What the window asks the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// Take two clicks in the plan.
    Pick,
}

impl ProfileWindow {
    /// Takes A and B (from the plan's two clicks).
    pub fn take(&mut self, ends: [[f64; 2]; 2]) {
        self.typed = ends.map(|p| p.map(|v| format!("{v:.2}")));
        self.ends = Some(ends);
        self.picking = false;
        self.error = None;
    }

    /// The window; what it asks the app.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        open: &mut bool,
        model: &Model,
        case: usize,
    ) -> Option<Asked> {
        let mut asked = None;
        let mut close = false;
        crate::menu::window("Profile between two points")
            .open(open)
            .default_width(720.0)
            .show(ctx, |ui| {
                crate::tool_ui::intro(
                    ui,
                    "The ground, the other surfaces shown and the wires crossing a vertical \
                     cut from A to B, with the distances along from A.",
                    "A and B are picked in the plan (two clicks) or typed. The surfaces are cut \
                     exactly at every triangle edge; the wires are those of the weather case \
                     shown (and the cases drawn with it) where they cross the cut. A wire's \
                     height above the ground is the vertical distance there: a reading, not \
                     a clearance check.",
                    HELP,
                );
                ui.horizontal(|ui| {
                    for (k, name) in ["A", "B"].iter().enumerate() {
                        ohl_ui::tool_window::label(
                            ui,
                            name,
                            "x and y in the project's coordinate system, m",
                        );
                        for v in &mut self.typed[k] {
                            ui.add(egui::TextEdit::singleline(v).desired_width(90.0));
                        }
                    }
                    if ui
                        .button("Take")
                        .on_hover_text("Takes A and B as typed")
                        .clicked()
                    {
                        let num = |s: &str| s.trim().parse::<f64>().ok().filter(|v| v.is_finite());
                        match self
                            .typed
                            .iter()
                            .flatten()
                            .map(|s| num(s))
                            .collect::<Option<Vec<f64>>>()
                        {
                            Some(v) if (v[0], v[1]) != (v[2], v[3]) => {
                                self.ends = Some([[v[0], v[1]], [v[2], v[3]]]);
                                self.error = None;
                            }
                            Some(_) => self.error = Some("A and B are the same point".into()),
                            None => self.error = Some("x and y of A and B: numbers, m".into()),
                        }
                    }
                    if ui
                        .button(if self.picking {
                            "Click A, then B in the plan…"
                        } else {
                            "Pick in the plan"
                        })
                        .on_hover_text(
                            "The next two clicks in the plan are A and B (Escape in the plan \
                             cancels)",
                        )
                        .clicked()
                    {
                        self.picking = true;
                        asked = Some(Asked::Pick);
                    }
                });
                if let Some(e) = &self.error {
                    ohl_ui::messages::error_label(ui, e);
                }
                match self.ends {
                    None => {
                        ui.label("Pick A and B in the plan, or type them and press Take.");
                    }
                    Some([a, b]) => {
                        let c = cut(model, case, a, b);
                        draw(ui, &c);
                        if let Some(said) = &c.left_out {
                            ui.label(egui::RichText::new(said).color(ui.visuals().warn_fg_color));
                        }
                        table(ui, &c);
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

/// The chart: distances along horizontally, heights up (not to scale:
/// the heights fill the chart), with a grid, the ground brown, the other
/// surfaces in their colours, the wires as dots with their labels; the
/// distance and the ground's height under the pointer.
fn draw(ui: &mut egui::Ui, c: &Cut) {
    let size = egui::vec2(ui.available_width().max(400.0), 300.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, egui::Color32::from_rgb(24, 28, 34));
    let all = c
        .ground
        .iter()
        .flatten()
        .chain(c.surfaces.iter().flat_map(|s| s.2.iter().flatten()))
        .map(|p| p[1])
        .chain(c.wires.iter().map(|w| w.z));
    let (mut lo, mut hi) = all.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), z| {
        (l.min(z), h.max(z))
    });
    if !lo.is_finite() {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "no ground, surface or wire under the cut",
            egui::FontId::proportional(13.0),
            egui::Color32::GRAY,
        );
        return;
    }
    let pad = ((hi - lo) * 0.08).max(1.0);
    (lo, hi) = (lo - pad, hi + pad);
    let inner = rect.shrink2(egui::vec2(48.0, 22.0));
    let len = c.length.max(1e-9);
    let at = |p: [f64; 2]| {
        egui::pos2(
            inner.left() + (p[0] / len) as f32 * inner.width(),
            inner.bottom() - ((p[1] - lo) / (hi - lo)) as f32 * inner.height(),
        )
    };
    let grid = egui::Stroke::new(0.5, egui::Color32::from_gray(60));
    let text = egui::Color32::from_gray(170);
    let font = egui::FontId::proportional(10.0);
    let sx = step(len);
    let mut s = 0.0;
    while s <= len + 1e-9 {
        let x = at([s, lo]).x;
        painter.line_segment(
            [egui::pos2(x, inner.top()), egui::pos2(x, inner.bottom())],
            grid,
        );
        painter.text(
            egui::pos2(x, inner.bottom() + 3.0),
            egui::Align2::CENTER_TOP,
            format!("{s:.0}"),
            font.clone(),
            text,
        );
        s += sx;
    }
    let sz = step(hi - lo);
    let mut z = (lo / sz).ceil() * sz;
    while z <= hi {
        let y = at([0.0, z]).y;
        painter.line_segment(
            [egui::pos2(inner.left(), y), egui::pos2(inner.right(), y)],
            grid,
        );
        painter.text(
            egui::pos2(inner.left() - 4.0, y),
            egui::Align2::RIGHT_CENTER,
            format!("{z:.0}"),
            font.clone(),
            text,
        );
        z += sz;
    }
    for (_, rgb, runs) in &c.surfaces {
        let col = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        for r in runs {
            painter.add(egui::Shape::line(
                r.iter().map(|p| at(*p)).collect(),
                egui::Stroke::new(1.2, col),
            ));
        }
    }
    for r in &c.ground {
        painter.add(egui::Shape::line(
            r.iter().map(|p| at(*p)).collect(),
            egui::Stroke::new(2.0, egui::Color32::from_rgb(176, 120, 70)),
        ));
    }
    // Each wire a dot, its label beside it, moved down past the labels
    // already placed.
    let mut placed: Vec<egui::Rect> = Vec::new();
    for w in &c.wires {
        let col = egui::Color32::from_rgb(w.color[0], w.color[1], w.color[2]);
        let p = at([w.along, w.z]);
        painter.circle_filled(p, 3.5, col);
        let g = painter.layout_no_wrap(w.label.clone(), font.clone(), col);
        let mut r = egui::Rect::from_min_size(p + egui::vec2(5.0, -4.0 - g.size().y), g.size());
        while let Some(o) = placed.iter().find(|o| o.intersects(r)) {
            r = r.translate(egui::vec2(0.0, o.bottom() - r.top() + 1.0));
        }
        placed.push(r);
        painter.galley(r.min, g, col);
    }
    for (name, s) in [("A", 0.0), ("B", len)] {
        painter.text(
            egui::pos2(at([s, lo]).x, inner.top() - 4.0),
            egui::Align2::CENTER_BOTTOM,
            name,
            egui::FontId::proportional(12.0),
            egui::Color32::YELLOW,
        );
    }
    if let Some(pos) = response.hover_pos()
        && inner.x_range().contains(pos.x)
    {
        let s = f64::from((pos.x - inner.left()) / inner.width()) * len;
        painter.line_segment(
            [
                egui::pos2(pos.x, inner.top()),
                egui::pos2(pos.x, inner.bottom()),
            ],
            egui::Stroke::new(0.8, egui::Color32::from_gray(140)),
        );
        let ground =
            height_at(&c.ground, s).map_or("no ground".to_owned(), |z| format!("ground {z:.2} m"));
        painter.text(
            egui::pos2(pos.x + 4.0, inner.top() + 2.0),
            egui::Align2::LEFT_TOP,
            format!("{s:.2} m from A, {ground}"),
            font,
            egui::Color32::WHITE,
        );
    }
}

/// The wires crossing, in a table: distance from A, height, above the
/// ground; and the length.
fn table(ui: &mut egui::Ui, c: &Cut) {
    ui.label(format!(
        "{:.2} m from A to B; {} wire crossing{}",
        c.length,
        c.wires.len(),
        if c.wires.len() == 1 { "" } else { "s" }
    ));
    if c.wires.is_empty() {
        return;
    }
    egui::ScrollArea::vertical()
        .max_height(140.0)
        .show(ui, |ui| {
            egui::Grid::new("profile-cut-wires")
                .striped(true)
                .num_columns(4)
                .show(ui, |ui| {
                    for h in ["Wire", "From A, m", "Height, m", "Above the ground, m"] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for w in &c.wires {
                        ui.colored_label(
                            egui::Color32::from_rgb(w.color[0], w.color[1], w.color[2]),
                            &w.label,
                        );
                        ui.label(format!("{:.2}", w.along));
                        ui.label(format!("{:.2}", w.z));
                        ui.label(
                            w.ground
                                .map_or("—".to_owned(), |g| format!("{:.2}", w.z - g)),
                        );
                        ui.end_row();
                    }
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_along_runs_and_steps() {
        let runs = vec![
            vec![[0.0, 10.0], [10.0, 20.0]],
            vec![[20.0, 0.0], [30.0, 0.0]],
        ];
        assert_eq!(height_at(&runs, 5.0), Some(15.0));
        assert_eq!(height_at(&runs, 15.0), None);
        assert_eq!(height_at(&runs, 25.0), Some(0.0));
        assert_eq!(step(800.0), 100.0);
        assert_eq!(step(17.0), 5.0);
    }
}
