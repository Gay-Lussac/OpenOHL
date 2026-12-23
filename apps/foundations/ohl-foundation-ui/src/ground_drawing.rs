// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The ground of the Section: its layers with their patterns, numbers and
//! values, the surface, the water and the depths of the file, each as its
//! plane lies in the cut. Nothing calculated.

use std::borrow::Cow;

use eframe::egui;
use egui::{Align2, Color32, FontId, Pos2, Rect, Shape as Paint, Stroke, pos2, vec2};
use ohl_foundation_model::ground::{GroundProfile, Plane};

use crate::forms::{self, Field, GROUND, Part, TO_CONFIRM, origin_words, to_confirm};
use crate::lie::Lie;
use crate::picked::bare;

/// Room for what is written in the ground, and for the layers' values, px.
pub(crate) const MARKS: f32 = 170.0;
pub(crate) const VALUES: f32 = 250.0;

/// Puts texts of these heights, wanted at `at`, one below the other without
/// touching, between `top` and `bottom`: their tops.
pub(crate) fn spread(at: &[(f32, f32)], top: f32, bottom: f32) -> Vec<f32> {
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
pub(crate) fn step(scale: f32) -> f64 {
    let steps = [0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0];
    #[allow(clippy::cast_possible_truncation)]
    (steps.into_iter().find(|s| *s as f32 * scale >= 28.0)).unwrap_or(100.0)
}

/// A straight line across the drawing: its height at x = 0 and how far it
/// goes down to the right, px.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Line {
    start: f32,
    falls: f32,
}

impl Line {
    fn level(y: f32) -> Self {
        Self {
            start: y,
            falls: 0.0,
        }
    }

    fn at(self, x: f32) -> f32 {
        self.start + self.falls * x
    }
}

