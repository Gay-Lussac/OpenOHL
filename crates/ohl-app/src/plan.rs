// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The plan view: alignments, wires and structures from above, north up.
//! Drag: pan, scroll: zoom at the pointer, click: select, double-click:
//! centre on the object.

use eframe::egui;

use crate::model::Model;
use crate::selection::{self, Selection};

/// The views' page of the user guide (the 3D, plan and profile pages):
/// View › Pages' **Views: user guide ↗** (the help review, decided
/// 2026-12-06: every window opens its own page; the plan and 3D views
/// have no bar of their own).
pub const VIEWS_HELP: (&str, &str) = ("user-guide/views", "");

/// State of the plan view.
#[derive(Debug, Default)]
pub struct PlanView {
    /// The weather case of the copy picked by the last click (`Some(None)`:
    /// the case shown); taken by the app.
    pub picked_case: Option<Option<usize>>,
    /// A box or lasso being drawn (Alt + drag of the selecting button,
    /// O37: survey points inside an area).
    pub area: Option<crate::area::AreaDrag>,
    /// The last area drawn, in plan coordinates (m, a box: its four
    /// corners); taken by the app (the Survey points window).
    pub area_done: Option<Vec<[f64; 2]>>,
    /// Where a click under the pointer would pick (the snap marker): the
    /// click's own search, again only when the pointer or the view moved.
    pub snap_hover: ohl_ui::snap_marker::Hover,
    /// The survey points drawn, while they can be clicked.
    pub survey: crate::survey_shown::SurveyShown,
    /// The view (centre, scale, middle on the screen) of the last frame
    /// the snap marker was looked at in: while it pans or zooms the
    /// marker is not looked for, found again when it rests.
    marker_view: Option<[u64; 5]>,
    /// Project coordinates at the centre of the view.
    centre: Option<[f64; 2]>,
    /// Pixels per metre.
    pub(crate) scale: f64,
    /// Clearance violations to mark (points on the wires).
    pub marks: Vec<[f64; 3]>,
    /// What the On span window would add, where (display only).
    pub ghost: crate::span_tool::Ghost,
    /// The check that found them is out of date: drawn dimmed.
    pub marks_stale: bool,
    /// What Checks › Vegetation found.
    pub vegetation: crate::vegetation::Overlay,
    /// The lines on the ground beside the line (none: not shown).
    pub ground_lines: Option<std::sync::Arc<crate::ground_lines::Drawn>>,
    /// Two clicks wanted (the Profile between two points window): the
    /// points clicked so far, plan m; none: not asked.
    pub two_points: Option<Vec<[f64; 2]>>,
    /// The two points clicked; taken by the app.
    pub two_done: Option<[[f64; 2]; 2]>,
    /// The profile's cut drawn in the plan (A, B).
    pub profile_line: Option<[[f64; 2]; 2]>,
    /// The contour lines (O37 part 2; none: not made).
    pub contours: Option<std::sync::Arc<crate::contours::Drawn>>,
    /// On a network: the context around the working set (phase 6), under
    /// the line.
    pub context: Option<crate::context_tiles::Shared>,
    /// What Checks › Safety volumes built (their outlines).
    pub safety_volume: crate::safety_volume::Overlay,
    /// The magnetic field's isolines from above.
    pub magnetic_field: crate::field_overlay::Overlay,
    /// The electric field's isolines from above (none yet).
    pub electric_field: crate::field_overlay::Overlay,
    /// Other users (server mode): where each looks, with their name.
    pub peers: Vec<(String, [f64; 3])>,
    /// What of the plan its wires were drawn for in the last frame; taken
    /// by the app ([`crate::view_solves`]).
    pub looked: Option<crate::plan_net::Window>,
    /// Where it was drawn in the last frame (its page in front), if it was.
    pub drawn: Option<egui::Rect>,
    /// Orthophoto tiles read.
    backgrounds: crate::backgrounds::PlanCache,
    /// The wires' colours, line codes and directions.
    styles: crate::wire_style::StyleCache,
    /// The wires and structures by where they are.
    pub net: crate::plan_net::PlanNet,
    /// The labels, placed for what is drawn and where.
    labels: Option<(LabelsKey, Labels)>,
    /// How often they were placed (tests).
    #[cfg(test)]
    pub labels_made: usize,
    /// The sheet preview's sheets drawn in the last frame.
    pub sheets_drawn: usize,
    /// A measuring tool is held: what is under the cursor is found every
    /// frame the pointer moves ([`PlanView::hover_use`]).
    pub measuring: bool,
    /// What is under the cursor, as a click of the tool button would
    /// find it (a measuring tool held).
    pub hover_use: Option<selection::Use>,
    /// The measuring tools' lines and points.
    pub measure: crate::measure::Overlay,
    /// The kept measurement or note under the last tool click (its
    /// annotation's id); taken by the app.
    pub annotation_hit: Option<String>,
}

/// What Checks › Vegetation found, on the layers shown: isoclearance lines
/// in their colours, every grow-in point (a dot) and every danger tree (a
/// triangle at its base), in the user's colours, the questionable trees
/// (a violet cross); one mark a pixel.
fn paint_vegetation(
    painter: &egui::Painter,
    rect: egui::Rect,
    to_screen: &impl Fn([f64; 3]) -> egui::Pos2,
    overlay: &crate::vegetation::Overlay,
    visible: &std::collections::HashSet<crate::scene::Layer>,
) {
    use crate::scene::Layer;
    let color = |c: [u8; 3]| {
        crate::revision::dimmed32(egui::Color32::from_rgb(c[0], c[1], c[2]), overlay.stale)
    };
    // One mark a pixel: 10⁶ points stay quick to draw (what is drawn only).
    let mut dotted = crate::profile::PixelSet::new(rect);
    if visible.contains(&Layer::Isoclearance) {
        for (_, rgb, points) in &overlay.lines {
            let pts: Vec<egui::Pos2> = points.iter().map(|p| to_screen(*p)).collect();
            if pts.iter().any(|p| rect.expand(50.0).contains(*p)) {
                painter.add(egui::Shape::line(pts, egui::Stroke::new(1.2, color(*rgb))));
            }
        }
    }
    if visible.contains(&Layer::GrowIn) {
        let c = color(overlay.colors[0]);
        for p in overlay.grow.points() {
            let p = to_screen(p);
            if rect.contains(p) && dotted.insert(p) {
                painter.circle_filled(p, 3.0, c);
            }
        }
    }
    let mut dotted = crate::profile::PixelSet::new(rect);
    if visible.contains(&Layer::FallIn) {
        let c = color(overlay.colors[1]);
        for (_, base) in overlay.fall.trees() {
            let b = to_screen(base);
            if !rect.contains(b) || !dotted.insert(b) {
                continue;
            }
            let d = 4.0;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    b + egui::vec2(0.0, -d),
                    b + egui::vec2(d * 0.87, d * 0.5),
                    b + egui::vec2(-d * 0.87, d * 0.5),
                ],
                c,
                egui::Stroke::NONE,
            ));
        }
    }
    let mut dotted = crate::profile::PixelSet::new(rect);
    if visible.contains(&Layer::Questionable) {
        let c = color(crate::scene::QUESTIONABLE);
        for p in overlay.questionable.iter() {
            let p = to_screen(*p);
            if rect.contains(p) && dotted.insert(p) {
                crate::vegetation::paint_cross(painter, p, c);
            }
        }
    }
    // Above the scale bar.
    overlay.paint_legend(painter, rect, 28.0, |l| visible.contains(&l));
}

