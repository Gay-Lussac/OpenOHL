// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The frame of the reports' cross-sections: one scale both ways (to
//! scale), a grid every few metres labelled, as inline SVG without any
//! external reference — shared by the clearance, wire clearance and
//! internal clearance reports.
//!
//! Two things keep a drawing readable (2026-12-12):
//! - a long empty height between what is drawn (wires far above the
//!   ground) is left out: the height axis is broken there
//!   ([`Frame::fitted`]), drawn as two zigzag lines across and said under
//!   the drawing ([`Frame::break_words`]); above and below the break the
//!   drawing stays to scale, one scale both ways;
//! - labels are placed clear of each other and of the lines drawn
//!   ([`Labels`]): each at the first of its places that meets nothing,
//!   else where it meets least.

use std::fmt::Write as _;

use ohl_clearance::written::decimals;
use ohl_document::esc;

use crate::fmt;

/// The required zone's style (red, dashed).
pub const ZONE_STYLE: &str = "fill=\"#e53935\" fill-opacity=\"0.18\" stroke=\"#c62828\" \
                              stroke-dasharray=\"4 3\" stroke-width=\"1\"";

/// The height of a break in the height axis, px.
pub const BREAK_PX: f64 = 16.0;

/// The empty height kept drawn each side of a break, m.
const BREAK_MARGIN: f64 = 2.0;

/// The least height a break leaves out, m (and at least a third of the
/// whole height): a shorter empty height is drawn as it is.
const BREAK_MIN: f64 = 8.0;

/// The margins round the drawing, px: left (the heights' labels), top,
/// bottom (the across labels and the axis words), right.
const MARGINS: (f64, f64, f64, f64) = (48.0, 10.0, 34.0, 12.0);

/// A grid step of about a tenth of `span`.
pub fn grid_step(span: f64) -> f64 {
    [0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0]
        .into_iter()
        .find(|s| span / s <= 10.0)
        .unwrap_or(500.0)
}

/// A drawing's frame: across `u0..u1` and heights `z0..z1`, m, at one
/// scale both ways, at most 640 × 440 px of drawing; the heights between
/// a break's two left out.
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    u0: f64,
    u1: f64,
    z0: f64,
    z1: f64,
    /// The heights left out (low, high), m.
    cut: Option<(f64, f64)>,
    /// Pixels per metre.
    pub s: f64,
    left: f64,
    top: f64,
    /// The whole width, px.
    pub width: f64,
    /// The whole height, px.
    pub height: f64,
}

impl Frame {
    /// The frame of `u0..u1` across and `z0..z1` up, whole.
    pub fn new(u: (f64, f64), z: (f64, f64)) -> Self {
        Self::broken(u, z, None)
    }

    /// The frame of `u0..u1` across and of the heights of `parts` (each a
    /// range of heights drawn: a point, a zone, the ground), 2 m below and
    /// 3 m above them. Where the parts leave a long empty height between
    /// them — after 2 m kept each side, at least 8 m and a third of the
    /// whole — the height axis is broken there (whole metres), the rest
    /// drawn larger.
    pub fn fitted(u: (f64, f64), parts: &[(f64, f64)]) -> Self {
        let mut p: Vec<(f64, f64)> = parts
            .iter()
            .filter(|(a, b)| a.is_finite() && b.is_finite())
            .map(|&(a, b)| (a.min(b), a.max(b)))
            .collect();
        p.sort_by(|a, b| a.0.total_cmp(&b.0));
        let Some(&(first, _)) = p.first() else {
            return Self::new(u, (0.0, 1.0));
        };
        let (z0, z1) = (
            first - 2.0,
            p.iter().map(|x| x.1).fold(f64::NEG_INFINITY, f64::max) + 3.0,
        );
        // The longest empty height between the parts.
        let mut gap: Option<(f64, f64)> = None;
        let mut reach = first;
        for &(a, b) in &p {
            if a > reach && gap.is_none_or(|(lo, hi)| a - reach > hi - lo) {
                gap = Some((reach, a));
            }
            reach = reach.max(b);
        }
        let cut = gap
            .map(|(lo, hi)| ((lo + BREAK_MARGIN).ceil(), (hi - BREAK_MARGIN).floor()))
            .filter(|(lo, hi)| hi - lo >= BREAK_MIN.max((z1 - z0) / 3.0));
        Self::broken(u, (z0, z1), cut)
    }

