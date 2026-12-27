// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The ground of the Section: its layers with their patterns, numbers and
//! values, the surface, the water and the depths of the file, each as its
//! plane lies in the cut. Nothing calculated.

use std::borrow::Cow;

use eframe::egui;
use egui::{Align2, Color32, FontId, Pos2, Rect, Shape as Paint, Stroke, pos2, vec2};
use ohl_core::units::Length;
use ohl_foundation_model::ground::{GroundProfile, Plane};
use ohl_foundation_model::origin::Given;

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
    pattern_in(p, area, Rect::from_points(area), k, ink);
}

/// The same where `area` is a part of what lies in `r`: the pattern goes on
/// from one part to the next.
fn pattern_in(p: &egui::Painter, area: &[Pos2], r: Rect, k: usize, ink: Color32) {
    if area.len() < 3 {
        return;
    }
    let own = Rect::from_points(area).expand(0.2);
    // (From the seventh layer on the same ones, closer.)
    let gap = if (k / 6).is_multiple_of(2) { 12.0 } else { 7.0 };
    let stroke = Stroke::new(1.0, ink);
    let (w, h) = (r.width(), r.height());
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = |length: f32| (length / gap) as usize + 2;
    #[allow(clippy::cast_precision_loss)]
    let at = |k: usize| k as f32 * gap;
    let line = |a: Pos2, b: Pos2| {
        if own.intersects(Rect::from_two_pos(a, b))
            && let Some(ends) = within(area, a, b)
        {
            p.line_segment(ends, stroke);
        }
    };
    let dot = |c: Pos2| {
        // (Whether a point lies in it: a short line through it does.)
        if own.contains(c) && within(area, c - vec2(0.1, 0.0), c + vec2(0.1, 0.0)).is_some() {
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
            Part::Rows(r) if r.key == "layer" => Some(r.parts),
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

/// What stands in the ground's file of the whole site, as lines; `here`: the
/// ground at the foot.
fn marks(
    g: &GroundProfile,
    here: &GroundProfile,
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
    let depth = |v: Option<&Given<Length>>| v.map(|d| d.value.si());
    let there = here.water.as_ref();
    let water_at = depth(there.and_then(|w| w.depth.as_ref()));
    if g.boreholes.is_empty()
        && let Some(w) = &g.water
    {
        add(water_at, "water at", of("water", "depth"), water, true);
        add(
            w.none_down_to.as_ref().map(|d| d.value.si()),
            "no water found down to",
            of("water", "none_down_to"),
            water,
            false,
        );
    }
    if !g.boreholes.is_empty() {
        let none = depth(there.and_then(|w| w.none_down_to.as_ref()));
        for (depth, what, water_at) in [
            (water_at, "water at", true),
            (none, "no water found down to", false),
        ] {
            if let Some(depth) = depth.filter(|_| there.is_some_and(|w| !w.floods)) {
                out.push(Mark {
                    depth,
                    text: format!("{what} {depth:.1} m, by the boreholes"),
                    colour: water,
                    water: water_at,
                    confirm: false,
                });
            }
        }
    }
    let surface = match there {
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
            confirm: there.is_none(),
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

    /// How far apart the ground between boreholes is looked at, px.
    const APART: f32 = 8.0;

    /// Whether what the ground's planes look like in the cut is no straight
    /// line.
    fn bends(&self) -> bool {
        self.lie.boreholes().next().is_some()
    }

    /// Places across the cut, right in the drawing: px and m.
    fn stations(&self) -> Vec<(f32, f64)> {
        let (left, right) = (self.inside.left(), self.inside.right());
        // (The drawing is straight: two points say its scale.)
        let zero = (self.to)([self.foot, 0.0]).x;
        let scale = (self.to)([self.foot + 1.0, 0.0]).x - zero;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = ((right - left) / Self::APART).ceil().max(1.0) as usize;
        #[allow(clippy::cast_precision_loss)]
        let x = |k: usize| left + (right - left) * k as f32 / count as f32;
        (0..=count)
            .map(|k| (x(k), self.foot + f64::from((x(k) - zero) / scale)))
            .collect()
    }

    /// `plane` across the cut, as far as it is known.
    fn across(&self, plane: Plane) -> Vec<Pos2> {
        if !self.bends() {
            let (left, right) = (self.inside.left(), self.inside.right());
            return (self.line(plane))
                .map(|l| vec![pos2(left, l.at(left)), pos2(right, l.at(right))])
                .unwrap_or_default();
        }
        (self.stations().into_iter())
            .filter_map(|(_, h)| {
                let z = self.lie.height_of(plane, (self.plan)(h))?;
                Some((self.to)([h, z]))
            })
            .collect()
    }

    /// The layers' areas between boreholes, each in upright strips.
    fn strips(&self, layers: usize) -> Vec<Vec<Vec<Pos2>>> {
        // Per station the surface and every underside, px.
        let columns: Vec<(f32, Vec<f32>)> = (self.stations().into_iter())
            .filter_map(|(x, h)| {
                let at = (self.plan)(h);
                let (surface, g) = (self.lie.surface(at), self.lie.under(at)?);
                let y = |z: f64| (self.to)([h, z]).y.min(self.bottom.max(self.inside.top()));
                let mut all = vec![y(surface).max(self.inside.top())];
                for k in 0..layers {
                    let to = g.layers.get(k).and_then(|l| l.to);
                    let low = to.map_or(self.bottom, |t| y(surface - t.si()));
                    all.push(low.max(all[k]));
                }
                Some((x, all))
            })
            .collect();
        (0..layers)
            .map(|k| {
                (columns.windows(2))
                    .filter_map(|w| {
                        let ((x0, a), (x1, b)) = (&w[0], &w[1]);
                        let there = a[k + 1] - a[k] > 0.01 || b[k + 1] - b[k] > 0.01;
                        there.then(|| {
                            vec![
                                pos2(*x0, a[k]),
                                pos2(*x1, b[k]),
                                pos2(*x1, b[k + 1]),
                                pos2(*x0, a[k + 1]),
                            ]
                        })
                    })
                    .collect()
            })
            .collect()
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

/// Fills strips beside each other as one, so that no seams show.
fn strip(p: &egui::Painter, parts: &[Vec<Pos2>], fill: Color32) {
    let mut mesh = egui::Mesh::default();
    for area in parts {
        #[allow(clippy::cast_possible_truncation)]
        let first = mesh.vertices.len() as u32;
        for c in area {
            mesh.colored_vertex(*c, fill);
        }
        mesh.add_triangle(first, first + 1, first + 2);
        mesh.add_triangle(first, first + 2, first + 3);
    }
    p.add(mesh);
}

/// The height of a line of points at `x`, level beyond its ends.
fn on(line: &[Pos2], x: f32) -> f32 {
    let next = line.iter().position(|q| q.x > x);
    match next {
        Some(0) => line[0].y,
        Some(k) => {
            let (a, b) = (line[k - 1], line[k]);
            a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x)
        }
        None => line.last().map_or(0.0, |q| q.y),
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
    let count = g.layers.len();
    let parts: Vec<Vec<Vec<Pos2>>> = if at.bends() {
        at.strips(count)
    } else {
        at.areas(g).into_iter().map(|a| vec![a]).collect()
    };
    for (k, parts) in parts.into_iter().enumerate() {
        // (Between boreholes one below the last that counts at the foot.)
        let l = here.layers.get(k);
        let shade = if k % 2 == 0 { 0.05 } else { 0.12 };
        let fill = ink.gamma_multiply(shade);
        let all: Vec<Pos2> = parts.iter().flatten().copied().collect();
        let hull = Rect::from_points(&all);
        if at.bends() {
            strip(p, &parts, fill);
            for area in &parts {
                pattern_in(p, area, hull, k, faint);
                if area[2].y.min(area[3].y) < at.bottom - 0.5 {
                    p.line_segment([area[3], area[2]], Stroke::new(1.0, ink));
                }
            }
        } else if let Some(area) = parts.first().filter(|a| a.len() > 2) {
            p.add(Paint::convex_polygon(area.clone(), fill, Stroke::NONE));
            pattern(p, area, k, faint);
            if let Some(under) = at.line(Plane::Underside(k)) {
                let [a, b] = [at.inside.left(), at.inside.right()].map(|x| pos2(x, under.at(x)));
                // (Only where the layer is.)
                let low = cut_off(
                    area,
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
        let to = l.map(|l| l.to);
        let range = match to {
            None => "not counted under this foot".to_owned(),
            Some(Some(t)) if t.si() - top < 1e-9 => "not under this foot".to_owned(),
            Some(Some(t)) => format!("{top:.1} \u{2013} {:.1} m", t.si()),
            Some(None) => format!("from {top:.1} m down"),
        };
        let name = l.map_or(g.layers[k].name.as_str(), |l| l.name.as_str());
        let mut lines = vec![(format!("{} {name}", k + 1), false), (range, false)];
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
        let there = parts.iter().any(|a| a.len() > 2);
        let beside = |x: f32| {
            let x = if there {
                x.clamp(
                    hull.left() + 1.0,
                    (hull.right() - 1.0).max(hull.left() + 1.0),
                )
            } else {
                x
            };
            let y = (parts.iter().find_map(|a| upright(a, x)))
                .map_or(at.bottom, |[a, b]| (a + b) / 2.0);
            pos2(x, y)
        };
        let ends = [
            beside(at.inside.left() + 12.0),
            beside(at.inside.right() - 1.0),
        ];
        texts.push((ends, lines, there));
        if let Some(Some(t)) = to {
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
    let level = (at.to)([at.foot, at.surface]).y;
    let mut surface = at.across(Plane::Surface);
    if surface.len() < 2 {
        surface = vec![pos2(left, level), pos2(right, level)];
    }
    p.with_clip_rect(at.inside.intersect(p.clip_rect()))
        .line(surface.clone(), Stroke::new(2.0, ink));
    let Some((g, all)) = ground else {
        return Vec::new();
    };
    let here = (at.lie.under((at.plan)(at.foot))).unwrap_or(Cow::Borrowed(g));
    let stands = here.water.as_ref().is_some_and(|w| w.depth.is_some());
    let lines = marks(g, &here, all, water, ink);
    // (What is no plane of its own goes along with the surface.)
    let of = |m: &Mark| -> Vec<Pos2> {
        let own = at.across(Plane::Water);
        if m.water && stands && own.len() > 1 {
            return own;
        }
        let down = (at.to)([at.foot, at.surface - m.depth]).y - level;
        surface.iter().map(|q| *q + vec2(0.0, down)).collect()
    };
    let mut said = boreholes(ui, [p, q], at);
    let texts: Vec<_> = (lines.iter())
        .map(|m| {
            let colour = if m.confirm { warn } else { m.colour };
            p.layout(m.text.clone(), small.clone(), colour, MARKS - 40.0)
        })
        .collect();
    // (A line below the last depth drawn is said at the bottom.)
    let wanted: Vec<(f32, f32)> = (lines.iter().zip(&texts))
        .map(|(m, t)| (on(&of(m), left).min(at.bottom) + 2.0, t.size().y + 3.0))
        .collect();
    let tops = spread(&wanted, at.inside.top(), at.inside.bottom());
    for ((m, t), y) in lines.iter().zip(texts).zip(tops) {
        let own = of(m);
        let line = Stroke::new(1.5, m.colour);
        if own.iter().any(|e| e.y <= at.bottom) {
            if m.water {
                let tip = pos2(left + MARKS, on(&own, left + MARKS));
                q.line(own, line);
                q.add(Paint::convex_polygon(
                    vec![tip, tip + vec2(-6.0, -10.0), tip + vec2(6.0, -10.0)],
                    paper,
                    line,
                ));
            } else {
                q.extend(Paint::dashed_line(&own, line, 8.0, 5.0));
            }
        }
        let corner = pos2(left + 26.0, y);
        let behind = Rect::from_min_size(corner, t.size()).expand2(vec2(3.0, 0.0));
        p.rect_filled(behind, 2.0, paper);
        let colour = if m.confirm { warn } else { m.colour };
        p.galley(corner, t, colour);
    }
    said.extend(lines.into_iter().map(|m| m.text));
    said
}

/// How far from the cut a borehole is still drawn in it, m, and how near it
/// stands in it.
pub(crate) const DRAWN: f64 = 5.0;
const IN_IT: f64 = 0.25;

/// The boreholes in the cut and near it, each a line down to its end with its
/// undersides: what they are.
fn boreholes(ui: &egui::Ui, [p, q]: [&egui::Painter; 2], at: &Place) -> Vec<String> {
    let ink = ui.visuals().strong_text_color();
    let paper = ui.visuals().panel_fill;
    let small = FontId::proportional(12.0);
    let stroke = Stroke::new(2.0, ink);
    let mut out = Vec::new();
    let [zero, one] = [0.0, 1.0].map(|h| (at.plan)(h));
    let along = [one[0] - zero[0], one[1] - zero[1]];
    for (place, b) in at.lie.boreholes() {
        let from = [place[0] - zero[0], place[1] - zero[1]];
        let h = from[0] * along[0] + from[1] * along[1];
        let off = (from[1] * along[0] - from[0] * along[1]).abs();
        let surface = at.lie.surface(place);
        let top = (at.to)([h, surface]);
        if off > DRAWN || !at.inside.x_range().contains(top.x) {
            continue;
        }
        let ends: Vec<Pos2> = (b.layers.iter())
            .map(|l| (at.to)([h, surface - l.to.si()]))
            .collect();
        let end = ends.last().copied().unwrap_or(top);
        let text = if off <= IN_IT {
            q.line_segment([top, end], stroke);
            b.name.clone()
        } else {
            q.extend(Paint::dashed_line(&[top, end], stroke, 4.0, 4.0));
            format!("{}, {off:.1} m beside the cut", b.name)
        };
        for e in ends {
            q.line_segment([e - vec2(5.0, 0.0), e + vec2(5.0, 0.0)], stroke);
        }
        let g = p.layout_no_wrap(text.clone(), small.clone(), ink);
        let corner = pos2(
            (top.x - g.size().x / 2.0).min(at.inside.right() - g.size().x),
            (top.y - g.size().y - 4.0).max(at.inside.top()),
        );
        let behind = Rect::from_min_size(corner, g.size()).expand2(vec2(3.0, 0.0));
        p.rect_filled(behind, 2.0, paper);
        p.galley(corner, g, ink);
        out.push(format!("borehole {text}"));
    }
    out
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