/// The sheet preview on the plan: each sheet's band along its alignment
/// (the line width each side, as the sheets' plan shows it), the match
/// lines across it at the sheet's ends, its number; warned sheets amber.
/// How many sheets were drawn.
fn paint_sheets(
    painter: &egui::Painter,
    rect: egui::Rect,
    to_screen: &impl Fn([f64; 3]) -> egui::Pos2,
    sheets: Option<&Result<crate::drawings::Preview, String>>,
) -> usize {
    use ohl_line::route::point_at;
    let note = |text: String| {
        painter.text(
            rect.left_top() + egui::vec2(10.0, 10.0),
            egui::Align2::LEFT_TOP,
            text,
            egui::FontId::proportional(11.0),
            egui::Color32::from_gray(170),
        );
    };
    let p = match sheets {
        None => return 0,
        Some(Err(e)) => {
            note(format!("Sheet preview: {e}"));
            return 0;
        }
        Some(Ok(p)) => p,
    };
    if p.paper.is_none() {
        note("Sheet preview: the export writes one continuous drawing".into());
        return 0;
    }
    if !p.plan {
        note("Sheet preview: the sheets have no plan (the profile alone)".into());
        return 0;
    }
    let blue = egui::Color32::from_rgb(70, 140, 230);
    let warn = egui::Color32::from_rgb(230, 160, 50);
    let w = p.line_width;
    let mut drawn = 0;
    for r in &p.routes {
        let c = &r.centreline;
        if c.len() < 2 {
            continue;
        }
        let at = |s: f64, o: f64| {
            let q = point_at(c, s, o);
            to_screen([q[0], q[1], 0.0])
        };
        // The structures' elevations the sheets carry (the export's own
        // layout), and their leaders.
        let grey = egui::Color32::from_gray(150);
        for e in &r.elevations {
            for (line, closed) in &e.lines {
                let pts: Vec<egui::Pos2> = line.iter().map(|p| at(p[0], p[1])).collect();
                let stroke = egui::Stroke::new(1.0, grey);
                painter.add(if *closed {
                    egui::Shape::closed_line(pts, stroke)
                } else {
                    egui::Shape::line(pts, stroke)
                });
            }
            if let Some([a, b]) = e.leader {
                painter.extend(egui::Shape::dashed_line(
                    &[at(a[0], a[1]), at(b[0], b[1])],
                    egui::Stroke::new(0.7, grey),
                    3.0,
                    3.0,
                ));
            }
        }
        for s in &r.sheets {
            let col = if s.warnings.is_empty() { blue } else { warn };
            let n = 24;
            let edge = |o: f64| -> Vec<egui::Pos2> {
                (0..=n)
                    .map(|k| at(s.from + (s.to - s.from) * k as f64 / n as f64, o))
                    .collect()
            };
            let (left, right) = (edge(-w), edge(w));
            let box_ = egui::Rect::from_points(&[left.clone(), right.clone()].concat());
            if !box_.intersects(rect) {
                continue;
            }
            drawn += 1;
            let faint = col.gamma_multiply(0.6);
            painter.add(egui::Shape::line(left, egui::Stroke::new(1.0, faint)));
            painter.add(egui::Shape::line(right, egui::Stroke::new(1.0, faint)));
            for end in [s.from, s.to] {
                painter.extend(egui::Shape::dashed_line(
                    &[at(end, -w), at(end, w)],
                    egui::Stroke::new(1.5, blue),
                    6.0,
                    4.0,
                ));
            }
            // The number outside the band, clear of the structures' names
            // on the line (beyond its right edge, 14 px out on screen).
            let mid = 0.5 * (s.from + s.to);
            let (axis, edge) = (at(mid, 0.0), at(mid, w));
            let out = (edge - axis).normalized();
            let out = if out.x.is_finite() && out.y.is_finite() {
                out
            } else {
                egui::vec2(0.0, 1.0)
            };
            painter.text(
                edge + out * 14.0,
                egui::Align2::CENTER_CENTER,
                format!(
                    "{} sheet {}{}",
                    r.id,
                    s.number,
                    if s.warnings.is_empty() { "" } else { " ⚠" }
                ),
                egui::FontId::proportional(11.0),
                col,
            );
        }
    }
    drawn
}

/// Length of a unit of the phases' line codes on screen, px.
const DASH_PX: f64 = 3.0;

/// A wire on screen in its line code, and its direction as an arrow head
/// (`Some`: forward or back) at its middle.
pub(crate) fn styled_wire(
    painter: &egui::Painter,
    pts: &[egui::Pos2],
    code: &[f64],
    arrow: Option<bool>,
    stroke: egui::Stroke,
) {
    let mut out = Vec::new();
    styled_wire_shapes(&mut out, pts, code, arrow, stroke);
    painter.extend(out);
}

/// [`styled_wire`]'s shapes, added to `out`.
pub(crate) fn styled_wire_shapes(
    out: &mut Vec<egui::Shape>,
    pts: &[egui::Pos2],
    code: &[f64],
    arrow: Option<bool>,
    stroke: egui::Stroke,
) {
    let flat: Vec<[f64; 3]> = pts
        .iter()
        .map(|p| [f64::from(p.x), f64::from(p.y), 0.0])
        .collect();
    let back = |l: &[[f64; 3]]| -> Vec<egui::Pos2> {
        l.iter()
            .map(|p| egui::pos2(p[0] as f32, p[1] as f32))
            .collect()
    };
    if code.is_empty() {
        out.push(egui::Shape::line(pts.to_vec(), stroke));
    } else {
        for d in crate::wire_style::dashes(&flat, code, DASH_PX) {
            out.push(egui::Shape::line(back(&d), stroke));
        }
    }
    if let Some(forward) = arrow
        && let Some(legs) =
            crate::wire_style::chevron(&flat, forward, 9.0, crate::wire_style::across)
    {
        for l in legs {
            out.push(egui::Shape::line(
                back(&l),
                egui::Stroke::new(1.5, stroke.color),
            ));
        }
    }
}

fn color(c: [u8; 3]) -> egui::Color32 {
    egui::Color32::from_rgb(c[0], c[1], c[2])
}

/// What of the plan is in view, in project coordinates (a margin
/// around the screen), to leave out what is not ([`Cull::sees`]).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Cull {
    lo: [f64; 2],
    hi: [f64; 2],
}

impl Cull {
    /// The plan seen in `rect` (centred on `centre`, `scale` px/m), with
    /// `margin` px around.
    pub(crate) fn new(rect: egui::Rect, centre: [f64; 2], scale: f64, margin: f32) -> Self {
        let half = [
            f64::from(rect.width() / 2.0 + margin) / scale,
            f64::from(rect.height() / 2.0 + margin) / scale,
        ];
        Self {
            lo: [centre[0] - half[0], centre[1] - half[1]],
            hi: [centre[0] + half[0], centre[1] + half[1]],
        }
    }