    fn broken((u0, u1): (f64, f64), (z0, z1): (f64, f64), cut: Option<(f64, f64)>) -> Self {
        let shown = (z1 - z0) - cut.map_or(0.0, |(a, b)| b - a);
        let gap = if cut.is_some() { BREAK_PX } else { 0.0 };
        let s = (640.0 / (u1 - u0)).min((440.0 - gap) / shown);
        let (left, top, bottom, right) = MARGINS;
        Self {
            u0,
            u1,
            z0,
            z1,
            cut,
            s,
            left,
            top,
            width: (u1 - u0) * s + left + right,
            height: shown * s + gap + top + bottom,
        }
    }

    /// The x of `u`, px.
    pub fn x(&self, u: f64) -> f64 {
        self.left + (u - self.u0) * self.s
    }

    /// The y of `z`, px (a height left out: within the break, in
    /// proportion).
    pub fn y(&self, z: f64) -> f64 {
        match self.cut {
            Some((b0, b1)) if z < b1 => {
                let at = self.top + (self.z1 - b1) * self.s;
                if z <= b0 {
                    at + BREAK_PX + (b0 - z) * self.s
                } else {
                    at + BREAK_PX * (b1 - z) / (b1 - b0)
                }
            }
            _ => self.top + (self.z1 - z) * self.s,
        }
    }

    /// The top and bottom heights, m.
    pub fn heights(&self) -> (f64, f64) {
        (self.z0, self.z1)
    }

    /// The heights left out (low, high), m: none when whole.
    pub fn left_out(&self) -> Option<(f64, f64)> {
        self.cut
    }

    /// What the break leaves out, in words for under the drawing (none
    /// when whole).
    pub fn break_words(&self) -> Option<String> {
        self.cut.map(|(a, b)| {
            format!(
                "The heights from {} m to {} m are left out (between the zigzag lines): the \
                 drawing is to scale above and below them, not across them.",
                fmt(a, 0),
                fmt(b, 0)
            )
        })
    }

    /// The `<svg>` opening, the grid and its labels, `label` under it, the
    /// break drawn.
    pub fn open(&self, o: &mut String, label: &str) {
        let (u0, u1, z0, z1) = (self.u0, self.u1, self.z0, self.z1);
        let _ = write!(
            o,
            "<svg viewBox=\"0 0 {w:.0} {h:.0}\" width=\"{w:.0}\" height=\"{h:.0}\" \
             font-family=\"sans-serif\" font-size=\"10\" role=\"img\">",
            w = self.width,
            h = self.height
        );
        let shown = (z1 - z0) - self.cut.map_or(0.0, |(a, b)| b - a);
        let step = grid_step((u1 - u0).max(shown));
        let digits = if step < 1.0 { 1 } else { 0 };
        let us: Vec<f64> = ticks(u0, u1, step);
        let zs: Vec<f64> = ticks(z0, z1, step)
            .into_iter()
            .filter(|&z| self.cut.is_none_or(|(a, b)| z <= a || z >= b))
            .collect();
        // The vertical grid lines: above and below a break.
        let runs: Vec<(f64, f64)> = match self.cut {
            Some((a, b)) => vec![(b, z1), (z0, a)],
            None => vec![(z0, z1)],
        };
        o.push_str("<g stroke=\"#e2e2e2\" stroke-width=\"1\">");
        for &u in &us {
            for &(lo, hi) in &runs {
                let _ = write!(
                    o,
                    "<line x1=\"{0:.1}\" y1=\"{1:.1}\" x2=\"{0:.1}\" y2=\"{2:.1}\"/>",
                    self.x(u),
                    self.y(hi),
                    self.y(lo)
                );
            }
        }
        for &z in &zs {
            let _ = write!(
                o,
                "<line x1=\"{1:.1}\" y1=\"{0:.1}\" x2=\"{2:.1}\" y2=\"{0:.1}\"/>",
                self.y(z),
                self.x(u0),
                self.x(u1)
            );
        }
        o.push_str("</g><g fill=\"#666\">");
        for &u in &us {
            let _ = write!(
                o,
                "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{}</text>",
                self.x(u),
                self.y(z0) + 12.0,
                fmt(u, digits)
            );
        }
        for &z in &zs {
            let _ = write!(
                o,
                "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\">{}</text>",
                self.left - 4.0,
                self.y(z) + 3.5,
                fmt(z, digits)
            );
        }
        let _ = write!(
            o,
            "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{}</text></g>",
            self.x((u0 + u1) / 2.0),
            self.height - 4.0,
            esc(label)
        );
        // The break: two zigzag lines across, the axis too.
        if let Some((a, b)) = self.cut {
            for z in [b, a] {
                let y = self.y(z);
                let mut pts = String::new();
                let (x0, x1) = (self.left - 10.0, self.x(u1));
                let mut x = x0;
                let mut up = true;
                while x < x1 {
                    let _ = write!(pts, "{x:.1},{:.1} ", y + if up { -2.5 } else { 2.5 });
                    x += 4.0;
                    up = !up;
                }
                let _ = write!(
                    o,
                    "<polyline points=\"{pts}{x1:.1},{y:.1}\" fill=\"none\" stroke=\"#888\" \
                     stroke-width=\"1\"/>"
                );
            }
        }
    }

