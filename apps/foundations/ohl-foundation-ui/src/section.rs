// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A cut through the foundation with the layers of the ground and the water:
//! from the measures in the two files alone, nothing calculated. The layers
//! ([`crate::ground_drawing`]) are told apart by a pattern and a number, never
//! by colour alone. The steel inside is drawn as if the concrete were
//! glass, its sizes beside it ([`crate::section_steel`]).

use eframe::egui;
use egui::{Align2, Color32, FontId, Pos2, Rect, Shape as Paint, Stroke, Vec2, pos2, vec2};
use ohl_foundation_model::bodies::{Body, Part as Of, Shape};
use ohl_foundation_model::ground::GroundProfile;
use ohl_ui::tool_window;

use crate::ground_drawing::{self, DRAWN, MARKS, Place, VALUES, corners, pattern, spread, step};
use crate::handles::{Paper, View};
use crate::lie::Lie;
use crate::measures::{Measure, Under};
use crate::of_line::OfLine;
use crate::pages::Page;
use crate::panel::{FoundationPanel, Host};
use crate::picked::Picked;
use crate::section_steel::{self, Steel};
use crate::slope_section;
use crate::undersides::undersides;

/// Its section of the user guide.
pub const SECTION_GUIDE: (&str, &str) = ("user-guide/foundations-app", "the-section");

const INTRO: &str = "A cut through the foundation, drawn to scale from the two files.";
const MORE: &str = "The number and the pattern tell the layers apart; a pattern says nothing of \
     the kind of ground. Concrete is grey with its width and height written in it; what stands \
     before or behind the cut, as raked piles do, is drawn with a broken line. The surface, \
     the layers and the water slope as they do in the cut; the depths are those below the surface \
     at the foot. Values to be confirmed at the site say so. The steel inside is drawn as if the \
     concrete were glass, before and behind the cut too: bars as lines, those that run towards you \
     as dots; what is in the same place as something else has a ring round it. Nothing here is \
     calculated.";

const BOREHOLES_HELP: &str = "As wide as the boreholes up to 5 m beside the cut stand apart, and as \
     deep as the layers go in them. On the page Ground layers their undersides can be dragged there";

/// Room for the depths, px.
const SCALE: f32 = 44.0;
/// Room for the sizes of the steel inside, px.
const SIZES: f32 = 170.0;

/// The tick that draws the steel.
pub const STEEL_INSIDE: &str = "Steel inside";

/// The cut shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Cut {
    /// Along the line (else across it).
    pub along: bool,
    /// The foot it goes through.
    pub foot: usize,
    /// All feet in the cut, not that one only.
    pub all: bool,
    /// As wide as the boreholes beside it.
    pub holes: bool,
}

/// The tick that draws the Section as wide.
pub const AS_WIDE: &str = "As far as the boreholes";

/// A body in the cut: right and up, m.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Flat {
    /// Cut through.
    Rect { min: [f64; 2], max: [f64; 2] },
    /// A pile between two points on its axis, as wide as it is; `off`: before
    /// or behind the cut.
    Pile {
        from: [f64; 2],
        to: [f64; 2],
        diameter: f64,
        off: bool,
    },
}

/// `bodies` in the upright plane through `foot`, along the line or across it.
/// Of the piles those of the feet the plane goes through, before and behind it
/// too.
fn flat(bodies: &[Body], feet: &[[f64; 3]], cut: Cut) -> Vec<(Of, Flat)> {
    let Some(through) = feet.get(cut.foot) else {
        return Vec::new();
    };
    // `h` runs to the right of the drawing, `o` out of it.
    let (h, o) = if cut.along { (1, 0) } else { (0, 1) };
    let at = through[o];
    (bodies.iter())
        .filter_map(|b| {
            let in_row = b.foot.is_none_or(|k| (feet[k][o] - at).abs() < 0.05);
            let flat = match b.shape {
                Shape::Box { min, max } => (min[o] <= at && at <= max[o]).then_some(Flat::Rect {
                    min: [min[h], min[2]],
                    max: [max[h], max[2]],
                }),
                Shape::Round { from, to, diameter } if b.part == Of::Pile => {
                    let out = |p: [f64; 3]| (p[o] - at).abs() > diameter / 2.0;
                    in_row.then_some(Flat::Pile {
                        from: [from[h], from[2]],
                        to: [to[h], to[2]],
                        diameter,
                        off: out(from) || out(to),
                    })
                }
                Shape::Round { from, to, diameter } => {
                    let half = (diameter / 2.0).powi(2) - (from[o] - at).powi(2);
                    (half > 0.0).then(|| Flat::Rect {
                        min: [from[h] - half.sqrt(), from[2].min(to[2])],
                        max: [from[h] + half.sqrt(), from[2].max(to[2])],
                    })
                }
            };
            flat.map(|f| (b.part, f))
        })
        .collect()
}

