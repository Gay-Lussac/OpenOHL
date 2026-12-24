// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! An entry of the library drawn to scale: a micropile cut across, an anchor
//! bolt from the side with its end. Only what the entry says is drawn; what
//! it does not say is named below.

use eframe::egui;
use egui::{Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, pos2, vec2};
use ohl_core::units::Length;
use ohl_foundation_model::parts::{Entry, List};
use toml::Value;

use crate::picked;

/// How high the drawing is, px.
const HEIGHT: f32 = 190.0;
/// How wide with its words, px.
const WIDTH: f32 = 420.0;

const STEEL: Color32 = Color32::from_rgb(70, 110, 160);
const TUBE: Color32 = Color32::from_rgb(150, 110, 60);

/// The measures of a micropile, m (none: not said).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Pile {
    hole: Option<f64>,
    /// Outer diameter and wall.
    casing: Option<[f64; 2]>,
    /// The bar outside, and its hole.
    bar: Option<f64>,
    bore: Option<f64>,
    /// The bar's width is worked out from its area, a plain bar taken.
    from_area: bool,
}

/// The length at `way` of an entry's values, m, above 0.
fn length(e: &Entry, way: &str) -> Option<f64> {
    let v = picked::at(&e.values, way)?.clone();
    let v = v.try_into::<Length>().ok()?.si();
    (v > 0.0 && v.is_finite()).then_some(v)
}

impl Pile {
    fn of(e: &Entry) -> Self {
        let outside = length(e, "bar_outside").or_else(|| length(e, "bar_diameter"));
        let by_area = || {
            let v = e.values.get("bar_area")?.clone();
            let a = v.try_into::<ohl_core::units::Area>().ok()?.si();
            (a > 0.0).then(|| (4.0 * a / std::f64::consts::PI).sqrt())
        };
        Self {
            hole: length(e, "drill_diameter"),
            casing: length(e, "casing.diameter")
                .zip(length(e, "casing.wall"))
                .map(|(d, t)| [d, t]),
            bar: outside.or_else(by_area),
            bore: length(e, "bar_inside"),
            from_area: outside.is_none(),
        }
    }

    /// The widest of it.
    fn width(&self) -> Option<f64> {
        [self.hole, self.casing.map(|c| c[0]), self.bar]
            .into_iter()
            .flatten()
            .reduce(f64::max)
    }

    /// What is drawn, in words, from outside in, and what is not known.
    fn words(&self) -> Vec<String> {
        let mm = |v: f64| {
            let v = (v * 1e4).round() / 10.0;
            format!("{v} mm")
        };
        let mut out = Vec::new();
        out.push(match self.hole {
            Some(d) => format!("hole {}, filled with grout", mm(d)),
            None => "hole: not given".into(),
        });
        if let Some([d, t]) = self.casing {
            out.push(format!("casing {}, wall {}", mm(d), mm(t)));
        }
        out.push(match (self.bar, self.bore) {
            (None, _) => "bar: not given".into(),
            (Some(d), Some(i)) => format!("hollow bar {}, its hole {}", mm(d), mm(i)),
            (Some(d), None) if self.from_area => {
                format!("bar {}, a plain one of its area", mm(d))
            }
            (Some(d), None) => format!("bar {}", mm(d)),
        });
        out
    }
}

/// The measures of an anchor bolt, m.
#[derive(Debug, Clone, PartialEq)]
struct Bolt {
    diameter: f64,
    end: String,
    /// Its size and thickness.
    size: Option<f64>,
    thick: Option<f64>,
}

impl Bolt {
    fn of(e: &Entry) -> Option<Self> {
        let end = e.values.get("end").and_then(Value::as_str);
        Some(Self {
            diameter: length(e, "diameter")?,
            end: end.unwrap_or_default().to_owned(),
            size: length(e, "end_size"),
            thick: length(e, "end_thickness"),
        })
    }
}

