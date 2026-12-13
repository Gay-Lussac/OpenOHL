// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **true plan** of a profile sheet (roadmap O26 item 5), the choice
//! beside the plan straightened along the route
//! ([`crate::template::PlanView`]): the ground in project coordinates,
//! **turned, not straightened**, at the horizontal scale both ways.
//!
//! - **Turned**: each sheet's stretch (from its first to its last
//!   station) is turned so its **chord** — the straight line from the
//!   axis at the first station to the axis at the last — runs along the
//!   paper, left to right. The chord's middle stands at the plan panel's
//!   middle along the paper (on a bend the stretch's ends come equally
//!   short of the panel's ends); across, the stretch's axis is centred
//!   on the panel's axis (a bend's bulge shared out to both sides).
//! - **One scale**: 1 m is the horizontal scale's length both along and
//!   across the paper (the plan across scale sets the panel's height
//!   only). Nothing is warped: a right angle stays one.
//! - **What it holds**: the straightened plan's own content, each placed
//!   where it stands on the ground — the axis with ticks at the profile's
//!   stations, the corridor's edges, the structures, wires, isoclearance
//!   lines, side lines, markers, LiDAR points and the project's drawings
//!   and orthophotos under them, a north arrow per sheet, a match line
//!   across the axis at either end of the sheet.
//! - **What leaves the panel** is cut at its edge and **said**: a
//!   structure or a wire of the sheet's stretch cut (in the sheet's warnings).
//! - **On a bend** a station stands at different places along the paper
//!   in the plan and in the profile: the sheet says by how much
//!   ([`PlanTurn::misfit`]), and the ticks on the axis give the stations to read.
//!
//! Items given only by station and offset (markers, LiDAR points, the
//! profile's side lines) are taken back to the ground with
//! [`ohl_line::route::point_at`]: exact where they were taken from beside
//! the axis (the LiDAR points are kept only there), off by up to a bend's
//! wedge for a point outside a bend.

use std::sync::Arc;

use ohl_line::Point;
use ohl_line::route::{point_at, project};

/// How the true plan puts the ground on paper: turned, at one scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn {
    /// The ground point (x, y), m, drawn at [`Turn::centre`].
    pub origin: [f64; 2],
    /// The direction (a unit vector on the ground) drawn along the
    /// paper, left to right.
    pub along: [f64; 2],
    /// Where [`Turn::origin`] is drawn on paper, mm (y down).
    pub centre: [f64; 2],
    /// mm per m, both ways.
    pub k: f64,
}

impl Turn {
    /// Ground point `p` (x, y) on paper, mm: along [`Turn::along`] to the
    /// right, right of it down (as offsets right of the line in the
    /// straightened plan).
    pub fn paper(&self, p: [f64; 2]) -> [f64; 2] {
        let (dx, dy) = (p[0] - self.origin[0], p[1] - self.origin[1]);
        let [ux, uy] = self.along;
        [
            self.centre[0] + (dx * ux + dy * uy) * self.k,
            self.centre[1] + (dx * uy - dy * ux) * self.k,
        ]
    }

    /// The ground point (x, y) drawn at `mm`: [`Turn::paper`] undone.
    pub fn ground(&self, mm: [f64; 2]) -> [f64; 2] {
        let a = (mm[0] - self.centre[0]) / self.k;
        let c = (mm[1] - self.centre[1]) / self.k;
        let [ux, uy] = self.along;
        [
            self.origin[0] + a * ux + c * uy,
            self.origin[1] + a * uy - c * ux,
        ]
    }

    /// Where north points on paper (a unit vector, y down).
    pub fn north(&self) -> [f64; 2] {
        [self.along[1], -self.along[0]]
    }
}

/// A sheet's true plan: its [`Turn`] and the route's axis (to take
/// stations and offsets to the ground and back).
#[derive(Debug, Clone, PartialEq)]
pub struct PlanTurn {
    /// The turn.
    pub turn: Turn,
    /// The route's axis in project coordinates.
    pub centre: Arc<Vec<Point>>,
}

impl PlanTurn {
    /// The turn of the stretch from `s0` to `s1` (distances along
    /// `centre`) on a plan panel `[left, width]` mm along the paper whose
    /// axis runs at `axis` mm down, at `k` mm per m (see the module).
    pub fn of_stretch(
        centre: Arc<Vec<Point>>,
        (s0, s1): (f64, f64),
        (left, width): (f64, f64),
        axis: f64,
        k: f64,
    ) -> Self {
        let a = point_at(&centre, s0, 0.0);
        let mut b = point_at(&centre, s1, 0.0);
        if (b[0] - a[0]).hypot(b[1] - a[1]) < 1e-6 {
            // No chord (a stretch of no length): the axis's direction.
            b = point_at(&centre, s0 + 1.0, 0.0);
        }
        let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
        let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
        // Across the chord (right positive): the stretch's axis points.
        let across = |p: [f64; 2]| (p[0] - a[0]) * u[1] - (p[1] - a[1]) * u[0];
        let mut s = 0.0;
        let (mut lo, mut hi) = (0.0f64, 0.0f64);
        for w in centre.windows(2) {
            s += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
            if s > s0 && s < s1 {
                let c = across([w[1][0], w[1][1]]);
                lo = lo.min(c);
                hi = hi.max(c);
            }
        }
        let mid = 0.5 * (lo + hi);
        let origin = [
            0.5 * (a[0] + b[0]) + mid * u[1],
            0.5 * (a[1] + b[1]) - mid * u[0],
        ];
        Self {
            turn: Turn {
                origin,
                along: u,
                centre: [left + 0.5 * width, axis],
                k,
            },
            centre,
        }
    }