impl Flat {
    /// Its corners: the lowest right and up, the highest.
    fn hull(&self) -> [[f64; 2]; 2] {
        match *self {
            Self::Rect { min, max } => [min, max],
            Self::Pile {
                from, to, diameter, ..
            } => {
                let r = diameter / 2.0;
                [
                    [from[0].min(to[0]) - r, from[1].min(to[1])],
                    [from[0].max(to[0]) + r, from[1].max(to[1])],
                ]
            }
        }
    }
}

impl FoundationPanel {
    /// The cut through the foundation and the ground picked.
    pub fn section(&mut self, ui: &mut egui::Ui, host: &Host) {
        self.refresh(host, ui.ctx());
        tool_window::intro(ui, INTRO, MORE, "foundation-section", || {
            (host.guide)(SECTION_GUIDE)
        });
        let feet = &host.feet;
        let mut cut = self.cut;
        cut.foot = cut.foot.min(feet.len().saturating_sub(1));
        let mut body = self.body;
        let slope = (self.current())
            .and_then(|s| Some((s.answer.results.slope.as_ref()?, &s.answer.loads)))
            .filter(|(s, _)| s.missing.is_empty());
        body.shown &= slope.is_some();
        ui.horizontal_wrapped(|ui| {
            for (along, name) in [(false, "Across the line"), (true, "Along the line")] {
                if ui.radio(!body.shown && cut.along == along, name).clicked() {
                    (cut.along, body.shown) = (along, false);
                }
            }
            let choice = egui::RadioButton::new(body.shown, slope_section::CHOICE);
            if ui
                .add_enabled(slope.is_some(), choice)
                .on_hover_text("The body of ground with the lowest F, cut along the way it slides")
                .on_disabled_hover_text(slope_section::NOT_THERE)
                .clicked()
            {
                body.shown = true;
            }
        });
        if let Some((s, loads)) = slope.filter(|_| body.shown) {
            slope_section::ui(ui, &mut body, s, loads);
            (self.cut, self.body) = (cut, body);
            return;
        }
        self.body = body;
        ui.horizontal_wrapped(|ui| {
            if feet.len() > 1 {
                let name = |k: usize| {
                    let [x, y, _] = feet[k];
                    let side = if x < 0.0 { "left" } else { "right" };
                    let way = if y < 0.0 { "behind" } else { "ahead" };
                    format!("Foot {}: {way}, {side}", k + 1)
                };
                egui::ComboBox::from_id_salt("foundation-cut-foot")
                    .selected_text(name(cut.foot))
                    .show_ui(ui, |ui| {
                        for k in 0..feet.len() {
                            ui.selectable_value(&mut cut.foot, k, name(k));
                        }
                    });
                ui.checkbox(&mut cut.all, "All feet in the cut");
            }
            let holes = self.ground.as_ref().and_then(Picked::shown);
            if holes.is_some_and(|g| !g.boreholes.is_empty()) {
                ui.checkbox(&mut cut.holes, AS_WIDE)
                    .on_hover_text(BOREHOLES_HELP);
            }
            if let Some(mut on) = self.steel_shown()
                && ui.checkbox(&mut on, STEEL_INSIDE).changed()
            {
                self.show_steel(on);
            }
        });
        self.cut = cut;
        let ghost = self.ghost();
        let foundation =
            (ghost.as_ref()).or_else(|| self.foundation.as_ref().and_then(Picked::drawn));
        let ground = (self.ground.as_ref()).and_then(|p| p.shown().zip(p.shown_values()));
        let there = ground.map(|(g, _)| OfLine::on_terrain(host.of_line.as_ref(), g));
        let mut ground = there.as_deref().zip(ground.map(|g| g.1));
        let mut notes = Vec::new();
        // (Boreholes by coordinates, and no line says where it stands.)
        if let Some((g, _)) = ground
            && !g.boreholes.is_empty()
            && let Err(e) = g.under([0.0; 2])
        {
            notes.push(format!("The ground is not drawn: {e}."));
            ground = None;
        }
        if foundation.is_none() && ground.is_none() {
            ui.weak("Nothing to draw: pick a foundation and a ground in the Foundation panel.");
            for n in &notes {
                ui.colored_label(crate::notes::colour(ui, n), n);
            }
            return;
        }
        for (what, there, old) in [
            (
                "foundation",
                foundation.is_some(),
                ghost.is_none()
                    && (self.foundation.as_ref())
                        .is_some_and(|p| p.read.is_err() && !p.drawn_early()),
            ),
            (
                "ground",
                ground.is_some(),
                self.ground.as_ref().is_some_and(|p| p.read.is_err()),
            ),
        ] {
            if !there && notes.is_empty() {
                notes.push(format!("No {what} that reads is picked."));
            } else if there && old {
                notes.push(format!("The {what} is drawn as it was when it last read."));
            }
        }
        if let Some((g, _)) = ground
            && let Some(a) = g.slope.as_ref().filter(|a| a.value.si() > 0.0)
            && g.slope_direction.is_none()
        {
            let deg = a.value.si().to_degrees();
            notes.push(format!(
                "The ground falls by {deg:.0} deg, not said where to: drawn level."
            ));
        }
        if ghost.is_some() {
            notes.push(
                if self.is_piling() {
                    "The micropiles being added are drawn with it, not in place yet."
                } else if self.is_copying() {
                    "The foundation is the one to be copied, not in place yet."
                } else {
                    "The foundation is the one being added, not in place yet."
                }
                .to_owned(),
            );
        }
        for n in &notes {
            ui.colored_label(crate::notes::colour(ui, n), n);
        }
        let lie = Lie::new(ground.map(|g| g.0), foundation, feet, cut.foot);
        let bodies = foundation.map_or(Vec::new(), |f| lie.bodies(f, feet, host.pole));
        let foot = feet.get(cut.foot).copied().unwrap_or_default();
        let governs = self.governs();
        let steel = (self.steel().filter(|_| ghost.is_none()))
            .map(|f| section_steel::of(f, &bodies, feet, cut, &governs));
        let drawn = Drawn {
            flat: &flat(&bodies, feet, cut),
            steel: steel.as_ref(),
        };
        let held = self.handles.sheet();
        let (response, sheet) = draw(ui, &drawn, ground, cut, foot, &lie, held);
        let on = OnSheet {
            sheet,
            corner: response.rect.min,
            along: cut.along,
        };
        let mut all = self.sizes(host, Some(cut));
        all.extend(self.depths(&lie, &on, foot, response.rect));
        self.drag_sizes(ui, &response, &on, all, View::Section(sheet));
    }
}