/// Draws `e` where there is something to draw of it.
pub(crate) fn draw(ui: &mut egui::Ui, e: &Entry) {
    match e.list {
        List::Micropile => pile(ui, &Pile::of(e)),
        List::AnchorBolt => {
            if let Some(b) = Bolt::of(e) {
                bolt(ui, &b);
            }
        }
        _ => {}
    }
}

/// The colours of the grout, the concrete and the edges.
fn colours(ui: &egui::Ui) -> [Color32; 2] {
    if ui.visuals().dark_mode {
        [Color32::from_gray(105), Color32::from_gray(220)]
    } else {
        [Color32::from_gray(205), Color32::from_gray(40)]
    }
}

fn paper(ui: &mut egui::Ui, words: &str) -> (Rect, egui::Painter) {
    let (at, r) = ui.allocate_exact_size(vec2(WIDTH, HEIGHT), egui::Sense::hover());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, words));
    let p = ui.painter_at(at);
    p.rect_filled(at, 3.0, ui.visuals().extreme_bg_color);
    (at, p)
}

/// Words beside a drawing, one line each, with a line to what they name.
fn named(ui: &egui::Ui, p: &egui::Painter, at: Rect, words: &[(String, Option<Pos2>)]) {
    let ink = ui.visuals().text_color();
    let font = FontId::proportional(12.0);
    let left = at.left() + HEIGHT + 16.0;
    #[allow(clippy::cast_precision_loss)]
    let first = at.center().y - 10.0 * (words.len() as f32 - 1.0);
    for (k, (text, to)) in words.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let y = first + 20.0 * k as f32;
        p.text(pos2(left, y), Align2::LEFT_CENTER, text, font.clone(), ink);
        if let Some(to) = to {
            let from = pos2(left - 4.0, y);
            p.line_segment([from, *to], Stroke::new(0.7, ink));
            p.circle_filled(*to, 1.8, ink);
        }
    }
}

fn pile(ui: &mut egui::Ui, pile: &Pile) {
    let Some(width) = pile.width() else {
        return;
    };
    let words = pile.words();
    let (at, p) = paper(ui, &words.join("; "));
    let [grout, ink] = colours(ui);
    let middle = pos2(at.left() + HEIGHT / 2.0, at.center().y);
    #[allow(clippy::cast_possible_truncation)]
    let r = |d: f64| (d / width) as f32 * (HEIGHT / 2.0 - 10.0);
    let edge = Stroke::new(1.0, ink);
    if let Some(d) = pile.hole {
        p.circle(middle, r(d), grout, edge);
    }
    if let Some([d, t]) = pile.casing {
        p.circle(middle, r(d), TUBE, edge);
        p.circle(middle, r((d - 2.0 * t).max(0.0)), grout, edge);
    }
    if let Some(d) = pile.bar {
        p.circle(middle, r(d), STEEL, edge);
    }
    if let Some(d) = pile.bore {
        p.circle(middle, r(d), grout, edge);
    }
    // (Each word leads to the upper right of what it names, one more to the
    // right than the other.)
    let to = |d: f64, turn: f32| middle + r(d) * vec2(turn.cos(), -turn.sin());
    let mut ends = vec![pile.hole.map(|d| to(d * 0.97, 0.5))];
    if let Some([d, t]) = pile.casing {
        ends.push(Some(to(d - t, 0.1)));
    }
    ends.push(pile.bar.map(|d| {
        let inner = pile.bore.unwrap_or(0.0);
        to((d + inner) / 2.0, -0.4)
    }));
    let all: Vec<(String, Option<Pos2>)> = words.into_iter().zip(ends).collect();
    named(ui, &p, at, &all);
}

