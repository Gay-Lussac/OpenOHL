// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The frame of the reports' cross-sections: one scale both ways (to
//! scale), a grid every few metres labelled, as inline SVG without any
//! external reference — shared by the clearance, wire clearance and
//! internal clearance reports.

use std::fmt::Write as _;

use ohl_document::esc;

use crate::fmt;

/// The required zone's style (red, dashed).
pub const ZONE_STYLE: &str = "fill=\"#e53935\" fill-opacity=\"0.18\" stroke=\"#c62828\" \
                              stroke-dasharray=\"4 3\" stroke-width=\"1\"";

/// A grid step of about a tenth of `span`.
pub fn grid_step(span: f64) -> f64 {
    [0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0]
        .into_iter()
        .find(|s| span / s <= 10.0)
        .unwrap_or(500.0)
}

/// A drawing's frame: across `u0..u1` and heights `z0..z1`, m, at one
/// scale both ways, at most 640 × 440 px of drawing.
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    u0: f64,
    u1: f64,
    z0: f64,
    z1: f64,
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
    /// The frame of `u0..u1` across and `z0..z1` up.
    pub fn new((u0, u1): (f64, f64), (z0, z1): (f64, f64)) -> Self {
        let s = (640.0 / (u1 - u0)).min(440.0 / (z1 - z0));
        let (left, top, bottom, right) = (48.0, 10.0, 34.0, 12.0);
        Self {
            u0,
            u1,
            z0,
            z1,
            s,
            left,
            top,
            width: (u1 - u0) * s + left + right,
            height: (z1 - z0) * s + top + bottom,
        }
    }

    /// The x of `u`, px.
    pub fn x(&self, u: f64) -> f64 {
        self.left + (u - self.u0) * self.s
    }

    /// The y of `z`, px.
    pub fn y(&self, z: f64) -> f64 {
        self.top + (self.z1 - z) * self.s
    }

    /// The top and bottom heights, m.
    pub fn heights(&self) -> (f64, f64) {
        (self.z0, self.z1)
    }

    /// The `<svg>` opening, the grid and its labels, `label` under it.
    pub fn open(&self, o: &mut String, label: &str) {
        let (u0, u1, z0, z1) = (self.u0, self.u1, self.z0, self.z1);
        let _ = write!(
            o,
            "<svg viewBox=\"0 0 {w:.0} {h:.0}\" width=\"{w:.0}\" height=\"{h:.0}\" \
             font-family=\"sans-serif\" font-size=\"10\" role=\"img\">",
            w = self.width,
            h = self.height
        );
        let step = grid_step((u1 - u0).max(z1 - z0));
        let digits = if step < 1.0 { 1 } else { 0 };
        let us: Vec<f64> = ticks(u0, u1, step);
        let zs: Vec<f64> = ticks(z0, z1, step);
        o.push_str("<g stroke=\"#e2e2e2\" stroke-width=\"1\">");
        for &u in &us {
            let _ = write!(
                o,
                "<line x1=\"{0:.1}\" y1=\"{1:.1}\" x2=\"{0:.1}\" y2=\"{2:.1}\"/>",
                self.x(u),
                self.y(z1),
                self.y(z0)
            );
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
    }

    /// The ground pieces (in the plane: across, height) filled down to
    /// the bottom.
    pub fn ground(&self, o: &mut String, pieces: &[Vec<[f64; 2]>]) {
        for piece in pieces.iter().filter(|p| p.len() >= 2) {
            let mut pts = String::new();
            for p in piece {
                let _ = write!(pts, "{:.1},{:.1} ", self.x(p[0]), self.y(p[1]));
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

    /// The distance found between `a` and `b` (in the plane), its words
    /// beside it, right of `a` by `clear` m at least (clear of a zone
    /// drawn round it; red: below, blue: keeping it).
    #[allow(clippy::too_many_arguments)]
    pub fn distance(
        &self,
        o: &mut String,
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
        let x = pa[0].max(pb[0]).max(self.x(a[0] + clear)) + 6.0;
        let y = (pa[1] + pb[1]) / 2.0;
        // Kept inside the drawing: written leftwards near its right edge.
        let (x, anchor) = if x > self.width - 120.0 {
            (pa[0].min(pb[0]).min(self.x(a[0] - clear)) - 6.0, "end")
        } else {
            (x, "start")
        };
        let _ = write!(
            o,
            "<text x=\"{x:.1}\" y=\"{y:.1}\" text-anchor=\"{anchor}\" font-weight=\"bold\" \
             fill=\"{}\" stroke=\"#fff\" stroke-width=\"3\" paint-order=\"stroke\">{}</text>",
            if below { "#b00" } else { "#14529a" },
            esc(words)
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

/// "4.12 m < 5.00 m" (below) or "6.00 m ≥ 5.00 m".
pub fn found_words(found: f64, required: f64) -> String {
    if found < required {
        format!("{} m < {} m", fmt(found, 2), fmt(required, 2))
    } else {
        format!("{} m ≥ {} m", fmt(found, 2), fmt(required, 2))
    }
}