/// Where a layer's underside is taken hold of, px from the left of the
/// drawing: beside the depths.
const HOLD: f32 = SCALE + 34.0;

impl FoundationPanel {
    /// The undersides of the layers that can be dragged now, in the cut `on`
    /// is drawn of, through `foot`, in `room`.
    fn depths(&self, lie: &Lie, on: &OnSheet, foot: [f64; 3], room: Rect) -> Vec<Measure> {
        let ground = (self.ground.as_ref())
            .filter(|p| self.page == Page::Ground && p.drawn_now && !self.uses_a_tool());
        let Some((p, g)) = ground.and_then(|p| Some((p, p.shown()?))) else {
            return Vec::new();
        };
        let (h, o) = if on.along { (1, 0) } else { (0, 1) };
        let mut at = [foot[0], foot[1]];
        at[h] = on.sheet.across(HOLD);
        let in_cut = |place: [f64; 2]| {
            let x = on.sheet.at(on.corner, [place[h], 0.0]).x;
            (place[o] - foot[o]).abs() <= DRAWN && x > room.left() + SCALE && x < room.right()
        };
        let mut all = undersides(p, g, lie, at, in_cut);
        all.retain(|m| on.place(m.at).is_some_and(|at| room.contains(at)));
        all
    }
}

/// Where the drawing lies in its place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Sheet {
    /// The structure's middle at the height `level`, from the corner, px.
    zero: Vec2,
    /// px for a metre.
    scale: f32,
    level: f64,
}