    /// Whether any of a polyline may be in view (its extent overlaps).
    pub(crate) fn sees(&self, points: &[[f64; 3]]) -> bool {
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for p in points {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        lo[0] <= self.hi[0] && hi[0] >= self.lo[0] && lo[1] <= self.hi[1] && hi[1] >= self.lo[1]
    }
}

/// A polyline on screen without the points closer than half a pixel to
/// the last one kept (its ends kept): the same line on screen, without
/// the points a far view crowds into one pixel.
pub(crate) fn on_screen(
    points: &[[f64; 3]],
    to_screen: impl Fn([f64; 3]) -> egui::Pos2,
) -> Vec<egui::Pos2> {
    thin_px(points.iter().map(|p| to_screen(*p)))
}

/// Screen points without those closer than half a pixel to the last one
/// kept; the last point kept too.
pub(crate) fn thin_px(points: impl Iterator<Item = egui::Pos2>) -> Vec<egui::Pos2> {
    let mut out: Vec<egui::Pos2> = Vec::new();
    let mut skipped: Option<egui::Pos2> = None;
    for q in points {
        match out.last() {
            Some(last) if last.distance_sq(q) < 0.25 => skipped = Some(q),
            _ => {
                out.push(q);
                skipped = None;
            }
        }
    }
    out.extend(skipped);
    out
}

impl PlanView {
    /// [`crate::height_model::ReliefCache::waits`].
    #[cfg(test)]
    pub(crate) fn relief_waits(&self) -> bool {
        self.backgrounds.relief_waits()
    }

    /// Tiles of the server's photos in the last frame.
    #[cfg(test)]
    pub(crate) fn photos_drawn(&self) -> usize {
        self.backgrounds.photos.drawn
    }

    /// The finest level among them.
    #[cfg(test)]
    pub(crate) fn photos_finest(&self) -> Option<i8> {
        self.backgrounds.photos.finest()
    }

    fn fit(&mut self, model: &Model, size: egui::Vec2) {
        let pts: Vec<[f64; 3]> = model.line.structures.iter().map(|s| s.position).collect();
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for p in &pts {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        if pts.is_empty() {
            lo = [model.origin[0] - 100.0, model.origin[1] - 100.0];
            hi = [model.origin[0] + 100.0, model.origin[1] + 100.0];
        }
        self.centre = Some([0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1])]);
        let w = (hi[0] - lo[0]).max(50.0) * 1.1;
        let h = (hi[1] - lo[1]).max(50.0) * 1.1;
        self.scale = (f64::from(size.x) / w).min(f64::from(size.y) / h);
    }

    /// Pixels per metre (0 before the first fit).
    #[cfg(test)]
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// Project coordinates at the centre of the view (benchmark, tests).
    #[cfg(test)]
    pub fn centre(&self) -> Option<[f64; 2]> {
        self.centre
    }

    /// Looks at `centre` at `scale` px/m (benchmark, tests).
    #[cfg(test)]
    pub fn set_view(&mut self, centre: [f64; 2], scale: f64) {
        self.centre = Some(centre);
        self.scale = scale;
    }

    /// Fits the line again on the next frame.
    pub fn refit(&mut self) {
        self.centre = None;
    }

    /// The image tiles read again (the backgrounds changed: an import, a
    /// removal).
    pub fn forget_backgrounds(&mut self) {
        self.backgrounds.forget();
    }

    /// Centres the view on a point.
    pub fn centre_on(&mut self, p: [f64; 3]) {
        self.centre = Some([p[0], p[1]]);
    }