    /// The ground pieces (in the plane: across, height) filled down to
    /// the bottom (a piece lower than the frame: along its bottom).
    pub fn ground(&self, o: &mut String, pieces: &[Vec<[f64; 2]>]) {
        for piece in pieces.iter().filter(|p| p.len() >= 2) {
            let mut pts = String::new();
            for p in piece {
                let _ = write!(pts, "{:.1},{:.1} ", self.x(p[0]), self.y(p[1].max(self.z0)));
            }
            let (a, b) = (piece[0], piece[piece.len() - 1]);
            let _ = write!(
                o,
                "<polygon points=\"{pts}{:.1},{:.1} {:.1},{:.1}\" fill=\"#efe4d0\" \
                 stroke=\"none\"/><polyline points=\"{pts}\" fill=\"none\" stroke=\"#7a5a2a\" \
                 stroke-width=\"1.5\"/>",
                self.x(b[0]),
                self.y(self.z0),
                self.x(a[0]),
                self.y(self.z0)
            );
        }
    }

    /// The ground pieces' lines, px (for [`Labels::polyline`]).
    pub fn ground_px(&self, pieces: &[Vec<[f64; 2]>]) -> Vec<Vec<[f64; 2]>> {
        pieces
            .iter()
            .map(|p| {
                p.iter()
                    .map(|q| [self.x(q[0]), self.y(q[1].max(self.z0))])
                    .collect()
            })
            .collect()
    }

    /// The distance found between `a` and `b` (in the plane) and its words
    /// (red: below, blue: keeping it), placed by `labels`: first right of
    /// `a` by `clear` m at least (clear of a zone drawn round it), at the
    /// line's middle height, else left, else a little higher or lower,
    /// else round the line's middle. Its line is added to `labels`.
    #[allow(clippy::too_many_arguments)]
    pub fn distance(
        &self,
        o: &mut String,
        labels: &mut Labels,
        a: [f64; 2],
        b: [f64; 2],
        words: &str,
        below: bool,
        clear: f64,
    ) {
        let (pa, pb) = ([self.x(a[0]), self.y(a[1])], [self.x(b[0]), self.y(b[1])]);
        let _ = write!(
            o,
            "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#000\" \
             stroke-width=\"1.5\"/>",
            pa[0], pa[1], pb[0], pb[1]
        );
        labels.line(pa, pb);
        let right = pa[0].max(pb[0]).max(self.x(a[0] + clear)) + 6.0;
        let left = pa[0].min(pb[0]).min(self.x(a[0] - clear)) - 6.0;
        let mid = [(pa[0] + pb[0]) / 2.0, (pa[1] + pb[1]) / 2.0];
        let mut spots: Vec<Spot> = Vec::new();
        for dy in [0.0, -12.0, 12.0, -24.0, 24.0] {
            spots.push((right, mid[1] + 3.5 + dy, Anchor::Start));
            spots.push((left, mid[1] + 3.5 + dy, Anchor::End));
        }
        spots.extend(around(mid, 6.0));
        labels.place(
            o,
            &spots,
            words,
            Style {
                bold: true,
                fill: if below { "#b00" } else { "#14529a" },
                size: 10.0,
            },
        );
    }
}