    /// Station `s` and offset `o` (right positive) on paper, mm.
    pub fn at(&self, s: f64, o: f64) -> [f64; 2] {
        self.turn.paper(point_at(&self.centre, s, o))
    }

    /// The station and offset of the ground drawn at `mm`.
    pub fn station_offset(&self, mm: [f64; 2]) -> (f64, f64) {
        let g = self.turn.ground(mm);
        project(&self.centre, [g[0], g[1], 0.0])
    }

    /// The axis from `s0` to `s1` on paper: its points between and both
    /// ends.
    pub fn axis(&self, s0: f64, s1: f64) -> Vec<[f64; 2]> {
        let mut out = vec![self.at(s0, 0.0)];
        let mut s = 0.0;
        for w in self.centre.windows(2) {
            s += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
            if s > s0 + 1e-9 && s < s1 - 1e-9 {
                out.push(self.turn.paper([w[1][0], w[1][1]]));
            }
        }
        out.push(self.at(s1, 0.0));
        out
    }

    /// The line at offset `o` beside the axis from `s0` to `s1`, on
    /// paper: each segment of the axis shifted (at a bend the two
    /// segments' ends, not joined — as the ground's side lines).
    pub fn beside(&self, s0: f64, s1: f64, o: f64) -> Vec<Vec<[f64; 2]>> {
        let mut out = Vec::new();
        let mut s: f64 = 0.0;
        for w in self.centre.windows(2) {
            let len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
            let (a, b) = (s.max(s0), (s + len).min(s1));
            s += len;
            if len <= 0.0 || b <= a {
                continue;
            }
            let (ux, uy) = ((w[1][0] - w[0][0]) / len, (w[1][1] - w[0][1]) / len);
            let at = |t: f64| {
                let d = t - (s - len);
                self.turn
                    .paper([w[0][0] + ux * d + uy * o, w[0][1] + uy * d - ux * o])
            };
            out.push(vec![at(a), at(b)]);
        }
        out
    }

    /// The largest distance along the paper, mm, between where a station
    /// of the stretch `s0`–`s1` stands in the plan and in the profile
    /// (`x`: the profile's x of a station): 0 on a straight stretch.
    pub fn misfit(&self, (s0, s1): (f64, f64), x: impl Fn(f64) -> f64) -> f64 {
        let n = 64;
        (0..=n)
            .map(|i| s0 + (s1 - s0) * f64::from(i) / f64::from(n))
            .chain(
                // The bends themselves.
                self.centre
                    .windows(2)
                    .scan(0.0, |s, w| {
                        *s += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                        Some(*s)
                    })
                    .filter(|s| *s > s0 && *s < s1),
            )
            .map(|s| (self.at(s, 0.0)[0] - x(s)).abs())
            .fold(0.0, f64::max)
    }
}

/// A point of the sheet's plan within its panel `rect` (left, top,
/// width, height) across the paper, with a hundredth of a millimetre to
/// spare. Along the paper the panel ends at the match lines, where the
/// next sheet goes on (a structure at the sheet's end is drawn whole, a
/// crossarm at a bend reaching a little past it): nothing of the stretch
/// is cut there.
pub(crate) fn inside(p: [f64; 2], rect: [f64; 4]) -> bool {
    p[1] >= rect[1] - 0.01 && p[1] <= rect[1] + rect[3] + 0.01
}

/// What the true plan of stretch `s0`–`s1` cuts at its panel's edge
/// `rect`, in words (none: nothing): the structures of the stretch whose
/// position lies above or below the panel, the wires with a point of the
/// stretch there; `at` puts a ground point on paper.
pub(crate) fn cuts(
    d: &crate::RouteDrawing,
    (s0, s1): (f64, f64),
    rect: [f64; 4],
    at: impl Fn([f64; 2]) -> [f64; 2],
) -> Vec<String> {
    let within = |s: f64| s >= s0 - 1e-6 && s <= s1 + 1e-6;
    let structures: Vec<&str> = d
        .structures
        .iter()
        .chain(d.versions.iter().flat_map(|v| &v.structures))
        .filter(|m| within(m.station) && !inside(at(m.xy), rect))
        .map(|m| m.id.as_str())
        .collect();
    let wires: Vec<&str> = d
        .wires
        .iter()
        .chain(d.versions.iter().flat_map(|v| &v.wires))
        .filter(|w| {
            w.points
                .iter()
                .zip(&w.xy)
                .any(|(p, q)| within(p[0]) && !inside(at(*q), rect))
        })
        .map(|w| w.label.as_str())
        .collect();
    let list = |names: &[&str]| {
        let mut t = names.iter().take(6).copied().collect::<Vec<_>>().join(", ");
        if names.len() > 6 {
            t.push_str(&format!(" and {} more", names.len() - 6));
        }
        t
    };
    let mut out = Vec::new();
    if !structures.is_empty() {
        out.push(format!(
            "the true plan cuts {} structure{} of the sheet's stretch at its panel's edge: {} — \
             a taller plan panel ([layout] plan_height), a wider line width or a smaller scale \
             shows {}",
            structures.len(),
            if structures.len() == 1 { "" } else { "s" },
            list(&structures),
            if structures.len() == 1 { "it" } else { "them" },
        ));
    }
    if !wires.is_empty() {
        out.push(format!(
            "the true plan cuts {} wire{} of the sheet's stretch at its panel's edge: {}",
            wires.len(),
            if wires.len() == 1 { "" } else { "s" },
            list(&wires),
        ));
    }
    out
}
