// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The steel inside a foundation in the Section: all of it that is under the
//! feet the cut goes through, seen as if the concrete were glass, with the
//! size of each kind.

use eframe::egui;
use egui::{Color32, Pos2, Shape as Paint, Stroke};
use ohl_foundation_link::steel::SteelInside;
use ohl_foundation_model::bodies::{Body, Part, Shape};
use ohl_foundation_model::inside::{Solid, What};
use ohl_foundation_model::plan::hull;
use ohl_foundation_model::steel::mm;

use crate::scene::{CLASH, GOVERNS, Marked, steel_colour};
use crate::section::Cut;

/// A size and what it is of: right and up, m.
pub(crate) struct Size {
    pub at: [f64; 2],
    pub text: String,
}

/// A piece of steel seen from the side, m.
enum Seen {
    /// A bar.
    Line(Vec<[f64; 2]>, f64),
    /// A flat or round piece: its outline.
    Face(Vec<[f64; 2]>),
}

/// The steel in the cut.
pub(crate) struct Steel {
    seen: Vec<([u8; 4], Seen)>,
    /// Where something is in the same place as something else.
    clashes: Vec<[f64; 2]>,
    /// The size of each kind, of one foot.
    pub sizes: Vec<Size>,
}

/// Whether `body` or a bar between `low` and `high` out of the drawing is of
/// the cut through `at`.
fn of_the_cut(low: f64, high: f64, at: f64, half: f64) -> bool {
    low - half <= at && at <= high + half
}

/// Of `f` what the cut through `feet` shows; what `governs` the row clicked in its colour.
pub(crate) fn of(
    f: &SteelInside,
    bodies: &[Body],
    feet: &[[f64; 3]],
    cut: Cut,
    governs: &[Marked],
) -> Steel {
    let (h, o) = if cut.along { (1, 0) } else { (0, 1) };
    let mut out = Steel {
        seen: Vec::new(),
        clashes: Vec::new(),
        sizes: Vec::new(),
    };
    let Some(through) = feet.get(cut.foot) else {
        return out;
    };
    let shown = |foot: Option<usize>| match foot {
        Some(k) if cut.all => (feet[k][o] - through[o]).abs() < 0.05,
        Some(k) => k == cut.foot,
        None => true,
    };
    // (Of the beams the ones that are cut or run along the drawing.)
    let beam = (bodies.iter())
        .filter(|b| b.part == Part::Beam)
        .filter_map(|b| match b.shape {
            Shape::Box { min, max } => {
                let beside = 1 - b.runs(feet);
                Some((max[beside] - min[beside]) / 2.0)
            }
            Shape::Round { .. } => None,
        })
        .fold(0.0, f64::max);
    let flat = |p: [f64; 3]| [p[h], p[2]];
    // Kinds in the order they come, with how many and one's words.
    let mut kinds: Vec<(What, String, usize, [f64; 2])> = Vec::new();
    let mut count = |what: What, words: String, at: [f64; 2]| {
        match kinds.iter_mut().find(|k| k.0 == what && k.1 == words) {
            Some(k) => {
                k.2 += 1;
                // (To the one furthest right, where the sizes are written.)
                if at[0] > k.3[0] + 1e-6 {
                    k.3 = at;
                }
            }
            None => kinds.push((what, words, 1, at)),
        }
    };
    for b in &f.inside.bars {
        let ends = b.line.iter().map(|p| p[o]);
        let (low, high) = ends.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| {
            (l.min(v), h.max(v))
        });
        if !shown(b.foot)
            || (b.foot.is_none() && beam > 0.0 && !of_the_cut(low, high, through[o], beam))
        {
            continue;
        }
        let line: Vec<[f64; 2]> = b.line.iter().map(|p| flat(*p)).collect();
        // (A slab's bars, and a beam's, once for all feet; those of the foot
        // cut else.)
        if b.foot.is_none_or(|k| k == cut.foot) {
            // (At the top of what stands, at the right end of what lies.)
            let stands = matches!(b.what, What::Upright | What::Starter);
            let far = |p: &[f64; 2]| p[usize::from(stands)];
            let right = (line.iter().copied()).max_by(|a, b| far(a).total_cmp(&far(b)));
            let words = format!("\u{d8} {}", mm(b.diameter));
            count(b.what, words, right.unwrap_or_default());
        }
        out.seen.push((
            steel_colour(
                b.what,
                governs.contains(&(b.foot, b.what, b.nr)),
                f.clashes(b.foot, b.what, b.nr),
            ),
            Seen::Line(line, b.diameter),
        ));
    }
    for p in f.inside.pieces.iter().filter(|p| shown(Some(p.foot))) {
        let colour = steel_colour(
            p.what,
            governs.contains(&(Some(p.foot), p.what, p.nr)),
            f.clashes(Some(p.foot), p.what, p.nr),
        );
        let mut faces: Vec<Vec<[f64; 2]>> = Vec::new();
        match &p.shape {
            Solid::Prism {
                convex, through, ..
            } => {
                for ring in convex {
                    let ends = ring
                        .iter()
                        .flat_map(|q| [*q, [0, 1, 2].map(|i| q[i] + through[i])]);
                    faces.push(hull(ends.map(flat).collect()));
                }
            }
            Solid::Rod { from, to, diameter } => {
                faces.push(rod(flat(*from), flat(*to), *diameter));
            }
        }
        if p.foot == cut.foot {
            let all = faces.iter().flatten();
            let n = all.clone().count().max(1) as f64;
            let sum = all.fold([0.0; 2], |a, q| [a[0] + q[0], a[1] + q[1]]);
            let long = (p.length).map_or(String::new(), |l| format!(", {} long", mm(l)));
            let words = if p.what == What::Grout {
                String::new()
            } else {
                format!("{}{long}", p.made_of)
            };
            count(p.what, words, sum.map(|v| v / n));
        }
        out.seen
            .extend(faces.into_iter().map(|r| (colour, Seen::Face(r))));
    }
    out.clashes = (f.places.iter())
        .filter(|p| shown(p.0))
        .map(|p| flat(p.1))
        .collect();
    // (From the top down, so that the lines to them do not cross.)
    kinds.sort_by(|a, b| b.3[1].total_cmp(&a.3[1]));
    out.sizes = (kinds.into_iter())
        .map(|(what, words, n, at)| Size {
            at,
            text: size_words(what, &words, n),
        })
        .collect();
    out
}