    /// Centres the view on the box `lo`–`hi`, zoomed out as far as it
    /// needs to show it whole (in the size it was last drawn).
    pub fn frame(&mut self, lo: [f64; 3], hi: [f64; 3]) {
        self.centre = Some([0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1])]);
        if let Some(r) = self.drawn {
            let fit = (f64::from(r.width()) / ((hi[0] - lo[0]) * 1.1).max(1.0))
                .min(f64::from(r.height()) / ((hi[1] - lo[1]) * 1.1).max(1.0));
            if self.scale > fit {
                self.scale = fit;
            }
        }
    }

    /// Shows the view (with the sheet preview's `sheets` when it is on);
    /// `buttons`: the select and tool buttons
    /// ([`crate::controls::click_buttons`]).
    #[allow(clippy::too_many_arguments)]
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        case: usize,
        selection: &mut Selection,
        snaps: &selection::Snaps,
        visible: &std::collections::HashSet<crate::scene::Layer>,
        sheets: Option<&Result<crate::drawings::Preview, String>>,
        buttons: (egui::PointerButton, egui::PointerButton),
    ) -> Option<selection::Use> {
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        self.drawn = Some(rect);
        // Not yet scaled (scale 0): fit, keeping a centre asked for before
        // (selecting in the 3D view centres the plan; before the plan was
        // first shown that left it at scale 0, every object on one point —
        // an empty-looking plan).
        let unscaled = !(self.scale.is_finite() && self.scale > 0.0);
        if (self.centre.is_none() || unscaled) && rect.width() > 1.0 && rect.height() > 1.0 {
            let wanted = self.centre.filter(|_| unscaled);
            self.fit(model, rect.size());
            if let Some(c) = wanted {
                self.centre = Some(c);
            }
        }
        if self.centre.is_none() || self.scale.is_nan() || self.scale <= 0.0 {
            return None;
        }
        let mid = rect.center();
        // Alt + drag of the selecting button: a box or lasso of plan
        // coordinates (the view does not move meanwhile).
        let (area, drawing) = crate::area::frame(&mut self.area, ui, &response, buttons.0);
        if !drawing {
            self.navigate(ui, &response, mid);
        }
        if let Some(a) = area {
            let (c, scale) = (self.centre.expect("fitted"), self.scale);
            let world = |p: [f64; 2]| {
                [
                    c[0] + (p[0] + f64::from(rect.min.x - mid.x)) / scale,
                    c[1] - (p[1] + f64::from(rect.min.y - mid.y)) / scale,
                ]
            };
            self.area_done = Some(match a {
                crate::area::Area::Box(p, q) => {
                    vec![world(p), world([q[0], p[1]]), world(q), world([p[0], q[1]])]
                }
                crate::area::Area::Lasso(p) => p.into_iter().map(world).collect(),
            });
        }
        // A double middle-click (CAD scheme) asked for the whole line.
        if self.centre.is_none() {
            self.fit(model, rect.size());
        }
        let c = self.centre.expect("fitted");
        let scale = self.scale;
        let half = 0.5 * f64::from(rect.width().max(rect.height())) / scale;
        self.survey.update(
            ui.ctx(),
            model,
            snaps.on(selection::Snap::SurveyPoint)
                && visible.contains(&crate::scene::Layer::Ground),
            [c[0], c[1], scale, half].map(f64::to_bits).to_vec(),
            (c, half),
            &|_| true,
        );
        let survey = self.survey.points();
        let fr = Frame {
            model,
            case,
            snaps,
            visible,
            survey: &survey,
            rect,
            mid,
            c,
            scale,
            radius: ohl_ui::snap_marker::Settings::get(ui.ctx()).radius(2.0),
        };
        // Two clicks asked for (O37 part 2): they are A and B, not a
        // selection; Escape cancels.
        let world = |p: egui::Pos2| {
            [
                c[0] + f64::from(p.x - mid.x) / scale,
                c[1] - f64::from(p.y - mid.y) / scale,
            ]
        };
        let used = if let Some(picks) = &mut self.two_points {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.two_points = None;
            } else if response.clicked_by(buttons.0)
                && let Some(pos) = response.interact_pointer_pos()
            {
                picks.push(world(pos));
                if let [a, b] = picks[..] {
                    self.two_done = Some([a, b]);
                    self.two_points = None;
                }
            }
            None
        } else {
            self.clicks(ui, &response, &fr, selection, buttons)
        };
        let painter = ui.painter_at(rect);
        self.paint_backgrounds(ui, &painter, &fr);
        let wires = crate::perf::span("plan wires");
        paint_alignments(&painter, &fr, selection);
        self.paint_wires(&painter, &fr, selection, &response);
        paint_other_lines(&painter, &fr);
        drop(wires);
        let chosen = self.place_labels(&painter, &fr, selection);
        let labels = self.labels.as_ref().map_or(&[][..], |(_, l)| &l.notes);
        labels.iter().for_each(|w| w.paint(&painter));
        let _structures = crate::perf::span("plan structures and rest");
        paint_structures(&painter, &fr, &chosen, &self.net.off);
        let names = self.labels.as_ref().map_or(&[][..], |(_, l)| &l.names);
        names.iter().for_each(|w| w.paint(&painter));
        self.paint_overlays(&painter, &fr, sheets);
        paint_scale_bar(&painter, &fr, &response);
        if self.backgrounds.photos.drawn > 0 {
            let photos = [crate::server_tiles::What::Photos];
            // (Beside the N.)
            let beside = fr.rect.with_max_x(fr.rect.right() - 22.0);
            crate::server_tiles::paint_credit(&painter, beside, model, &photos);
        }
        if let Some(d) = &self.area {
            d.paint(&painter);
        }
        paint_profile_line(&painter, &fr, self, response.hover_pos());
        let to_screen = fr.to_screen();
        self.survey.paint(&painter, rect, &|p| Some(to_screen(p)));
        self.snap_hover.paint(&painter);
        used
    }

    /// Moves the view as the pointer says and the navigation scheme
    /// ([`ohl_ui::navigation::Mouse`]): a drag pans (Orbit: any button;
    /// CAD: the middle one), the wheel zooms about the pointer, a double
    /// middle-click fits (CAD).
    fn navigate(&mut self, ui: &egui::Ui, response: &egui::Response, mid: egui::Pos2) {
        let mouse = ohl_ui::navigation::Mouse::get(ui.ctx());
        if mouse.fit_asked(response) {
            self.refit();
            return;
        }
        if let Some(d) = mouse.pan_2d(ui, response) {
            let c = self.centre.as_mut().expect("fitted");
            c[0] -= f64::from(d.x) / self.scale;
            c[1] += f64::from(d.y) / self.scale;
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0
                && let Some(pos) = response.hover_pos()
            {
                // Zoom about the pointer.
                let c = self.centre.expect("fitted");
                let at = [
                    c[0] + f64::from(pos.x - mid.x) / self.scale,
                    c[1] - f64::from(pos.y - mid.y) / self.scale,
                ];
                let f = (f64::from(scroll) * 0.002).exp();
                self.scale = (self.scale * f).clamp(1e-4, 500.0);
                self.centre = Some([
                    at[0] - f64::from(pos.x - mid.x) / self.scale,
                    at[1] + f64::from(pos.y - mid.y) / self.scale,
                ]);
            }
        }
    }

    /// The clicks and the pointer: the tool's use (returned), what is
    /// under the cursor for a measuring tool, the selection picked.
    fn clicks(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        fr: &Frame<'_>,
        selection: &mut Selection,
        buttons: (egui::PointerButton, egui::PointerButton),
    ) -> Option<selection::Use> {
        let Frame { model, case, .. } = *fr;
        let to_screen = fr.to_screen();
        let use_at = |pos: egui::Pos2| find_use(fr, pos);
        // The button whose click selects, the one whose click "uses" a
        // tool ([`crate::controls::click_buttons`]; the plan is given
        // Select's: it uses no tool — decided 2026-11-01 and 2026-11-14 —
        // its right-click selects and opens the object's menu).
        let (select_button, tool_button) = buttons;
        // A click of that button: what is there, for the menu.
        let used = if response.clicked_by(tool_button)
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.annotation_hit = self.measure.hit(&|p| Some(to_screen(p)), pos, None);
            Some(use_at(pos))
        } else {
            None
        };
        // A measuring tool held: what is under the cursor, when it moved.
        if !self.measuring {
            self.hover_use = None;
        } else if let Some(pos) = response.hover_pos() {
            if ui.input(|i| i.pointer.is_moving()) || self.hover_use.is_none() {
                self.hover_use = Some(use_at(pos));
            }
        } else {
            self.hover_use = None;
        }
        // The snap marker: the click's own search, again when the pointer
        // or the view moved.
        let marker = ohl_ui::snap_marker::Settings::get(ui.ctx());
        // The view panning or zooming: no marker until it rests, the
        // frame after looks for it (as in the 3D view).
        let view = [
            fr.c[0].to_bits(),
            fr.c[1].to_bits(),
            fr.scale.to_bits(),
            u64::from(fr.mid.x.to_bits()),
            u64::from(fr.mid.y.to_bits()),
        ];
        let view_moving = self.marker_view.replace(view) != Some(view);
        match response.hover_pos() {
            Some(_) if marker.show && view_moving => {
                self.snap_hover.clear();
                ui.ctx().request_repaint_after(crate::view3d::MARKER_AFTER);
            }
            Some(pos) if marker.show => {
                let key = view_key(fr, marker.distance);
                if self.snap_hover.stale(pos, key) {
                    let at = pick_at(fr, pos)
                        .2
                        .map(|q| egui::pos2(q[0] as f32, q[1] as f32));
                    self.snap_hover.found(pos, key, at);
                }
            }
            _ => self.snap_hover.clear(),
        }
        if (response.clicked_by(select_button) || response.double_clicked_by(select_button))
            && let Some(pos) = response.interact_pointer_pos()
        {
            let (picked, picked_case, _) = pick_at(fr, pos);
            selection::clicked(ui.ctx(), &picked);
            *selection = picked;
            self.picked_case = Some(picked_case);
            if response.double_clicked_by(select_button)
                && let Some(f) = selection.focus(model, case)
            {
                self.centre_on(f);
            }
        }
        used
    }

    /// The labels placed anew when what they say, the selection or the
    /// view changed ([`labels_placed`]): while only the 3D view beside
    /// moves they are written as they are (2026-12-21: 4 ms of each frame
    /// on a country). The structures selected.
    fn place_labels(
        &mut self,
        painter: &egui::Painter,
        fr: &Frame<'_>,
        selection: &Selection,
    ) -> Vec<String> {
        let _s = crate::perf::span("plan labels");
        let chosen: Vec<String> = selection::all_selected(selection, fr.model)
            .filter_map(|x| match x {
                Selection::Structure(id) => Some(id.clone()),
                _ => None,
            })
            .collect();
        let place = (
            self.net.made,
            fr.c,
            fr.scale,
            fr.rect,
            painter.pixels_per_point(),
        );
        let display = &fr.model.section_display;
        if self
            .labels
            .as_ref()
            .is_none_or(|(k, _)| k.place != place || k.chosen != chosen || k.display != *display)
        {
            let key = LabelsKey {
                place,
                chosen: chosen.clone(),
                display: display.clone(),
            };
            self.labels = Some((key, labels_placed(painter, fr, &chosen)));
            #[cfg(test)]
            {
                self.labels_made += 1;
            }
        }
        chosen
    }

    /// The labels kept, let go (tests): what they say and where.
    #[cfg(test)]
    pub fn labels_taken(&mut self) -> Vec<(egui::Pos2, String)> {
        let l = self.labels.take().map(|(_, l)| l).unwrap_or_default();
        let all = l.notes.into_iter().chain(l.names);
        all.map(|w| (w.at, w.text)).collect()
    }

    /// The background, the orthophotos and drawings, the lines on the
    /// ground beside the line.
    fn paint_backgrounds(&mut self, ui: &egui::Ui, painter: &egui::Painter, fr: &Frame<'_>) {
        let Frame {
            model,
            visible,
            rect,
            c,
            scale,
            ..
        } = *fr;
        let to_screen = fr.to_screen();
        let backgrounds = crate::perf::span("plan backgrounds");
        painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(24, 28, 34));
        self.backgrounds.paint(
            ui.ctx(),
            painter,
            model,
            visible,
            rect,
            &to_screen,
            c,
            scale,
        );
        drop(backgrounds);
        // The network's context, under the line (a drawing).
        if visible.contains(&crate::scene::Layer::Context)
            && let Some(d) = &self.context
        {
            d.paint_plan(painter, rect, &to_screen);
        }
        // The contour lines, under the line (O37 part 2).
        if visible.contains(&crate::scene::Layer::Contours) {
            let (half_w, half_h) = (
                f64::from(rect.width()) / 2.0 / scale,
                f64::from(rect.height()) / 2.0 / scale,
            );
            crate::contours::paint_plan(
                painter,
                &to_screen,
                scale,
                [c[0] - half_w, c[1] - half_h, c[0] + half_w, c[1] + half_h],
                self.contours.as_deref(),
            );
        }
        // The lines on the ground beside the line, under the line.
        if visible.contains(&crate::scene::Layer::GroundLines) {
            crate::ground_lines::paint_plan(
                painter,
                rect,
                &to_screen,
                self.ground_lines.as_deref(),
                &model.ground_lines,
            );
        }
        // The coded survey points that are targets (O28), with the ground.
        if visible.contains(&crate::scene::Layer::Ground) {
            paint_survey_targets(painter, rect, &to_screen, model);
        }
    }

    /// The sections' spans in their display cases (those off the routes
    /// worked on faded), the jumpers of the case shown, and the sections
    /// not solved (dashed, a tooltip saying why).
    fn paint_wires(
        &mut self,
        painter: &egui::Painter,
        fr: &Frame<'_>,
        selection: &Selection,
        response: &egui::Response,
    ) {
        let Frame {
            model,
            case,
            rect,
            c,
            scale,
            ..
        } = *fr;
        let to_screen = fr.to_screen();
        let cull = Cull::new(rect, c, scale, 20.0);
        let chosen: Vec<Selection> = selection::all_selected(selection, model).cloned().collect();
        // Coloured and coded as Project › Sections › Display options say.
        let styles = self
            .styles
            .get(model, &model.line, model.section_display.coloring);
        self.net.update(model, case, &styles, self.styles.key());
        // (Only what is in view; from afar the wires on each other once.)
        let window = crate::plan_net::Window {
            lo: cull.lo,
            hi: cull.hi,
            scale,
        };
        self.net.paint(painter, model, &chosen, window, to_screen);
        self.looked = Some(window);
        // Sections not solved in a case they are drawn in: dashed red
        // where they were (last solved shape, another case's, or the
        // chords); a click picks the span, its properties say why.
        let [r, g, b] = crate::scene::UNSOLVED_COLOR;
        let hover = response.hover_pos();
        let mut why: Option<String> = None;
        for (section, k_case, drawn) in &self.net.unsolved {
            for (k, points) in drawn.spans.iter().enumerate() {
                if !cull.sees(points) {
                    continue;
                }
                let selected = chosen.iter().any(|x| {
                    matches!(x, Selection::Span { section: s, span: n }
                        if s == section && *n == k)
                });
                let pts = on_screen(points, to_screen);
                // Hovered: a tooltip says why it is not solved.
                if let Some(h) = hover
                    && why.is_none()
                    && crate::plan_net::near(&pts, h, 6.0)
                {
                    why = Some(format!(
                        "{section} not solved in {}: {} — drawn dashed: {}",
                        model.case_name(*k_case),
                        drawn.reason,
                        drawn.from
                    ));
                }
                let (w, col) = if selected {
                    (4.0, egui::Color32::WHITE)
                } else {
                    (2.0, egui::Color32::from_rgb(r, g, b))
                };
                styled_wire(
                    painter,
                    &pts,
                    &crate::scene::UNSOLVED_DASHES,
                    None,
                    egui::Stroke::new(w, col),
                );
            }
        }
        // Those not calculated because their routes are not worked on
        // (drawn faded, from their stringing data, display only): a
        // tooltip and their properties say so.
        if let Some(h) = hover
            && why.is_none()
        {
            let at = [
                c[0] + f64::from(h.x - fr.mid.x) / scale,
                c[1] - f64::from(h.y - fr.mid.y) / scale,
            ];
            why = self
                .net
                .faded_at(model, h, at, scale, 6.0, to_screen)
                .map(|d| d.words());
        }
        if let Some(text) = why {
            response.clone().on_hover_text_at_pointer(text);
        }
    }

    /// What the checks and the tools draw over the line: vegetation, the
    /// safety volumes, the fields, the clearance marks, the sheet
    /// preview, the other users, the usage legend, the measurements.
    fn paint_overlays(
        &mut self,
        painter: &egui::Painter,
        fr: &Frame<'_>,
        sheets: Option<&Result<crate::drawings::Preview, String>>,
    ) {
        let Frame {
            model,
            visible,
            rect,
            ..
        } = *fr;
        let to_screen = fr.to_screen();
        paint_vegetation(painter, rect, &to_screen, &self.vegetation, visible);
        if visible.contains(&crate::scene::Layer::SafetyVolume) {
            crate::safety_volume::paint_plan(painter, rect, &to_screen, &self.safety_volume);
        }
        if visible.contains(&crate::scene::Layer::MagneticField) {
            crate::field_overlay::paint_plan(painter, rect, &to_screen, &self.magnetic_field);
        }
        if visible.contains(&crate::scene::Layer::ElectricField) {
            crate::field_overlay::paint_plan(painter, rect, &to_screen, &self.electric_field);
        }
        for m in &self.marks {
            let p = to_screen(*m);
            if rect.expand(10.0).contains(p) {
                painter.circle_stroke(
                    p,
                    6.0,
                    egui::Stroke::new(
                        2.0,
                        crate::revision::dimmed32(
                            egui::Color32::from_rgb(255, 60, 50),
                            self.marks_stale,
                        ),
                    ),
                );
            }
        }
        self.sheets_drawn = paint_sheets(painter, rect, &to_screen, sheets);
        // Other users: a diamond where they look, their name.
        for (name, at) in &self.peers {
            let p = to_screen(*at);
            if rect.expand(10.0).contains(p) {
                let c = egui::Color32::from_rgb(90, 200, 255);
                let d = 6.0;
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        p + egui::vec2(0.0, -d),
                        p + egui::vec2(d, 0.0),
                        p + egui::vec2(0.0, d),
                        p + egui::vec2(-d, 0.0),
                    ],
                    c,
                    egui::Stroke::new(1.0, egui::Color32::BLACK),
                ));
                painter.text(
                    p + egui::vec2(8.0, -8.0),
                    egui::Align2::LEFT_BOTTOM,
                    name,
                    egui::FontId::proportional(12.0),
                    c,
                );
            }
        }
        if !model.usage_marks.is_empty() {
            crate::loads::paint_usage_legend(painter, rect, model.usage_out_of_date);
        }
        self.measure.paint(painter, &|p| Some(to_screen(p)), None);
        paint_ghost(painter, &self.ghost, &|p| Some(to_screen(p)));
    }
}

