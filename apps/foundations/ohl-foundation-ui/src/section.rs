// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A cut through the foundation with the layers of the ground and the water:
//! from the measures in the two files alone, nothing calculated. The layers
//! are told apart by a pattern and a number, never by colour alone.

use eframe::egui;
use egui::{Align2, Color32, FontId, Rect, Shape as Paint, Stroke, pos2, vec2};
use ohl_foundation_model::bodies::{Body, Part as Of, Shape};
use ohl_foundation_model::ground::GroundProfile;
use ohl_ui::tool_window;

use crate::forms::{self, Field, GROUND, Part, TO_CONFIRM, origin_words, to_confirm};
use crate::panel::{FoundationPanel, Host};
use crate::picked::{Picked, bare};

/// Its section of the user guide.
pub const SECTION_GUIDE: (&str, &str) = ("user-guide/structure-foundation", "the-section");

const INTRO: &str = "A cut through the foundation, drawn to scale from the two files.";
const MORE: &str = "The number and the pattern tell the layers apart; a pattern says nothing of \
     the kind of ground. Concrete is grey with its width and height written in it; what stands \
     before or behind the cut, as raked piles do, is drawn with a broken line. The ground is \
     drawn level even where it slopes. Values to be confirmed at the site say so. Nothing here is \
     calculated.";

/// Room for the depths, for what is written in the ground, and for the layers'
/// values, px.
const SCALE: f32 = 44.0;
const MARKS: f32 = 170.0;
const VALUES: f32 = 250.0;

/// The cut shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Cut {
    /// Along the line (else across it).
    along: bool,
    /// The foot it goes through.
    foot: usize,
    /// All feet in the cut, not that one only.
    all: bool,
}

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

/// Puts texts of these heights, wanted at `at`, one below the other without
/// touching, between `top` and `bottom`: their tops.
fn spread(at: &[(f32, f32)], top: f32, bottom: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(at.len());
    let mut free = top;
    for (want, height) in at {
        let y = want.max(free);
        out.push(y);
        free = y + height;
    }
    let mut end = bottom;
    for (y, (_, height)) in out.iter_mut().zip(at).rev() {
        *y = y.min(end - height);
        end = *y;
    }
    out
}

/// A step of the depths' scale for so many px to a metre.
fn step(scale: f32) -> f64 {
    let steps = [0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0];
    #[allow(clippy::cast_possible_truncation)]
    (steps.into_iter().find(|s| *s as f32 * scale >= 28.0)).unwrap_or(100.0)
}

/// The pattern of layer `k` over `r`.
fn pattern(p: &egui::Painter, r: Rect, k: usize, ink: Color32) {
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    // (From the seventh layer on the same ones, closer.)
    let gap = if (k / 6).is_multiple_of(2) { 12.0 } else { 7.0 };
    let line = Stroke::new(1.0, ink);
    let (w, h) = (r.width(), r.height());
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = |length: f32| (length / gap) as usize + 2;
    #[allow(clippy::cast_precision_loss)]
    let at = |k: usize| k as f32 * gap;
    match k % 6 {
        // Dots.
        0 => {
            for j in 0..count(h) {
                let shift = if j % 2 == 0 { 0.0 } else { gap / 2.0 };
                for i in 0..count(w) {
                    let c = r.left_top() + vec2(at(i) + shift, at(j) + gap / 3.0);
                    p.circle_filled(c, 1.2, ink);
                }
            }
        }
        // Lines up to the right, and down.
        1 | 3 => {
            for i in 0..count(w + h) {
                let (x, down) = (r.left() + at(i), k % 6 == 3);
                let (a, b) = if down {
                    (pos2(x - h, r.top()), pos2(x, r.bottom()))
                } else {
                    (pos2(x - h, r.bottom()), pos2(x, r.top()))
                };
                p.line_segment([a, b], line);
            }
        }
        // Lying dashes, standing ones.
        2 | 5 => {
            for j in 0..count(h) {
                let shift = if j % 2 == 0 { 0.0 } else { gap };
                for i in 0..count(w) / 2 + 1 {
                    let c = r.left_top() + vec2(at(2 * i) + shift, at(j) + gap / 2.0);
                    let d = if k % 6 == 2 {
                        vec2(gap * 0.8, 0.0)
                    } else {
                        vec2(0.0, gap * 0.8)
                    };
                    p.line_segment([c, c + d], line);
                }
            }
        }
        // Crosses.
        _ => {
            for j in 0..count(h) {
                let shift = if j % 2 == 0 { 0.0 } else { gap };
                for i in 0..count(w) / 2 + 1 {
                    let c = r.left_top() + vec2(at(2 * i) + shift, at(j) + gap / 2.0);
                    let (x, y) = (vec2(3.0, 0.0), vec2(0.0, 3.0));
                    p.line_segment([c - x, c + x], line);
                    p.line_segment([c - y, c + y], line);
                }
            }
        }
    }
}