fn size_words(what: What, words: &str, n: usize) -> String {
    let of = if words.is_empty() {
        String::new()
    } else {
        format!(": {words}")
    };
    if n == 1 {
        format!("{}{of}", what.words())
    } else {
        format!("{n} \u{d7} {}{of}", what.words())
    }
}

/// A round piece from the side: a circle seen from its end.
fn rod(from: [f64; 2], to: [f64; 2], diameter: f64) -> Vec<[f64; 2]> {
    let d = [to[0] - from[0], to[1] - from[1]];
    let long = d[0].hypot(d[1]);
    let r = diameter / 2.0;
    if long < 1e-6 {
        return (0..16)
            .map(|k| {
                let (sin, cos) = (std::f64::consts::TAU * f64::from(k) / 16.0).sin_cos();
                [from[0] + r * cos, from[1] + r * sin]
            })
            .collect();
    }
    let n = [-d[1] / long * r, d[0] / long * r];
    vec![
        [from[0] + n[0], from[1] + n[1]],
        [to[0] + n[0], to[1] + n[1]],
        [to[0] - n[0], to[1] - n[1]],
        [from[0] - n[0], from[1] - n[1]],
    ]
}

impl Steel {
    /// The highest of it, m.
    pub fn top(&self) -> f64 {
        (self.seen.iter())
            .flat_map(|(_, s)| match s {
                Seen::Line(l, _) => l,
                Seen::Face(r) => r,
            })
            .map(|p| p[1])
            .fold(f64::NEG_INFINITY, f64::max)
    }

    /// Draws it, `to` a point of the paper.
    pub fn draw(&self, q: &egui::Painter, to: &dyn Fn([f64; 2]) -> Pos2, ink: Color32) {
        let colour = |[r, g, b, a]: [u8; 4]| Color32::from_rgba_unmultiplied(r, g, b, a);
        let scale = to([1.0, 0.0]).x - to([0.0, 0.0]).x;
        // Pieces first, the bars over them, the rings round clashes last.
        for (c, s) in &self.seen {
            if let Seen::Face(ring) = s
                && ring.len() > 2
            {
                let corners = ring.iter().map(|p| to(*p)).collect();
                let edge = Stroke::new(0.8, ink);
                q.add(Paint::convex_polygon(corners, colour(*c), edge));
            }
        }
        // (What governs over the bars that lie before it.)
        let of = |on: bool| self.seen.iter().filter(move |s| (s.0 == GOVERNS) == on);
        for (c, s) in of(false).chain(of(true)) {
            if let Seen::Line(line, diameter) = s {
                let least = if *c == GOVERNS { 3.0 } else { 1.5 };
                #[allow(clippy::cast_possible_truncation)]
                let wide = (*diameter as f32 * scale).max(least);
                let points: Vec<Pos2> = line.iter().map(|p| to(*p)).collect();
                let c = colour(*c);
                let first = points[0];
                if points.iter().all(|p| p.distance(first) < 0.5) {
                    // (It runs towards the one who looks.)
                    q.circle_filled(first, (wide / 2.0).max(2.0), c);
                } else {
                    q.add(Paint::line(points, Stroke::new(wide, c)));
                }
            }
        }
        // What governs once more over the bars before it, with a wide edge.
        for (c, s) in of(true) {
            if let Seen::Face(ring) = s
                && ring.len() > 2
            {
                let corners = ring.iter().map(|p| to(*p)).collect();
                let c = colour(*c);
                q.add(Paint::convex_polygon(corners, c, Stroke::new(3.0, c)));
            }
        }
        let [r, g, b, _] = CLASH;
        let ring = Stroke::new(1.5, Color32::from_rgb(r, g, b));
        for p in &self.clashes {
            q.circle_stroke(to(*p), 6.0, ring);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rod_from_its_end_is_round() {
        assert_eq!(rod([0.0; 2], [0.0; 2], 0.02).len(), 16);
    }
}