/// What the On span window would add, where (light blue): its places as
/// rings, a spread's stretch; `to_screen` none: off this view.
pub(crate) fn paint_ghost(
    painter: &egui::Painter,
    ghost: &crate::span_tool::Ghost,
    to_screen: &dyn Fn([f64; 3]) -> Option<egui::Pos2>,
) {
    if ghost.is_empty() {
        return;
    }
    let [r, g, b, _] = crate::scene::GHOST_COLOR;
    let c = egui::Color32::from_rgb(r, g, b);
    let stretch: Vec<egui::Pos2> = ghost.stretch.iter().filter_map(|p| to_screen(*p)).collect();
    if stretch.len() > 1 {
        painter.add(egui::Shape::line(stretch, egui::Stroke::new(4.0, c)));
    }
    for p in ghost.points.iter().filter_map(|p| to_screen(*p)) {
        painter.circle_stroke(p, 7.0, egui::Stroke::new(2.5, c));
        painter.circle_filled(p, 2.5, c);
    }
}

/// What a frame's parts share: the model and the case shown, the kinds
/// picked, the layers visible; where the view is, its middle, the project
/// coordinates there and the pixels per metre.
#[derive(Clone, Copy)]
struct Frame<'a> {
    model: &'a Model,
    case: usize,
    snaps: &'a selection::Snaps,
    visible: &'a std::collections::HashSet<crate::scene::Layer>,
    /// The survey points drawn.
    survey: &'a [[f64; 3]],
    rect: egui::Rect,
    mid: egui::Pos2,
    c: [f64; 2],
    scale: f64,
    /// How far from the pointer a click picks, px (the snap distance,
    /// 2 px less).
    radius: f64,
}