/// The multiples of `step` from `a` to `b`.
fn ticks(a: f64, b: f64, step: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let mut v = (a / step).ceil() * step;
    while v <= b + 1e-9 {
        out.push(v);
        v += step;
    }
    out
}

/// What a cross-section leaves out, in the words of its legend: the parts
/// that are true (none: nothing). A drawing never looks complete when it is
/// not (2026-12-26).
pub fn not_drawn(what: &[(&str, bool)]) -> String {
    let what: Vec<&str> = what.iter().filter(|w| w.1).map(|w| w.0).collect();
    if what.is_empty() {
        return String::new();
    }
    format!(" Not drawn: {}.", what.join(", "))
}

/// Wires that a clearance check did not solve, for [`not_drawn`]: those of
/// routes and circuits not checked, and those without a solution.
pub const NOT_SOLVED: &str = "wires this check did not solve";

/// "4.12 m < 5.00 m" (below) or "6.00 m ≥ 5.00 m"; below by less than two
/// decimals show, with as many as it takes ("3.996 m < 4.000 m";
/// [`ohl_clearance::written::decimals`]).
pub fn found_words(found: f64, required: f64) -> String {
    if found < required {
        let d = decimals(found, required, 2);
        format!("{} m < {} m", fmt(found, d), fmt(required, d))
    } else {
        format!("{} m ≥ {} m", fmt(found, 2), fmt(required, 2))
    }
}

/// Which end of a label its x gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// Its left end.
    Start,
    /// Its middle.
    Middle,
    /// Its right end.
    End,
}

impl Anchor {
    fn svg(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Middle => "middle",
            Self::End => "end",
        }
    }
}

/// A place for a label: its x, its baseline's y (px) and its anchor.
pub type Spot = (f64, f64, Anchor);

/// A label's look.
#[derive(Debug, Clone, Copy)]
pub struct Style<'a> {
    /// Bold.
    pub bold: bool,
    /// Its colour.
    pub fill: &'a str,
    /// Its font size, px.
    pub size: f64,
}

/// The places round a point `p` (px) at `r` px, in the order tried:
/// right, left, above right, above left, below right, below left, above,
/// below — then the same twice as far.
pub fn around(p: [f64; 2], r: f64) -> Vec<Spot> {
    let mut out = Vec::with_capacity(16);
    for r in [r, 2.0 * r + 4.0] {
        let d = 0.7 * r;
        out.extend([
            (p[0] + r, p[1] + 3.5, Anchor::Start),
            (p[0] - r, p[1] + 3.5, Anchor::End),
            (p[0] + d, p[1] - d, Anchor::Start),
            (p[0] - d, p[1] - d, Anchor::End),
            (p[0] + d, p[1] + d + 8.0, Anchor::Start),
            (p[0] - d, p[1] + d + 8.0, Anchor::End),
            (p[0], p[1] - r - 1.0, Anchor::Middle),
            (p[0], p[1] + r + 9.0, Anchor::Middle),
        ]);
    }
    out
}

/// The labels of a drawing, placed clear of each other, of the marks and
/// of the lines added before them (2026-12-12): each at the first of its
/// places that meets nothing and lies inside the drawing, else at the one
/// meeting least. Text widths are estimated (0.62 em a character, bold
/// 0.66): never measured, a little wide on purpose.
#[derive(Debug, Clone)]
pub struct Labels {
    taken: Vec<[f64; 4]>,
    lines: Vec<[[f64; 2]; 2]>,
    area: [f64; 4],
}

impl Labels {
    /// No label yet in `frame`'s drawing (a break's gap taken).
    pub fn new(frame: &Frame) -> Self {
        let mut taken = Vec::new();
        if let Some((a, b)) = frame.cut {
            taken.push([
                frame.left - 10.0,
                frame.y(b) - 3.0,
                frame.width,
                frame.y(a) + 3.0,
            ]);
        }
        Self {
            taken,
            lines: Vec::new(),
            area: [
                frame.left,
                frame.top,
                frame.width - MARGINS.3,
                frame.y(frame.z0),
            ],
        }
    }