impl Sheet {
    #[allow(clippy::cast_possible_truncation)]
    fn at(&self, corner: Pos2, [h, z]: [f64; 2]) -> Pos2 {
        let off = vec2(h as f32, (self.level - z) as f32) * self.scale;
        corner + self.zero + off
    }

    /// How far right in the drawing the place `x` px from its left is, m.
    fn across(&self, x: f32) -> f64 {
        f64::from((x - self.zero.x) / self.scale)
    }
}

/// The drawing as something to drag sizes on.
struct OnSheet {
    sheet: Sheet,
    corner: Pos2,
    along: bool,
}

impl Paper for OnSheet {
    fn place(&self, p: [f64; 3]) -> Option<Pos2> {
        let h = p[usize::from(self.along)];
        Some(self.sheet.at(self.corner, [h, p[2]]))
    }

    fn pull(&self, m: &Measure, at: Pos2) -> Option<f64> {
        /// Of a way that goes more out of the sheet than along it nothing is
        /// seen.
        const SEEN: f64 = 0.35;
        let out = [m.out[usize::from(self.along)], m.out[2]];
        let long = out[0].hypot(out[1]);
        let off = (at - self.place(m.at)?) / self.sheet.scale;
        let by = f64::from(off.x) * out[0] - f64::from(off.y) * out[1];
        (long > SEEN).then(|| by / (long * long))
    }
}

/// Whether `m` is dragged in the cut `cut` through the foot at `foot`.
pub(crate) fn in_cut(m: &Measure, bodies: &[Body], cut: Cut, foot: [f64; 3]) -> bool {
    let o = usize::from(!cut.along);
    match m.under {
        Under::Foot(k) => k == cut.foot,
        Under::All => true,
        Under::Beam(k) => bodies.get(k).is_some_and(|b| match b.shape {
            Shape::Box { min, max } => min[o] <= foot[o] && foot[o] <= max[o],
            Shape::Round { .. } => false,
        }),
    }
}

/// What is drawn in the ground.
struct Drawn<'a> {
    flat: &'a [(Of, Flat)],
    steel: Option<&'a Steel>,
}