impl Frame<'_> {
    /// Where a point is on the screen.
    fn to_screen(self) -> impl Fn([f64; 3]) -> egui::Pos2 + Copy + use<> {
        let Frame { mid, c, scale, .. } = self;
        move |p: [f64; 3]| {
            egui::pos2(
                mid.x + ((p[0] - c[0]) * scale) as f32,
                mid.y - ((p[1] - c[1]) * scale) as f32,
            )
        }
    }
}

/// What a click at `pos` picks, the case of the copy picked, the point it
/// snapped to (screen): the one search of the clicks and the snap marker.
/// The plan view draws no LiDAR points: none can be clicked.
fn pick_at(fr: &Frame<'_>, pos: egui::Pos2) -> (Selection, Option<usize>, Option<[f64; 2]>) {
    let to_screen = fr.to_screen();
    selection::pick_shown_at(
        fr.model,
        fr.case,
        fr.snaps,
        [f64::from(pos.x), f64::from(pos.y)],
        fr.radius,
        &|p| {
            let q = to_screen(p);
            Some(([f64::from(q.x), f64::from(q.y)], 0.0))
        },
        &selection::LidarShown::Nothing,
        fr.survey,
    )
}

/// What the snap marker's place depends on besides the pointer: where
/// the view is, the case, the snaps, the snap distance.
fn view_key(fr: &Frame<'_>, distance: f32) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    [fr.c[0], fr.c[1], fr.scale].map(f64::to_bits).hash(&mut h);
    [fr.mid.x, fr.mid.y, distance]
        .map(f32::to_bits)
        .hash(&mut h);
    (fr.case, &fr.snaps.0).hash(&mut h);
    h.finish()
}

/// What a click of the tool button at `pos` finds there.
fn find_use(fr: &Frame<'_>, pos: egui::Pos2) -> selection::Use {
    let Frame {
        model,
        case,
        mid,
        c,
        scale,
        ..
    } = *fr;
    let to_screen = fr.to_screen();
    let target = pick_at(fr, pos).0;
    let (x, y) = (
        c[0] + f64::from(pos.x - mid.x) / scale,
        c[1] - f64::from(pos.y - mid.y) / scale,
    );
    // Without ground: the height of the nearest structure's base.
    let z = model.ground_at(x, y).unwrap_or_else(|| {
        model
            .line
            .structures
            .iter()
            .min_by(|a, b| {
                let d = |s: &&ohl_line::Structure| (s.position[0] - x).hypot(s.position[1] - y);
                d(a).total_cmp(&d(b))
            })
            .map_or(model.origin[2], |s| s.position[2])
    });
    let on = selection::on_span(
        model,
        case,
        &target,
        [f64::from(pos.x), f64::from(pos.y)],
        |p| {
            let q = to_screen(p);
            Some([f64::from(q.x), f64::from(q.y)])
        },
    );
    selection::Use {
        target,
        at: Some([x, y, z]),
        on,
    }
}

/// The profile's cut (A to B, yellow), and while two clicks are asked
/// for, those made and the line to the pointer.
fn paint_profile_line(
    painter: &egui::Painter,
    fr: &Frame<'_>,
    plan: &PlanView,
    hover: Option<egui::Pos2>,
) {
    let to_screen = fr.to_screen();
    let s = |p: [f64; 2]| to_screen([p[0], p[1], 0.0]);
    let yellow = egui::Color32::from_rgb(250, 220, 60);
    let stroke = egui::Stroke::new(1.5, yellow);
    let mark = |p: egui::Pos2, name: &str| {
        painter.circle_stroke(p, 4.0, stroke);
        painter.text(
            p + egui::vec2(6.0, -6.0),
            egui::Align2::LEFT_BOTTOM,
            name,
            egui::FontId::proportional(13.0),
            yellow,
        );
    };
    if let Some(picks) = &plan.two_points {
        if let Some(a) = picks.first() {
            mark(s(*a), "A");
            if let Some(h) = hover {
                painter.add(egui::Shape::dashed_line(&[s(*a), h], stroke, 6.0, 4.0));
            }
        }
    } else if let Some([a, b]) = plan.profile_line {
        painter.add(egui::Shape::dashed_line(&[s(a), s(b)], stroke, 6.0, 4.0));
        mark(s(a), "A");
        mark(s(b), "B");
    }
}

/// The alignments' centrelines and every alignment point.
/// The coded survey points that are targets (O28): the profile's symbol
/// in the class's colour, the code beside it where there is room (classes
/// hidden in the display options left out).
fn paint_survey_targets(
    painter: &egui::Painter,
    rect: egui::Rect,
    to_screen: &dyn Fn([f64; 3]) -> egui::Pos2,
    model: &Model,
) {
    let Some(s) = &model.survey else { return };
    let room = rect.expand(8.0);
    // Turned off (O37 part 2): grey rings; filtered out: not drawn.
    if let Some((_, kept)) = &s.kept {
        for p in kept
            .points
            .iter()
            .filter(|p| p.state == ohl_session::survey::State::Off)
        {
            let q = to_screen(p.xyz);
            if room.contains(q) {
                painter.circle_stroke(q, 2.5, egui::Stroke::new(1.0, crate::profile::OFF_GREY));
            }
        }
    }
    let mut labels = crate::profile::LabelRoom::default();
    for t in s.split.targets.iter().filter(|t| t.is_object()) {
        if model.hidden_classes.contains(&t.class) {
            continue;
        }
        let q = to_screen(t.xyz);
        if !room.contains(q) {
            continue;
        }
        let col = crate::scene::class_color(&model.scheme, t.class)
            .map_or(egui::Color32::GRAY, |c| {
                egui::Color32::from_rgb(c[0], c[1], c[2])
            });
        painter.add(crate::profile::survey_symbol(q, col));
        if labels.take(q) {
            painter.text(
                q + egui::vec2(5.0, -5.0),
                egui::Align2::LEFT_BOTTOM,
                &t.code,
                egui::FontId::proportional(10.0),
                col,
            );
        }
    }
}