/// A value in words with its origin; whether it has still to be confirmed.
fn said(name: &str, v: &toml::Value, kind: forms::Kind, all: &str) -> Option<(String, bool)> {
    let own = v.as_table().and_then(|t| t.get("origin")?.as_str());
    let origin = own.unwrap_or(all);
    let value = forms::shown(kind, bare(v)?);
    let confirm = to_confirm(origin);
    let more = if confirm {
        format!(", {TO_CONFIRM}")
    } else {
        String::new()
    };
    Some((
        format!("{name} {value} ({}{more})", origin_words(origin)),
        confirm,
    ))
}

/// The keys of a layer with an origin.
fn layer_fields() -> impl Iterator<Item = &'static Field> {
    (GROUND.iter())
        .find_map(|p| match p {
            Part::Rows(r) => Some(r.parts),
            _ => None,
        })
        .into_iter()
        .flatten()
        .filter_map(|p| match p {
            Part::One(f) if f.given => Some(f),
            _ => None,
        })
}

/// A line across the drawing at a depth, with what it says.
struct Mark {
    depth: f64,
    text: String,
    colour: Color32,
    /// The water's surface.
    water: bool,
    confirm: bool,
}

/// What stands in the ground's file of the whole site, as lines.
fn marks(g: &GroundProfile, values: &toml::Table, water: Color32, ink: Color32) -> Vec<Mark> {
    let all = values.get("origin").and_then(toml::Value::as_str);
    let all = all.unwrap_or_default();
    let mut out = Vec::new();
    let mut add = |depth: Option<f64>, name: &str, v: Option<&toml::Value>, colour, water| {
        let quantity = forms::length();
        if let (Some(depth), Some((text, confirm))) =
            (depth, v.and_then(|v| said(name, v, quantity, all)))
        {
            out.push(Mark {
                depth,
                text,
                colour,
                water,
                confirm,
            });
        }
    };
    let of = |t: &str, k: &str| values.get(t).and_then(|w| w.get(k));
    add(
        g.not_counted_to.as_ref().map(|d| d.value.si()),
        "not counted down to",
        values.get("not_counted_to"),
        ink,
        false,
    );
    add(
        g.dug_away_to.as_ref().map(|d| d.value.si()),
        "may be dug away to",
        values.get("dug_away_to"),
        ink,
        false,
    );
    if let Some(w) = &g.water {
        add(
            w.depth.as_ref().map(|d| d.value.si()),
            "water at",
            of("water", "depth"),
            water,
            true,
        );
        add(
            w.none_down_to.as_ref().map(|d| d.value.si()),
            "no water found down to",
            of("water", "none_down_to"),
            water,
            false,
        );
    }
    let surface = match &g.water {
        None => Some("groundwater not given: taken at the surface"),
        Some(w) if w.floods => Some("flooded frequently: water taken at the surface"),
        Some(_) => None,
    };
    if let Some(text) = surface {
        out.push(Mark {
            depth: 0.0,
            text: text.to_owned(),
            colour: water,
            water: true,
            confirm: g.water.is_none(),
        });
    }
    out.sort_by(|a, b| a.depth.total_cmp(&b.depth));
    out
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
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(&mut cut.along, false, "Across the line");
            ui.radio_value(&mut cut.along, true, "Along the line");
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
        });
        self.cut = cut;
        let foundation = self.foundation.as_ref().and_then(Picked::shown);
        let ground = (self.ground.as_ref()).and_then(|p| p.shown().zip(p.shown_values()));
        if foundation.is_none() && ground.is_none() {
            ui.weak("Nothing to draw: pick a foundation and a ground in the Foundation panel.");
            return;
        }
        let mut notes = Vec::new();
        for (what, there, old) in [
            (
                "foundation",
                foundation.is_some(),
                self.foundation.as_ref().is_some_and(|p| p.read.is_err()),
            ),
            (
                "ground",
                ground.is_some(),
                self.ground.as_ref().is_some_and(|p| p.read.is_err()),
            ),
        ] {
            if !there {
                notes.push(format!("No {what} that reads is picked."));
            } else if old {
                notes.push(format!("The {what} is drawn as it was when it last read."));
            }
        }
        if let Some(a) = ground.and_then(|(g, _)| g.slope.as_ref())
            && a.value.si() > 0.0
        {
            let deg = a.value.si().to_degrees();
            notes.push(format!("The ground falls by {deg:.0} deg: drawn level."));
        }
        for n in &notes {
            ui.colored_label(ui.visuals().warn_fg_color, n);
        }
        let bodies = foundation.map_or(Vec::new(), |f| f.bodies(feet, host.pole));
        let foot = feet.get(cut.foot).copied().unwrap_or_default();
        let surface = foot[2] - foundation.map_or(0.0, |f| f.above_ground());
        draw(ui, &flat(&bodies, feet, cut), ground, cut, foot, surface);
    }
}