    /// A line drawn from `a` to `b`, px.
    pub fn line(&mut self, a: [f64; 2], b: [f64; 2]) {
        self.lines.push([a, b]);
    }

    /// A polyline drawn, px.
    pub fn polyline(&mut self, points: &[[f64; 2]]) {
        for w in points.windows(2) {
            self.line(w[0], w[1]);
        }
    }

    /// A mark drawn round `p`, `r` px each way.
    pub fn mark(&mut self, p: [f64; 2], r: f64) {
        self.taken.push([p[0] - r, p[1] - r, p[0] + r, p[1] + r]);
    }

    /// The box of `text` at `spot` in `style`, px.
    fn bounds(spot: Spot, text: &str, style: Style<'_>) -> [f64; 4] {
        let em = if style.bold { 0.66 } else { 0.62 };
        let w = text.chars().count() as f64 * style.size * em;
        let x0 = match spot.2 {
            Anchor::Start => spot.0,
            Anchor::Middle => spot.0 - w / 2.0,
            Anchor::End => spot.0 - w,
        };
        [
            x0 - 1.0,
            spot.1 - 0.8 * style.size - 1.0,
            x0 + w + 1.0,
            spot.1 + 0.25 * style.size + 1.0,
        ]
    }

    /// How much `b` meets: the labels and marks it overlaps, the lines it
    /// crosses, and 100 when it leaves the drawing.
    fn meets(&self, b: [f64; 4]) -> usize {
        let outside = b[0] < self.area[0]
            || b[1] < self.area[1]
            || b[2] > self.area[2]
            || b[3] > self.area[3];
        self.taken.iter().filter(|t| overlap(**t, b)).count()
            + self.lines.iter().filter(|l| crosses(**l, b)).count()
            + if outside { 100 } else { 0 }
    }

    /// `text` written at the first of `spots` that meets nothing, else at
    /// the one meeting least (the first of those), with a white halo; its
    /// box taken. Returns the spot used.
    pub fn place(&mut self, o: &mut String, spots: &[Spot], text: &str, style: Style<'_>) -> Spot {
        let mut best: Option<(usize, Spot, [f64; 4])> = None;
        for &spot in spots {
            let b = Self::bounds(spot, text, style);
            let n = self.meets(b);
            if best.is_none_or(|(m, _, _)| n < m) {
                best = Some((n, spot, b));
            }
            if n == 0 {
                break;
            }
        }
        let Some((_, spot, b)) = best else {
            return (0.0, 0.0, Anchor::Start);
        };
        self.taken.push(b);
        let _ = write!(
            o,
            "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"{}\" font-size=\"{}\"{} fill=\"{}\" \
             stroke=\"#fff\" stroke-width=\"3\" paint-order=\"stroke\">{}</text>",
            spot.0,
            spot.1,
            spot.2.svg(),
            style.size,
            if style.bold {
                " font-weight=\"bold\""
            } else {
                ""
            },
            style.fill,
            esc(text)
        );
        spot
    }
}