fn paint_alignments(painter: &egui::Painter, fr: &Frame<'_>, selection: &Selection) {
    let model = fr.model;
    let to_screen = fr.to_screen();
    let line = &model.line;
    for r in model.alignment_views().iter() {
        let pts: Vec<egui::Pos2> = r.centreline(line).into_iter().map(to_screen).collect();
        painter.add(egui::Shape::line(
            pts,
            egui::Stroke::new(1.0, egui::Color32::from_rgb(90, 200, 220)),
        ));
    }
    // Every alignment point in view (those on no alignment too).
    let chosen: Vec<&String> = selection::all_selected(selection, model)
        .filter_map(|x| match x {
            Selection::AlignmentPoint { id } => Some(id),
            _ => None,
        })
        .collect();
    let room = fr.rect.expand(10.0);
    let mut dots = Dots::default();
    for a in &line.alignment_points {
        let at = to_screen(a.position);
        if !room.contains(at) {
            continue;
        }
        let selected = chosen.contains(&&a.id);
        let color = if selected {
            egui::Color32::WHITE
        } else {
            egui::Color32::from_rgb(90, 200, 220)
        };
        if !selected && !dots.shows(at, color) {
            continue;
        }
        painter.circle_filled(at, if selected { 5.0 } else { 3.0 }, color);
    }
}

/// The other project lines, in their colours.
fn paint_other_lines(painter: &egui::Painter, fr: &Frame<'_>) {
    let Frame {
        model,
        case,
        rect,
        c,
        scale,
        ..
    } = *fr;
    let to_screen = fr.to_screen();
    let cull = Cull::new(rect, c, scale, 20.0);
    // Other project lines, in their colours.
    // (The cases shown for the line, and those of each section, asked
    // once: not for every shape of every case.)
    let shown = model.shown(case);
    let mut cases_of: std::collections::HashMap<&str, Vec<usize>> =
        std::collections::HashMap::new();
    for other in &model.other_lines {
        let col = color(other.color);
        let whole = model.other_lines_whole;
        let d = &other.differs;
        // As the working line: each section in its display cases,
        // jumpers in the cases shown.
        for (k, solved) in other.cases.iter().enumerate() {
            for shape in &solved.shapes {
                if !cases_of
                    .entry(shape.section.as_str())
                    .or_insert_with(|| model.section_cases_beside(&shape.section, case))
                    .contains(&k)
                    || !(whole || d.sections.contains(&shape.section))
                {
                    continue;
                }
                for span in shape.spans.iter().filter(|s| cull.sees(&s.points)) {
                    let pts = on_screen(&span.points, to_screen);
                    painter.add(egui::Shape::line(pts, egui::Stroke::new(1.5, col)));
                }
            }
            if shown.contains(&k) {
                for j in solved
                    .jumpers
                    .iter()
                    .filter(|j| whole || d.jumpers.contains(&j.jumper))
                    .filter(|j| cull.sees(&j.points))
                {
                    let pts = on_screen(&j.points, to_screen);
                    painter.add(egui::Shape::line(pts, egui::Stroke::new(1.0, col)));
                }
            }
        }
        for st in other
            .line
            .structures
            .iter()
            .filter(|s| whole || d.structures.contains(&s.id))
        {
            let p = to_screen(st.position);
            if rect.expand(10.0).contains(p) {
                painter.circle_stroke(p, 4.0, egui::Stroke::new(1.5, col));
            }
        }
    }
}

/// What the labels were placed for ([`PlanView::place_labels`]).
#[derive(Debug, Clone, PartialEq)]
struct LabelsKey {
    /// What the plan draws of the line ([`crate::plan_net::PlanNet::made`]),
    /// its middle, scale and place on the screen, the pixels of a point.
    place: (u64, [f64; 2], f64, egui::Rect, f32),
    chosen: Vec<String>,
    display: crate::annotations::SectionDisplay,
}

/// The labels placed: the sections' and the objects', and the structures'
/// names (written over the structures).
#[derive(Debug, Default)]
struct Labels {
    notes: Vec<crate::annotations::Written>,
    names: Vec<crate::annotations::Written>,
}

/// The labels: the structures' names, the section labels and sags, the
/// objects' labels, where they are written; `chosen`: the structures
/// selected.
fn labels_placed(painter: &egui::Painter, fr: &Frame<'_>, chosen: &[String]) -> Labels {
    let Frame {
        model,
        case,
        rect,
        c,
        scale,
        ..
    } = *fr;
    let to_screen = fr.to_screen();
    let line = &model.line;
    let _s = crate::perf::span("plan labels placed");
    let name_color = egui::Color32::from_gray(200);
    let mut placer = crate::annotations::Placer::default();
    // The structures' names first, at every zoom: they take their
    // place before any other label; where they would overlap, the
    // first one in line order is written (the selected one always).
    let plan = crate::annotations::View::Plan as usize;
    let with_description =
        model.section_display.structure_label[plan] && model.section_display.descriptions[plan];
    let mut out = Labels::default();
    let is_selected = |s: &ohl_line::Structure| chosen.contains(&s.id);
    // The other routes hidden (Versions › Working on…): their names too.
    let hidden = model
        .hide_other_routes
        .then(|| model.scope_kept())
        .flatten();
    let shown = |s: &ohl_line::Structure| {
        is_selected(s) || hidden.as_ref().is_none_or(|x| x.structures.contains(&s.id))
    };
    for s in line.structures.iter().filter(|s| is_selected(s)).chain(
        line.structures
            .iter()
            .filter(|s| !is_selected(s) && shown(s)),
    ) {
        let p = to_screen(s.position);
        // (Its corner where a name is written already: it would be left
        // out, not laid out for it.)
        if !rect.expand(20.0).contains(p)
            || !is_selected(s) && !placer.free(p + egui::vec2(6.0, -6.0))
        {
            continue;
        }
        let text = if with_description && !s.description.trim().is_empty() {
            format!("{} — {}", s.id, s.description.trim())
        } else {
            s.id.clone()
        };
        let font = egui::FontId::proportional(11.0);
        let galley = painter.layout_no_wrap(text.clone(), font.clone(), name_color);
        let at = egui::Align2::LEFT_BOTTOM.anchor_size(p + egui::vec2(6.0, -6.0), galley.size());
        if is_selected(s) {
            placer.force(at);
        } else if !placer.reserve(at) {
            continue;
        }
        out.names.push(crate::annotations::Written {
            at: at.min,
            text,
            font,
            color: name_color,
        });
    }
    // Section labels and sags: of the spans in view, long enough on
    // the screen (the others are not made).
    let in_view = Cull::new(rect, c, scale, 60.0);
    let keep = |pts: &[[f64; 3]], mid: [f64; 3]| {
        let (Some(a), Some(b)) = (pts.first(), pts.last()) else {
            return false;
        };
        in_view.sees(&[mid])
            && to_screen(*a).distance(to_screen(*b)) >= crate::annotations::MIN_SPAN_PX
    };
    for note in crate::annotations::notes_where(model, case, crate::annotations::View::Plan, keep) {
        out.notes
            .extend(placer.place(painter, to_screen(note.at), &note));
    }
    // Labels of the structures' points, strings, wire points (their
    // names are written above).
    for note in
        crate::annotations::object_notes_unnamed(model, case, crate::annotations::View::Plan, None)
    {
        let p = to_screen(note.at);
        if rect.contains(p) {
            out.notes.extend(placer.place(painter, p, &note));
        }
    }
    out
}