/// Draws `flat` in the ground, the surface at the height `surface`.
#[allow(clippy::cast_possible_truncation)]
fn draw(
    ui: &mut egui::Ui,
    flat: &[(Of, Flat)],
    ground: Option<(&GroundProfile, &toml::Table)>,
    cut: Cut,
    foot: [f64; 3],
    surface: f64,
) {
    let size = ui.available_size().max(vec2(420.0, 240.0));
    let (r, p) = ui.allocate_painter(size, egui::Sense::hover());
    let area = r.rect.shrink(4.0);
    let dark = ui.visuals().dark_mode;
    let ink = ui.visuals().text_color();
    let faint = ink.gamma_multiply(0.45);
    let paper = ui.visuals().panel_fill;
    let warn = ui.visuals().warn_fg_color;
    let water = if dark {
        Color32::from_rgb(90, 170, 255)
    } else {
        Color32::from_rgb(0, 90, 190)
    };
    let small = FontId::proportional(12.0);

    // What has to be seen: the foot's own bodies, or all in the cut.
    let middle = foot[usize::from(cut.along)];
    let near: Vec<[[f64; 2]; 2]> = (flat.iter().map(|(_, f)| f.hull()))
        .filter(|h| {
            cut.all || (h[0][0] <= middle && middle <= h[1][0]) || (h[1][0] - h[0][0]) < 1.5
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
    let margin = ((right - left) * 0.12).max(0.4);
    (left, right) = (left - margin, right + margin);
    let mut deep = if low.is_finite() { surface - low } else { 0.0 };
    if let Some((g, _)) = ground {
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
    let deep = (deep * 1.12).max(1.0);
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
    let room = vec2(
        (inside.width() - if ground.is_some() { MARKS } else { 0.0 }).max(80.0),
        inside.height(),
    );
    let scale = (room.x / (right - left) as f32).min(room.y / (deep + over) as f32);
    let zero = pos2(
        inside.right() - room.x / 2.0 - ((left + right) / 2.0) as f32 * scale,
        inside.top() + over as f32 * scale,
    );
    let down = |depth: f64| zero.y + depth as f32 * scale;
    let to = |v: [f64; 2]| pos2(zero.x + v[0] as f32 * scale, down(surface - v[1]));
    let bottom = down(deep).min(inside.bottom());

    // The layers. (What is written is said to a screen reader too.)
    let mut words = Vec::new();
    if let Some((g, all)) = ground {
        words = layers(
            ui,
            &p,
            g,
            all,
            &Place {
                inside,
                bottom,
                down: &down,
                area,
                values: with_values,
            },
        );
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
                        pattern(&q, r, 6, faint);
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
                if g.size().x + 6.0 < r.width() && g.size().y < r.height() {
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

    // The surface, the depths, what the ground's file says of the site.
    p.line_segment(
        [pos2(inside.left(), zero.y), pos2(inside.right(), zero.y)],
        Stroke::new(2.0, ink),
    );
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
    if let Some((g, all)) = ground {
        let lines = marks(g, all, water, ink);
        let texts: Vec<_> = (lines.iter())
            .map(|m| {
                let colour = if m.confirm { warn } else { m.colour };
                p.layout(m.text.clone(), small.clone(), colour, MARKS - 40.0)
            })
            .collect();
        words.extend(lines.iter().map(|m| m.text.clone()));
        // (A line below the last depth drawn is said at the bottom.)
        let wanted: Vec<(f32, f32)> = (lines.iter().zip(&texts))
            .map(|(m, t)| (down(m.depth).min(bottom) + 2.0, t.size().y + 3.0))
            .collect();
        let tops = spread(&wanted, inside.top(), inside.bottom());
        for ((m, t), y) in lines.iter().zip(texts).zip(tops) {
            let at = down(m.depth);
            let line = Stroke::new(1.5, m.colour);
            if at <= bottom {
                let ends = [pos2(inside.left(), at), pos2(inside.right(), at)];
                if m.water {
                    q.line_segment(ends, line);
                    let tip = pos2(inside.left() + MARKS, at);
                    q.add(Paint::convex_polygon(
                        vec![tip, tip + vec2(-6.0, -10.0), tip + vec2(6.0, -10.0)],
                        paper,
                        line,
                    ));
                } else {
                    q.extend(Paint::dashed_line(&ends, line, 8.0, 5.0));
                }
            }
            let corner = pos2(inside.left() + 26.0, y);
            let behind = Rect::from_min_size(corner, t.size()).expand2(vec2(3.0, 0.0));
            p.rect_filled(behind, 2.0, paper);
            let colour = if m.confirm { warn } else { m.colour };
            p.galley(corner, t, colour);
        }
    }
    let words = words.join("; ");
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, &words));
}

/// Where the layers are drawn.
struct Place<'a> {
    inside: Rect,
    bottom: f32,
    down: &'a dyn Fn(f64) -> f32,
    area: Rect,
    /// Whether there is room for their values beside.
    values: bool,
}

/// The layers with their patterns and numbers, and their values beside them:
/// what they say.
fn layers(
    ui: &egui::Ui,
    p: &egui::Painter,
    g: &GroundProfile,
    all: &toml::Table,
    at: &Place,
) -> Vec<String> {
    let ink = ui.visuals().text_color();
    let faint = ink.gamma_multiply(0.35);
    let paper = ui.visuals().panel_fill;
    let warn = ui.visuals().warn_fg_color;
    let small = FontId::proportional(12.0);
    let bold = FontId::proportional(13.0);
    let of_file = all.get("origin").and_then(toml::Value::as_str);
    let rows = all.get("layer").and_then(toml::Value::as_array);
    let mut top = 0.0;
    let mut texts = Vec::new();
    for (k, l) in g.layers.iter().enumerate() {
        let from = (at.down)(top);
        let to = l.to.map_or(at.bottom, |t| (at.down)(t.si())).min(at.bottom);
        if to > from {
            let band =
                Rect::from_min_max(pos2(at.inside.left(), from), pos2(at.inside.right(), to));
            let shade = if k % 2 == 0 { 0.05 } else { 0.12 };
            p.rect_filled(band, 0.0, ink.gamma_multiply(shade));
            pattern(p, band, k, faint);
            p.line_segment(
                [band.left_bottom(), band.right_bottom()],
                Stroke::new(1.0, ink),
            );
        }
        let range = match l.to {
            Some(t) => format!("{top:.1} \u{2013} {:.1} m", t.si()),
            None => format!("from {top:.1} m down"),
        };
        let mut lines = vec![(format!("{} {}", k + 1, l.name), false), (range, false)];
        let row = rows.and_then(|r| r.get(k)?.as_table());
        for f in layer_fields() {
            if let Some(v) = row.and_then(|r| r.get(f.key))
                && let Some(s) = said(f.label, v, f.kind, of_file.unwrap_or_default())
            {
                lines.push(s);
            }
        }
        let mid = (from.min(at.bottom) + to.max(from).min(at.bottom)) / 2.0;
        texts.push((mid, lines));
        if let Some(t) = l.to {
            top = t.si();
        }
    }
    let width = if at.values { VALUES - 34.0 } else { 0.0 };
    let laid = |lines: &[(String, bool)]| {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = width;
        for (n, (text, confirm)) in lines.iter().enumerate() {
            let font = if n == 0 { bold.clone() } else { small.clone() };
            let colour = if *confirm { warn } else { ink };
            let end = if n + 1 < lines.len() { "\n" } else { "" };
            job.append(
                &format!("{text}{end}"),
                0.0,
                egui::TextFormat::simple(font, colour),
            );
        }
        p.layout_job(job)
    };
    let mut galleys: Vec<_> = texts.iter().map(|(_, l)| laid(l)).collect();
    let high: f32 = galleys.iter().map(|g| g.size().y + 8.0).sum();
    if high > at.area.height() {
        // No room for every value: how many there are, and of them those to be
        // confirmed.
        for (g, (_, l)) in galleys.iter_mut().zip(&texts) {
            let confirm = l.iter().filter(|x| x.1).count();
            let mut short = l[..2].to_vec();
            short.push((format!("{} values, on Ground layers", l.len() - 2), false));
            if confirm > 0 {
                short.push((format!("{confirm} of them {TO_CONFIRM}"), true));
            }
            *g = laid(&short);
        }
    }
    let wanted: Vec<(f32, f32)> = (texts.iter().zip(&galleys))
        .map(|((mid, _), g)| (mid - g.size().y / 2.0, g.size().y + 8.0))
        .collect();
    let tops = spread(&wanted, at.area.top(), at.area.bottom());
    for (k, (((mid, _), g), y)) in texts.iter().zip(galleys).zip(tops).enumerate() {
        let number = pos2(at.inside.left() + 12.0, *mid);
        p.circle(number, 9.0, paper, Stroke::new(1.0, ink));
        p.text(
            number,
            Align2::CENTER_CENTER,
            (k + 1).to_string(),
            small.clone(),
            ink,
        );
        if at.values {
            let left = at.area.right() - width;
            let first = pos2(left - 6.0, y + 8.0);
            p.line_segment(
                [pos2(at.inside.right(), *mid), first],
                Stroke::new(1.0, ink),
            );
            p.galley(pos2(left, y), g, ink);
        }
    }
    (texts.into_iter())
        .flat_map(|(_, l)| l.into_iter().map(|(t, _)| t))
        .collect()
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

    #[test]
    fn texts_do_not_lie_on_each_other() {
        let y = spread(&[(10.0, 20.0), (15.0, 20.0), (95.0, 20.0)], 0.0, 100.0);
        assert_eq!(y, [10.0, 30.0, 80.0]);
        let y = spread(&[(90.0, 20.0), (95.0, 20.0)], 0.0, 100.0);
        assert_eq!(y, [60.0, 80.0]);
        assert!((step(100.0) - 0.5).abs() < 1e-12 && (step(10.0) - 5.0).abs() < 1e-12);
    }
}