/// The part of the convex `area` below `line`, or above it.
fn cut_off(area: &[Pos2], line: Line, below: bool) -> Vec<Pos2> {
    let sign = if below { 1.0 } else { -1.0 };
    let inside = |p: Pos2| sign * (p.y - line.at(p.x));
    let mut out = Vec::with_capacity(area.len() + 1);
    for (k, a) in area.iter().enumerate() {
        let b = area[(k + 1) % area.len()];
        let (da, db) = (inside(*a), inside(b));
        if da >= 0.0 {
            out.push(*a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            out.push(*a + (b - *a) * (da / (da - db)));
        }
    }
    out
}

/// The part of the segment `a` to `b` in the convex `area`.
fn within(area: &[Pos2], a: Pos2, b: Pos2) -> Option<[Pos2; 2]> {
    let middle = area.iter().fold(vec2(0.0, 0.0), |s, p| s + p.to_vec2());
    #[allow(clippy::cast_precision_loss)]
    let middle = middle / area.len().max(1) as f32;
    let (mut from, mut to) = (0.0_f32, 1.0_f32);
    for (k, p) in area.iter().enumerate() {
        let side = area[(k + 1) % area.len()] - *p;
        let mut normal = vec2(-side.y, side.x);
        if normal.dot(middle - p.to_vec2()) < 0.0 {
            normal = -normal;
        }
        let (da, db) = (normal.dot(a - *p), normal.dot(b - *p));
        if da < 0.0 && db < 0.0 {
            return None;
        }
        if da < 0.0 {
            from = from.max(da / (da - db));
        } else if db < 0.0 {
            to = to.min(da / (da - db));
        }
    }
    (area.len() > 2 && from < to).then(|| [a + (b - a) * from, a + (b - a) * to])
}

/// The corners of a rectangle.
pub(crate) fn corners(r: Rect) -> [Pos2; 4] {
    [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ]
}

/// The pattern of layer `k` over the convex `area`.
pub(crate) fn pattern(p: &egui::Painter, area: &[Pos2], k: usize, ink: Color32) {
    if area.len() < 3 {
        return;
    }
    let r = Rect::from_points(area);
    // (From the seventh layer on the same ones, closer.)
    let gap = if (k / 6).is_multiple_of(2) { 12.0 } else { 7.0 };
    let stroke = Stroke::new(1.0, ink);
    let (w, h) = (r.width(), r.height());
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = |length: f32| (length / gap) as usize + 2;
    #[allow(clippy::cast_precision_loss)]
    let at = |k: usize| k as f32 * gap;
    let line = |a: Pos2, b: Pos2| {
        if let Some(ends) = within(area, a, b) {
            p.line_segment(ends, stroke);
        }
    };
    let dot = |c: Pos2| {
        // (Whether a point lies in it: a short line through it does.)
        if within(area, c - vec2(0.1, 0.0), c + vec2(0.1, 0.0)).is_some() {
            p.circle_filled(c, 1.2, ink);
        }
    };
    match k % 6 {
        // Dots.
        0 => {
            for j in 0..count(h) {
                let shift = if j % 2 == 0 { 0.0 } else { gap / 2.0 };
                for i in 0..count(w) {
                    dot(r.left_top() + vec2(at(i) + shift, at(j) + gap / 3.0));
                }
            }
        }
        // Lines up to the right, and down.
        1 | 3 => {
            for i in 0..count(w + h) {
                let (x, down) = (r.left() + at(i), k % 6 == 3);
                if down {
                    line(pos2(x - h, r.top()), pos2(x, r.bottom()));
                } else {
                    line(pos2(x - h, r.bottom()), pos2(x, r.top()));
                }
            }
        }
        // Lying dashes, standing ones; crosses.
        _ => {
            for j in 0..count(h) {
                let shift = if j % 2 == 0 { 0.0 } else { gap };
                for i in 0..count(w) / 2 + 1 {
                    let c = r.left_top() + vec2(at(2 * i) + shift, at(j) + gap / 2.0);
                    match k % 6 {
                        2 => line(c, c + vec2(gap * 0.8, 0.0)),
                        5 => line(c, c + vec2(0.0, gap * 0.8)),
                        _ => {
                            let (x, y) = (vec2(3.0, 0.0), vec2(0.0, 3.0));
                            line(c - x, c + x);
                            line(c - y, c + y);
                        }
                    }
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
    /// Below the surface at the foot, m.
    depth: f64,
    text: String,
    colour: Color32,
    /// The water's surface.
    water: bool,
    confirm: bool,
}

/// What stands in the ground's file of the whole site, as lines; `water_at`:
/// how deep the water stands at the foot, m.
fn marks(
    g: &GroundProfile,
    water_at: Option<f64>,
    values: &toml::Table,
    water: Color32,
    ink: Color32,
) -> Vec<Mark> {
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
        add(water_at, "water at", of("water", "depth"), water, true);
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

/// Where the ground is drawn.
pub(crate) struct Place<'a> {
    pub inside: Rect,
    /// The lowest drawn, px.
    pub bottom: f32,
    /// A point right in the drawing and up, m, on it.
    pub to: &'a dyn Fn([f64; 2]) -> Pos2,
    pub lie: &'a Lie<'a>,
    /// Where the cut goes: `right` m in the drawing, in plan.
    pub plan: &'a dyn Fn(f64) -> [f64; 2],
    /// The foot, right in the drawing, m, and the surface there, m.
    pub foot: f64,
    pub surface: f64,
    pub area: Rect,
    /// Whether there is room for the layers' values beside.
    pub values: bool,
}

impl Place<'_> {
    /// How a plane lies in the cut; none: there is none.
    fn line(&self, plane: Plane) -> Option<Line> {
        // (Two points of it say it all: it is straight.)
        let [a, b] = [self.foot, self.foot + 1.0].map(|h| {
            let z = self.lie.height_of(plane, (self.plan)(h))?;
            Some((self.to)([h, z]))
        });
        let (a, b) = (a?, b?);
        let falls = (b.y - a.y) / (b.x - a.x);
        Some(Line {
            start: a.y - falls * a.x,
            falls,
        })
    }

    /// The layers' areas from the surface down, each cut off by those above.
    fn areas(&self, g: &GroundProfile) -> Vec<Vec<Pos2>> {
        let all = corners(Rect::from_min_max(
            self.inside.left_top(),
            pos2(self.inside.right(), self.bottom.max(self.inside.top())),
        ));
        let mut left = all.to_vec();
        if let Some(l) = self.line(Plane::Surface) {
            left = cut_off(&left, l, true);
        }
        (0..g.layers.len())
            .map(|k| match self.line(Plane::Underside(k)) {
                Some(l) => {
                    let own = cut_off(&left, l, false);
                    left = cut_off(&left, l, true);
                    own
                }
                None => std::mem::take(&mut left),
            })
            .collect()
    }
}

/// How far an area goes from top to bottom at `x`.
fn upright(area: &[Pos2], x: f32) -> Option<[f32; 2]> {
    let y = Rect::from_points(area).y_range().expand(1.0);
    within(area, pos2(x, y.min), pos2(x, y.max)).map(|[a, b]| [a.y, b.y])
}

/// The layers with their patterns and numbers, and their values beside them:
/// what they say.
pub(crate) fn layers(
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
    // The depths written are those at the foot.
    let here = (at.lie.under((at.plan)(at.foot))).unwrap_or(Cow::Borrowed(g));
    let mut top = 0.0;
    let mut texts = Vec::new();
    for ((k, l), area) in here.layers.iter().enumerate().zip(at.areas(g)) {
        let shade = if k % 2 == 0 { 0.05 } else { 0.12 };
        if area.len() > 2 {
            let fill = ink.gamma_multiply(shade);
            p.add(Paint::convex_polygon(area.clone(), fill, Stroke::NONE));
            pattern(p, &area, k, faint);
            if let Some(under) = at.line(Plane::Underside(k)) {
                let [a, b] = [at.inside.left(), at.inside.right()].map(|x| pos2(x, under.at(x)));
                // (Only where the layer is.)
                let low = cut_off(
                    &area,
                    Line {
                        start: under.start - 0.5,
                        ..under
                    },
                    true,
                );
                let ends = Rect::from_points(&low);
                if low.len() > 1 && ends.width() > 0.0 {
                    let on = |x: f32| pos2(x, under.at(x));
                    let ends = [on(ends.left().max(a.x)), on(ends.right().min(b.x))];
                    p.line_segment(ends, Stroke::new(1.0, ink));
                }
            }
        }
        let range = match l.to {
            Some(t) if t.si() - top < 1e-9 => "not under this foot".to_owned(),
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
        // Its number, and where its values are led to: at the two edges, or
        // where it is.
        let hull = Rect::from_points(&area);
        let beside = |x: f32| {
            let x = if area.len() > 2 {
                x.clamp(
                    hull.left() + 1.0,
                    (hull.right() - 1.0).max(hull.left() + 1.0),
                )
            } else {
                x
            };
            let y = upright(&area, x).map_or(at.bottom, |[a, b]| (a + b) / 2.0);
            pos2(x, y)
        };
        let ends = [
            beside(at.inside.left() + 12.0),
            beside(at.inside.right() - 1.0),
        ];
        texts.push((ends, lines, area.len() > 2));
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
    let mut galleys: Vec<_> = texts.iter().map(|(_, l, _)| laid(l)).collect();
    let high: f32 = galleys.iter().map(|g| g.size().y + 8.0).sum();
    if high > at.area.height() {
        // No room for every value: how many there are, and of them those to be
        // confirmed.
        for (g, (_, l, _)) in galleys.iter_mut().zip(&texts) {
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
        .map(|((ends, ..), g)| (ends[1].y - g.size().y / 2.0, g.size().y + 8.0))
        .collect();
    let tops = spread(&wanted, at.area.top(), at.area.bottom());
    for (k, (((ends, _, there), g), y)) in texts.iter().zip(galleys).zip(tops).enumerate() {
        if *there {
            p.circle(ends[0], 9.0, paper, Stroke::new(1.0, ink));
            p.text(
                ends[0],
                Align2::CENTER_CENTER,
                (k + 1).to_string(),
                small.clone(),
                ink,
            );
        }
        if at.values {
            let left = at.area.right() - width;
            let first = pos2(left - 6.0, y + 8.0);
            if *there {
                p.line_segment([ends[1], first], Stroke::new(1.0, ink));
            }
            p.galley(pos2(left, y), g, ink);
        }
    }
    (texts.into_iter())
        .flat_map(|(_, l, _)| l.into_iter().map(|(t, _)| t))
        .collect()
}

/// The surface, and what the ground's file says of the site, on it and in
/// the painter `q` of the ground alone: what they say.
pub(crate) fn site(
    ui: &egui::Ui,
    [p, q]: [&egui::Painter; 2],
    ground: Option<(&GroundProfile, &toml::Table)>,
    at: &Place,
    water: Color32,
) -> Vec<String> {
    let ink = ui.visuals().text_color();
    let paper = ui.visuals().panel_fill;
    let warn = ui.visuals().warn_fg_color;
    let small = FontId::proportional(12.0);
    let (left, right) = (at.inside.left(), at.inside.right());
    let level = Line::level((at.to)([at.foot, at.surface]).y);
    let surface = at.line(Plane::Surface).unwrap_or(level);
    let across = |l: Line| [pos2(left, l.at(left)), pos2(right, l.at(right))];
    p.with_clip_rect(at.inside.intersect(p.clip_rect()))
        .line_segment(across(surface), Stroke::new(2.0, ink));
    let Some((g, all)) = ground else {
        return Vec::new();
    };
    let here = (at.lie.under((at.plan)(at.foot))).unwrap_or(Cow::Borrowed(g));
    let stands = (here.water.as_ref()).and_then(|w| Some(w.depth.as_ref()?.value.si()));
    let lines = marks(g, stands, all, water, ink);
    // (What is no plane of its own goes along with the surface.)
    let of = |m: &Mark| {
        let own = at
            .line(Plane::Water)
            .filter(|_| m.water && stands.is_some());
        own.unwrap_or_else(|| {
            let down = (at.to)([at.foot, at.surface - m.depth]).y - level.start;
            Line {
                start: surface.start + down,
                ..surface
            }
        })
    };
    let texts: Vec<_> = (lines.iter())
        .map(|m| {
            let colour = if m.confirm { warn } else { m.colour };
            p.layout(m.text.clone(), small.clone(), colour, MARKS - 40.0)
        })
        .collect();
    // (A line below the last depth drawn is said at the bottom.)
    let wanted: Vec<(f32, f32)> = (lines.iter().zip(&texts))
        .map(|(m, t)| (of(m).at(left).min(at.bottom) + 2.0, t.size().y + 3.0))
        .collect();
    let tops = spread(&wanted, at.inside.top(), at.inside.bottom());
    for ((m, t), y) in lines.iter().zip(texts).zip(tops) {
        let own = of(m);
        let ends = across(own);
        let line = Stroke::new(1.5, m.colour);
        if ends.iter().any(|e| e.y <= at.bottom) {
            if m.water {
                q.line_segment(ends, line);
                let tip = pos2(left + MARKS, own.at(left + MARKS));
                q.add(Paint::convex_polygon(
                    vec![tip, tip + vec2(-6.0, -10.0), tip + vec2(6.0, -10.0)],
                    paper,
                    line,
                ));
            } else {
                q.extend(Paint::dashed_line(&ends, line, 8.0, 5.0));
            }
        }
        let corner = pos2(left + 26.0, y);
        let behind = Rect::from_min_size(corner, t.size()).expand2(vec2(3.0, 0.0));
        p.rect_filled(behind, 2.0, paper);
        let colour = if m.confirm { warn } else { m.colour };
        p.galley(corner, t, colour);
    }
    lines.into_iter().map(|m| m.text).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_do_not_lie_on_each_other() {
        let y = spread(&[(10.0, 20.0), (15.0, 20.0), (95.0, 20.0)], 0.0, 100.0);
        assert_eq!(y, [10.0, 30.0, 80.0]);
        let y = spread(&[(90.0, 20.0), (95.0, 20.0)], 0.0, 100.0);
        assert_eq!(y, [60.0, 80.0]);
        assert!((step(100.0) - 0.5).abs() < 1e-12 && (step(10.0) - 5.0).abs() < 1e-12);
    }

    fn size(area: &[Pos2]) -> f32 {
        let twice: f32 = (0..area.len())
            .map(|k| {
                let (a, b) = (area[k], area[(k + 1) % area.len()]);
                a.x * b.y - b.x * a.y
            })
            .sum();
        twice.abs() / 2.0
    }

    /// Of 100 × 100 px a line falling from 20 to 60 leaves 40 % above it.
    #[test]
    fn a_layer_is_cut_off_by_the_line_above_it() {
        let all = corners(Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0)));
        let line = Line {
            start: 20.0,
            falls: 0.4,
        };
        let (up, low) = (cut_off(&all, line, false), cut_off(&all, line, true));
        assert!((size(&up) - 4000.0).abs() < 1e-2 && (size(&low) - 6000.0).abs() < 1e-2);
        let [top, bottom] = upright(&low, 50.0).unwrap();
        assert!((top - 40.0).abs() < 1e-3 && (bottom - 100.0).abs() < 1e-3);
        assert_eq!(within(&low, pos2(0.0, 5.0), pos2(100.0, 5.0)), None);
        // One that crosses it ends the layer between them at x = 50.
        let other = Line {
            start: 60.0,
            falls: -0.4,
        };
        let between = cut_off(&low, other, false);
        assert!((size(&between) - 1000.0).abs() < 1e-1, "{}", size(&between));
        assert!((Rect::from_points(&between).right() - 50.0).abs() < 1e-3);
    }
}