/// Whether boxes `a` and `b` overlap.
fn overlap(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// Whether the segment `l` crosses or lies in box `r` (clipped to it).
fn crosses(l: [[f64; 2]; 2], r: [f64; 4]) -> bool {
    let (p, q) = (l[0], l[1]);
    let d = [q[0] - p[0], q[1] - p[1]];
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (pi, qi) in [
        (-d[0], p[0] - r[0]),
        (d[0], r[2] - p[0]),
        (-d[1], p[1] - r[1]),
        (d[1], r[3] - p[1]),
    ] {
        if pi == 0.0 {
            if qi < 0.0 {
                return false;
            }
            continue;
        }
        let t = qi / pi;
        if pi < 0.0 {
            t0 = t0.max(t);
        } else {
            t1 = t1.min(t);
        }
        if t0 > t1 {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Below is never written as equal.
    #[test]
    fn the_distance_found_in_words() {
        assert_eq!(found_words(4.12, 5.0), "4.12 m < 5.00 m");
        assert_eq!(found_words(5.0, 5.0), "5.00 m ≥ 5.00 m");
        assert_eq!(found_words(3.9963, 4.0), "3.996 m < 4.000 m");
    }

    /// A long empty height between the wires and the ground is left out:
    /// whole metres, 2 m kept each side; the drawing larger; heights
    /// below and above at one scale, the break's gap between; a short one
    /// kept.
    #[test]
    fn a_long_empty_height_is_broken() {
        let wires = [(519.4, 527.4), (524.9, 524.9)];
        let ground = (498.0, 498.6);
        let f = Frame::fitted((-15.0, 15.0), &[wires[0], wires[1], ground]);
        assert_eq!(f.left_out(), Some((501.0, 517.0)));
        let whole = Frame::new((-15.0, 15.0), (496.0, 530.4));
        assert!(f.s > 1.5 * whole.s, "{} against {}", f.s, whole.s);
        // One scale above and below the break, its gap between.
        assert!((f.y(520.0) - f.y(521.0) - f.s).abs() < 1e-9);
        assert!((f.y(499.0) - f.y(500.0) - f.s).abs() < 1e-9);
        assert!((f.y(501.0) - f.y(517.0) - BREAK_PX).abs() < 1e-9);
        assert!(f.y(510.0) > f.y(517.0) && f.y(510.0) < f.y(501.0));
        assert!(f.break_words().unwrap().contains("501 m to 517 m"));
        // The grid: no height labelled inside the break; zigzags drawn.
        let mut o = String::new();
        f.open(&mut o, "across");
        assert!(!o.contains(">510</text>"));
        assert!(o.contains(">520</text>") && o.contains(">500</text>"));
        assert_eq!(o.matches("stroke=\"#888\"").count(), 2);
        // Wires 12 m above the ground: drawn whole.
        let near = Frame::fitted((-15.0, 15.0), &[(509.0, 515.0), ground]);
        assert_eq!(near.left_out(), None);
        assert!(near.break_words().is_none());
    }

    /// A label goes to the first place clear of the lines and of the
    /// labels before it, and stays inside the drawing.
    #[test]
    fn labels_keep_clear_of_lines_and_each_other() {
        let f = Frame::new((-10.0, 10.0), (0.0, 20.0));
        let mut l = Labels::new(&f);
        let p = [f.x(0.0), f.y(10.0)];
        // A line through the point to the right: the label goes left of it.
        l.line(p, [f.x(10.0), f.y(10.0)]);
        let mut o = String::new();
        let style = Style {
            bold: false,
            fill: "#333",
            size: 10.0,
        };
        let first = l.place(&mut o, &around(p, 6.0), "S2 span 3", style);
        assert_eq!(first.2, Anchor::End);
        // The same place again: another (not over the first label).
        let second = l.place(&mut o, &around(p, 6.0), "S3 span 1", style);
        assert_ne!(first, second);
        let (a, b) = (
            Labels::bounds(first, "S2 span 3", style),
            Labels::bounds(second, "S3 span 1", style),
        );
        assert!(!overlap(a, b));
        assert!(!crosses([p, [f.x(10.0), f.y(10.0)]], b));
        // At the drawing's right edge: written leftwards.
        let edge = [f.x(10.0), f.y(5.0)];
        let s = l.place(&mut o, &around(edge, 6.0), "a long label here", style);
        let b = Labels::bounds(s, "a long label here", style);
        assert!(b[2] <= f.width - MARGINS.3, "{b:?}");
        assert_eq!(o.matches("<text ").count(), 3);
    }

    #[test]
    fn a_segment_meets_a_box_when_it_crosses_or_lies_in_it() {
        let r = [0.0, 0.0, 10.0, 10.0];
        assert!(crosses([[-5.0, 5.0], [15.0, 5.0]], r));
        assert!(crosses([[2.0, 2.0], [3.0, 3.0]], r));
        assert!(!crosses([[-5.0, -1.0], [15.0, -1.0]], r));
        assert!(!crosses([[11.0, 0.0], [20.0, 10.0]], r));
        assert!(crosses([[-5.0, 15.0], [15.0, -5.0]], r));
    }
}