/// Dots that would lie on one drawn already: of those of one colour with
/// their middles in the same square of 2 pixels, themselves 6 px wide and
/// more, only the first is drawn (2026-12-17: a whole country has dozens
/// in a pixel). Of translucent ones, one as dense as all of them on each
/// other ([`Dots::faint`]), so that they look as before.
#[derive(Default)]
struct Dots {
    seen: std::collections::HashSet<(i32, i32, egui::Color32)>,
    /// The translucent ones: where the first lies, how many, in the order
    /// they came.
    faint: Vec<(egui::Pos2, u32, egui::Color32)>,
    faint_at: std::collections::HashMap<(i32, i32, egui::Color32), usize>,
}

impl Dots {
    /// Whether the dot at `p` is to be drawn now: an opaque one first in
    /// its square; a translucent one is kept for [`Dots::faint`].
    fn shows(&mut self, p: egui::Pos2, color: egui::Color32) -> bool {
        let square = |v: f32| (v / 2.0).floor() as i32;
        let key = (square(p.x), square(p.y), color);
        if color.a() == 255 {
            return self.seen.insert(key);
        }
        let next = self.faint.len();
        let k = *self.faint_at.entry(key).or_insert(next);
        if k == next {
            self.faint.push((p, 0, color));
        }
        self.faint[k].1 += 1;
        false
    }

    /// The translucent dots, `radius` px: one for those of a square, as
    /// dense as they are on each other (1 − (1 − a)ⁿ).
    fn faint(self, radius: f32) -> Vec<egui::Shape> {
        self.faint
            .into_iter()
            .map(|(p, n, c)| {
                let [r, g, b, a] = c.to_srgba_unmultiplied();
                let clear = (1.0 - f32::from(a) / 255.0).powi(n.min(64) as i32);
                let a = (255.0 * (1.0 - clear)).round() as u8;
                egui::Shape::circle_filled(
                    p,
                    radius,
                    egui::Color32::from_rgba_unmultiplied(r, g, b, a),
                )
            })
            .collect()
    }
}

/// The structures: a dot each (white when selected, faded off the route
/// worked on and under the others, coloured by usage), of those on each
/// other one ([`Dots`]).
fn paint_structures(painter: &egui::Painter, fr: &Frame<'_>, chosen: &[String], off: &[bool]) {
    let Frame { model, rect, .. } = *fr;
    let to_screen = fr.to_screen();
    let room = rect.expand(20.0);
    let faded = crate::plan_net::faded();
    let mut dots = Dots::default();
    // (The faded ones under the others.)
    let below = painter.add(egui::Shape::Noop);
    for (n, s) in model.line.structures.iter().enumerate() {
        let p = to_screen(s.position);
        if !room.contains(p) {
            continue;
        }
        let selected = chosen.contains(&s.id);
        let off = off.get(n).copied().unwrap_or(false);
        if off && !selected && model.hide_other_routes {
            continue;
        }
        let color = if selected {
            egui::Color32::WHITE
        } else if off {
            faded
        } else if let Some(m) = model.usage_marks.get(&s.id) {
            // Coloured by usage (a legend below).
            let [r, g, b] = m.color();
            egui::Color32::from_rgb(r, g, b)
        } else {
            egui::Color32::from_gray(215)
        };
        if !selected && !dots.shows(p, color) {
            continue;
        }
        painter.circle_filled(p, if selected { 6.0 } else { 3.5 }, color);
    }
    painter.set(below, egui::Shape::Vec(dots.faint(3.5)));
}

/// The scale bar, north, and the cursor's project coordinates.
fn paint_scale_bar(painter: &egui::Painter, fr: &Frame<'_>, response: &egui::Response) {
    let Frame {
        rect,
        mid,
        c,
        scale,
        ..
    } = *fr;
    // Scale bar.
    let target = 120.0 / scale;
    let nice = [1.0, 2.0, 5.0]
        .iter()
        .flat_map(|m| (-2..6).map(move |e| m * 10f64.powi(e)))
        .filter(|v| *v <= target)
        .fold(1.0, f64::max);
    let len = (nice * scale) as f32;
    let a = rect.left_bottom() + egui::vec2(12.0, -14.0);
    painter.line_segment(
        [a, a + egui::vec2(len, 0.0)],
        egui::Stroke::new(2.0, egui::Color32::from_gray(200)),
    );
    painter.text(
        a + egui::vec2(len + 6.0, 0.0),
        egui::Align2::LEFT_CENTER,
        format!("{nice} m"),
        egui::FontId::proportional(11.0),
        egui::Color32::from_gray(200),
    );
    painter.text(
        rect.right_top() + egui::vec2(-10.0, 10.0),
        egui::Align2::RIGHT_TOP,
        "N",
        egui::FontId::proportional(13.0),
        egui::Color32::from_gray(200),
    );
    // The cursor's project coordinates (2026-10-25: to place a point
    // at a given easting and northing).
    if let Some(pos) = response.hover_pos() {
        let e = c[0] + f64::from(pos.x - mid.x) / scale;
        let n = c[1] - f64::from(pos.y - mid.y) / scale;
        painter.text(
            rect.right_bottom() + egui::vec2(-10.0, -8.0),
            egui::Align2::RIGHT_BOTTOM,
            format!("E {e:.2}  N {n:.2}"),
            egui::FontId::monospace(11.0),
            egui::Color32::from_gray(200),
        );
    }
}

#[cfg(test)]
mod dots_tests {
    use super::Dots;
    use eframe::egui;

    /// Opaque dots in one square of 2 px: the first only. Translucent
    /// ones: one, as dense as all of them on each other, so that the
    /// network of routes not worked on looks as when each was drawn.
    #[test]
    fn dots_on_each_other_are_drawn_once_as_dense_as_all() {
        let mut d = Dots::default();
        let grey = egui::Color32::from_gray(215);
        assert!(d.shows(egui::pos2(10.2, 10.2), grey));
        assert!(!d.shows(egui::pos2(11.9, 10.4), grey), "the same square");
        assert!(d.shows(egui::pos2(12.0, 10.4), grey));
        let faded = crate::plan_net::faded();
        for k in 0..10 {
            assert!(!d.shows(egui::pos2(20.0 + 0.1 * k as f32, 20.0), faded));
        }
        assert!(!d.shows(egui::pos2(40.0, 20.0), faded));
        let shapes = d.faint(3.5);
        assert_eq!(shapes.len(), 2);
        let alpha = |s: &egui::Shape| match s {
            egui::Shape::Circle(c) => c.fill.to_srgba_unmultiplied()[3],
            _ => panic!("a circle"),
        };
        let one = f64::from(faded.to_srgba_unmultiplied()[3]) / 255.0;
        let ten = 255.0 * (1.0 - (1.0 - one).powi(10));
        assert!(
            (f64::from(alpha(&shapes[0])) - ten).abs() <= 1.0,
            "{}",
            alpha(&shapes[0])
        );
        assert!(alpha(&shapes[1]).abs_diff(faded.to_srgba_unmultiplied()[3]) <= 1);
    }
}