fn bolt(ui: &mut egui::Ui, b: &Bolt) {
    let mm = |v: f64| format!("{} mm", (v * 1e4).round() / 10.0);
    // (Its length is each foundation's: broken off.)
    let mut words = vec![
        format!("bolt {}, its length each foundation's", mm(b.diameter)),
        match (b.end.as_str(), b.size) {
            ("", _) => "end: not given".to_owned(),
            (end, None) => format!("a {end}, its size not given"),
            (end, Some(s)) => match b.thick {
                Some(t) if end != "hook" => format!("a {end} {}, {} thick", mm(s), mm(t)),
                _ => format!("a {end} {}", mm(s)),
            },
        },
    ];
    let (at, p) = paper(ui, &words.join("; "));
    let [concrete, ink] = colours(ui);
    let size = b.size.unwrap_or(2.0 * b.diameter);
    let widest = size.max(b.diameter) * if b.end == "hook" { 1.6 } else { 1.0 };
    let field = Rect::from_min_size(at.min, vec2(HEIGHT, HEIGHT));
    let top = field.top() + 45.0;
    p.rect_filled(
        Rect::from_min_max(pos2(field.left() + 6.0, top), field.max - vec2(6.0, 6.0)),
        0.0,
        concrete,
    );
    let scale = (f64::from(HEIGHT) * 0.75 / widest).min(f64::from(HEIGHT) * 0.17 / b.diameter);
    #[allow(clippy::cast_possible_truncation)]
    let px = |v: f64| (v * scale) as f32;
    let middle = field.center().x;
    let half = px(b.diameter) / 2.0;
    let low = field.bottom() - 26.0;
    let edge = Stroke::new(1.0, ink);
    let shank = Rect::from_min_max(
        pos2(middle - half, field.top() + 8.0),
        pos2(middle + half, low),
    );
    match b.end.as_str() {
        "hook" => {
            let to = middle + px(size).min(field.right() - 12.0 - middle);
            p.line(
                vec![pos2(middle, low - half), pos2(to, low - half)],
                Stroke::new(2.0 * half, STEEL),
            );
            p.rect_filled(shank, 0.0, STEEL);
        }
        end => {
            p.rect(shank, 0.0, STEEL, edge, egui::StrokeKind::Middle);
            if !end.is_empty() {
                let thick = b.thick.map_or(6.0, |t| px(t).max(4.0));
                let plate =
                    Rect::from_center_size(pos2(middle, low - thick / 2.0), vec2(px(size), thick));
                p.rect(plate, 0.0, STEEL, edge, egui::StrokeKind::Middle);
            }
        }
    }
    // Its thread, above the concrete.
    let mut y = shank.top() + 3.0;
    while y < top {
        let line = [pos2(middle - half, y + 1.5), pos2(middle + half, y - 1.5)];
        p.add(Shape::line_segment(line, Stroke::new(0.8, ink)));
        y += 4.0;
    }
    let ends = [
        Some(pos2(middle + half * 0.5, top + 25.0)),
        (!b.end.is_empty()).then(|| pos2(middle + half + 4.0, low - 3.0)),
    ];
    let all: Vec<(String, Option<Pos2>)> = words.drain(..).zip(ends).collect();
    named(ui, &p, at, &all);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_entry_says_is_what_is_drawn() {
        let e = |list, t: &str| Entry::of(list, &toml::from_str(t).unwrap());
        let of = |t: &str| Pile::of(&e(List::Micropile, t));
        let p = of(
            "drill_diameter = \"150 mm\"\nbar_area = \"1300 mm²\"\nbar_outside = \"52 mm\"\n\
             bar_inside = \"26 mm\"\n",
        );
        assert_eq!(
            p.words(),
            [
                "hole 150 mm, filled with grout",
                "hollow bar 52 mm, its hole 26 mm"
            ]
        );
        assert_eq!(p.width(), Some(0.15));
        let p = of("bar_area = \"314.159 mm²\"\n");
        assert_eq!(
            p.words(),
            ["hole: not given", "bar 20 mm, a plain one of its area"]
        );
        let p = of(
            "drill_diameter = \"180 mm\"\nbar_diameter = \"40 mm\"\ncasing = { diameter = \
             \"140 mm\", wall = \"8 mm\" }\n",
        );
        assert_eq!(p.words()[1..], ["casing 140 mm, wall 8 mm", "bar 40 mm"]);
        assert_eq!(of("").width(), None);
        assert!(Bolt::of(&e(List::AnchorBolt, "end = \"nut\"")).is_none());
    }
}