/// Draws `drawn` in the ground as it lies; `held`: where it stays while a size
/// is dragged (else as large as it goes). What it is drawn on, and where.
#[allow(clippy::cast_possible_truncation)]
fn draw(
    ui: &mut egui::Ui,
    drawn: &Drawn,
    ground: Option<(&GroundProfile, &toml::Table)>,
    cut: Cut,
    foot: [f64; 3],
    lie: &Lie,
    held: Option<Sheet>,
) -> (egui::Response, Sheet) {
    let flat = drawn.flat;
    let size = ui.available_size().max(vec2(420.0, 240.0));
    let (r, p) = ui.allocate_painter(size, egui::Sense::click_and_drag());
    let area = r.rect.shrink(4.0);
    let dark = ui.visuals().dark_mode;
    let ink = ui.visuals().text_color();
    let faint = ink.gamma_multiply(0.45);
    let paper = ui.visuals().panel_fill;
    let water = if dark {
        Color32::from_rgb(90, 170, 255)
    } else {
        Color32::from_rgb(0, 90, 190)
    };
    let small = FontId::proportional(12.0);

    // What has to be seen: the foot's own bodies, or all in the cut.
    let middle = foot[usize::from(cut.along)];
    let plan = |h: f64| match cut.along {
        true => [foot[0], h],
        false => [h, foot[1]],
    };
    let surface = lie.surface(plan(middle));
    let near: Vec<[[f64; 2]; 2]> = (flat.iter().map(|(_, f)| f.hull()))
        .filter(|h| {
            // (With the steel that foot alone: bars are small.)
            let one = drawn.steel.is_some() && !cut.all;
            let there = h[0][0] <= middle && middle <= h[1][0];
            cut.all || there || (!one && (h[1][0] - h[0][0]) < 1.5)
        })
        .collect();
    let mut left = f64::INFINITY;
    let mut right = f64::NEG_INFINITY;
    let mut low = f64::INFINITY;
    let mut high = surface;
    // (Beams run on to the next foot: cut off at the edge.)
    for ((of, _), h) in flat.iter().zip(flat.iter().map(|(_, f)| f.hull())) {
        if !near.contains(&h) {
            continue;
        }
        let across = [h[0][0] - middle, h[1][0] - middle];
        let of_this = cut.all || (*of != Of::Beam && across[0].abs().min(across[1].abs()) < 4.0);
        if of_this {
            left = left.min(h[0][0]);
            right = right.max(h[1][0]);
        }
        low = low.min(h[0][1]);
        high = high.max(h[1][1]);
    }
    if left > right {
        (left, right) = (middle - 1.0, middle + 1.0);
    }
    let mut deep = if low.is_finite() { surface - low } else { 0.0 };
    // The undersides of the boreholes beside it: how deep from here.
    let mut in_them: f64 = 0.0;
    let (h, o) = if cut.along { (1, 0) } else { (0, 1) };
    let beside = lie
        .boreholes()
        .filter(|(at, _)| cut.holes && (at[o] - foot[o]).abs() <= DRAWN);
    for (at, b) in beside {
        (left, right) = (left.min(at[h]), right.max(at[h]));
        let there = lie.surface(at);
        let found = b.layers.iter().rev().skip(1).map(|l| l.to.si());
        in_them = found.fold(in_them, |m, to| m.max(surface - there + to));
    }
    let margin = ((right - left) * 0.12).max(0.4);
    (left, right) = (left - margin, right + margin);
    for h in [left, right] {
        high = high.max(lie.surface(plan(h)));
    }
    if let Some(g) = lie.under(plan(middle)) {
        // The last underside, and the water, where they are not far below.
        let more = (g.layers.iter().filter_map(|l| l.to))
            .map(|t| t.si())
            .chain(
                g.water
                    .iter()
                    .flat_map(|w| (w.depth.iter().chain(&w.none_down_to)).map(|d| d.value.si())),
            );
        let most = if deep > 0.0 {
            2.0 * deep
        } else {
            f64::INFINITY
        };
        deep = more.filter(|m| *m <= most).fold(deep, f64::max);
    }
    if let Some(s) = drawn.steel {
        high = high.max(s.top());
    }
    let deep = (deep.max(in_them) * 1.12).max(1.0);
    let over = (high - surface + 0.25).max(0.3);

    let with_values = area.width() > 560.0;
    let values = if with_values && ground.is_some() {
        VALUES
    } else {
        0.0
    };
    let inside = Rect::from_min_max(
        pos2(area.left() + SCALE, area.top()),
        pos2(area.right() - values, area.bottom()),
    );
    let sizes = match drawn.steel {
        Some(s) if !s.sizes.is_empty() && inside.width() > MARKS + SIZES + 160.0 => SIZES,
        _ => 0.0,
    };
    let room = vec2(
        (inside.width() - sizes - if ground.is_some() { MARKS } else { 0.0 }).max(80.0),
        inside.height(),
    );
    let scale = (room.x / (right - left) as f32).min(room.y / (deep + over) as f32);
    let zero = pos2(
        inside.right() - sizes - room.x / 2.0 - ((left + right) / 2.0) as f32 * scale,
        inside.top() + over as f32 * scale,
    );
    let fits = Sheet {
        zero: zero - r.rect.min,
        scale,
        level: surface,
    };
    // (Drawn larger with every bit dragged it would run away from the
    // pointer.)
    let sheet = held.unwrap_or(fits);
    let scale = sheet.scale;
    let to = |v: [f64; 2]| sheet.at(r.rect.min, v);
    let down = |depth: f64| to([0.0, surface - depth]).y;
    let bottom = match held {
        Some(_) => inside.bottom(),
        None => down(deep).min(inside.bottom()),
    };

    let place = Place {
        inside,
        bottom,
        to: &to,
        lie,
        plan: &plan,
        foot: middle,
        surface,
        area,
        values: with_values,
    };

    // The layers. (What is written is said to a screen reader too.)
    let mut words = Vec::new();
    if let Some((g, all)) = ground {
        words = ground_drawing::layers(ui, &p, g, all, &place);
    }

    // The foundation.
    let concrete = if dark {
        Color32::from_gray(120)
    } else {
        Color32::from_gray(200)
    };
    let on = if dark { Color32::WHITE } else { Color32::BLACK };
    let q = p.with_clip_rect(Rect::from_min_max(
        inside.left_top(),
        pos2(inside.right(), bottom),
    ));
    let mut order: Vec<&(Of, Flat)> = flat.iter().collect();
    order.sort_by_key(|(of, _)| match of {
        Of::Pile => 0,
        Of::Fill(_) => 1,
        Of::Beam => 2,
        _ => 3,
    });
    for (of, f) in order {
        match *f {
            Flat::Rect { min, max } => {
                let r = Rect::from_two_pos(to(min), to(max));
                match of {
                    Of::Fill(false) => {
                        q.rect_filled(r, 0.0, paper);
                        pattern(&q, &corners(r), 6, faint);
                    }
                    Of::Pole => {
                        q.rect_filled(r, 0.0, paper);
                    }
                    _ => {
                        q.rect_filled(r, 0.0, concrete);
                    }
                }
                q.rect_stroke(r, 0.0, Stroke::new(1.5, on), egui::StrokeKind::Middle);
                let text = format!("{:.2} \u{d7} {:.2} m", max[0] - min[0], max[1] - min[1]);
                let g = q.layout_no_wrap(text, small.clone(), on);
                // (With the steel drawn it would stand in the way.)
                let steel = drawn.steel.is_some_and(|s| !s.sizes.is_empty());
                if !steel && g.size().x + 6.0 < r.width() && g.size().y < r.height() {
                    q.galley(r.center() - g.size() / 2.0, g, on);
                }
            }
            Flat::Pile {
                from,
                to: end,
                diameter,
                off,
            } => {
                let (a, b) = (to(from), to(end));
                let side = (b - a).normalized().rot90() * (diameter as f32 * scale / 2.0).max(1.0);
                let corners = [a + side, b + side, b - side, a - side];
                if off {
                    for k in 0..4 {
                        let ends = [corners[k], corners[(k + 1) % 4]];
                        q.extend(Paint::dashed_line(&ends, Stroke::new(1.2, on), 6.0, 4.0));
                    }
                } else {
                    q.add(Paint::convex_polygon(
                        corners.to_vec(),
                        concrete,
                        Stroke::new(1.2, on),
                    ));
                }
            }
        }
    }

    if let Some(s) = drawn.steel {
        s.draw(&q, &to, on);
        words.extend(s.sizes.iter().map(|z| z.text.clone()));
    }

    // The surface, what the ground's file says of the site, the depths.
    words.extend(ground_drawing::site(ui, [&p, &q], ground, &place, water));
    let gap = step(scale);
    let mut depth = 0.0;
    while down(depth) <= bottom {
        let y = down(depth);
        p.line_segment(
            [pos2(inside.left() - 5.0, y), pos2(inside.left(), y)],
            Stroke::new(1.0, ink),
        );
        let text = if gap < 1.0 {
            format!("{depth:.1} m")
        } else {
            format!("{depth:.0} m")
        };
        p.text(
            pos2(inside.left() - 7.0, y),
            Align2::RIGHT_CENTER,
            text,
            small.clone(),
            ink,
        );
        depth += gap;
    }
    if let Some(s) = drawn.steel.filter(|_| sizes > 0.0) {
        // Beside the concrete, one below the other, each with a line to
        // what it names.
        let texts: Vec<_> = (s.sizes.iter())
            .map(|z| p.layout(z.text.clone(), small.clone(), ink, SIZES - 16.0))
            .collect();
        let wanted: Vec<(f32, f32)> = (s.sizes.iter().zip(&texts))
            .map(|(z, t)| (to(z.at).y - t.size().y / 2.0, t.size().y + 4.0))
            .collect();
        let x = inside.right() - sizes + 12.0;
        let tops = spread(&wanted, inside.top(), inside.bottom());
        for ((z, t), y) in s.sizes.iter().zip(texts).zip(tops) {
            let first = pos2(x - 3.0, y + t.size().y / 2.0);
            q.line_segment([to(z.at), first], Stroke::new(0.8, ink));
            let behind = Rect::from_min_size(pos2(x, y), t.size()).expand2(vec2(3.0, 0.0));
            p.rect_filled(behind, 2.0, paper);
            p.galley(pos2(x, y), t, ink);
        }
    }
    let words = words.join("; ");
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, &words));
    (r, sheet)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_foundation_model::foundation::FoundationType;

    const FEET: [[f64; 3]; 4] = [
        [3.0, 3.0, 0.0],
        [-3.0, 3.0, 0.0],
        [-3.0, -3.0, 0.0],
        [3.0, -3.0, 0.0],
    ];

    fn bodies(file: &str) -> Vec<Body> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../examples/foundations")
            .join(file);
        let f = FoundationType::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        f.bodies(&FEET, None)
    }

    fn rects(all: &[(Of, Flat)], of: Of) -> Vec<([f64; 2], [f64; 2])> {
        let round = |v: [f64; 2]| v.map(|x| (x * 1000.0).round() / 1000.0);
        (all.iter().filter(|(o, _)| *o == of))
            .filter_map(|(_, f)| match f {
                Flat::Rect { min, max } => Some((round(*min), round(*max))),
                Flat::Pile { .. } => None,
            })
            .collect()
    }

    /// By hand from the measures in the file: pads 2.4 m, 2.5 m deep, 0.6 m
    /// high, their tops 0.3 m above the ground.
    #[test]
    fn a_cut_goes_through_two_pads_and_the_beam_between() {
        let all = flat(&bodies("pad-with-tie-beams.ohlfo"), &FEET, Cut::default());
        let mut pads = rects(&all, Of::Pad);
        pads.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
        assert_eq!(
            pads,
            [([-4.2, -2.8], [-1.8, -2.2]), ([1.8, -2.8], [4.2, -2.2])]
        );
        let beams = rects(&all, Of::Beam);
        assert!(!beams.is_empty());
        for (min, max) in beams {
            assert_eq!([min[1], max[1]], [-1.9, -1.1]);
        }
        // The feet behind the cut are not in it.
        assert_eq!(rects(&all, Of::Chimney).len(), 2);
    }

    #[test]
    fn piles_before_and_behind_the_cut_are_marked_so() {
        let all = flat(&bodies("pad-on-micropiles.ohlfo"), &FEET, Cut::default());
        let piles: Vec<bool> = (all.iter())
            .filter_map(|(_, f)| match f {
                Flat::Pile { off, .. } => Some(*off),
                Flat::Rect { .. } => None,
            })
            .collect();
        // Eight under each of two feet; of each two stand in the cut.
        assert_eq!(piles.len(), 16);
        assert_eq!(piles.iter().filter(|off| !**off).count(), 4);
    }
}
