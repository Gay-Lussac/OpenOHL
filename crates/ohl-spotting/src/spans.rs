// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structures' spans in **every condition** of a run (roadmap O33
//! part 2): the weight span of each structure in each condition against
//! its type's allowable spans, and the **swing** of its suspension strings
//! across the line against their limits.
//!
//! **Weight span** — as the structure checks' Method 1 takes it
//! (`ohl_loads::capacity`): the wire's vertical load at the structure over
//! its vertical load per metre \\( w_v \\). A wire under a load \\( w \\)
//! per metre of its length, of which \\( w_v \\) vertical and
//! \\( w_h \\) across the line (wind), with the horizontal tension
//! \\( H \\) along the line, lies in the plane through its chord that
//! holds its load (swung by \\( \varphi \\), \\( \cos\varphi = w_v/w \\)):
//! a catenary of parameter \\( C' = H L'/(l\,w) \\) over a span of
//! \\( L' = \sqrt{l^2 + h^2\sin^2\varphi} \\) with a rise of
//! \\( h\cos\varphi \\) in that plane (\\( l \\) the horizontal span,
//! \\( h \\) the rise of its far end). Its vertical load at the back
//! structure over \\( w_v \\) is
//! \\( C'\sinh(u_0/C') - (H/w_v)\,h\sin^2\varphi/l \\) and at the ahead
//! structure \\( C'\sinh((L'-u_0)/C') + (H/w_v)\,h\sin^2\varphi/l \\), with
//! \\( u_0 \\) the low point's distance from the back structure in the
//! plane: exact for the catenary between the two lowest wire points (the
//! two parts add up to the wire's length; in still air the arc lengths to
//! the low point). A structure's weight span is its back span's ahead part
//! plus its ahead span's back part.
//!
//! **Swing** — a suspension string hangs where the loads at its wire point
//! balance: across the line the wire's wind on the wind span, the pull of
//! a line angle \\( \theta \\) of both spans \\( 2H\sin(\theta/2) \\) (the
//! wind from the outside of the angle: the two added) and half the
//! string's own wind; down, the wire's vertical load on the weight span and
//! half the string's weight, as the line's solve loads a string (half its
//! wind and weight at its wire point):
//! \\( \tan\psi = (w_h a + 2H\sin(\theta/2) + pA/2)/(w_v g + G/2) \\).

use crate::Condition;

/// A condition's loads as the weight spans and the swings need them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Load {
    /// The condition.
    pub cond: Condition,
    /// \\( H/w \\), the whole load, m.
    pub c: f64,
    /// \\( H/w_v \\), the vertical load only, m.
    pub c_v: f64,
    /// \\( w_v \\), N/m.
    pub vertical: f64,
    /// The wind pressure, Pa (the strings' own wind).
    pub pressure: f64,
}

impl Load {
    /// The cosine of the wire's swing, \\( w_v/w \\).
    fn cos(&self) -> f64 {
        (self.c / self.c_v).clamp(0.0, 1.0)
    }

    /// The weight-span parts of a span of horizontal length `l` whose far
    /// end is `h` higher, m: at its back structure and at its ahead one
    /// (see the module documentation). `None` when no catenary fits.
    pub fn parts(&self, l: f64, h: f64) -> Option<[f64; 2]> {
        let cos = self.cos();
        let sin2 = 1.0 - cos * cos;
        let lp = (l * l + h * h * sin2).sqrt();
        let cp = self.c * lp / l;
        let sh = (lp / (2.0 * cp)).sinh();
        if !(sh.is_finite() && sh > 0.0 && cp.is_finite()) {
            return None;
        }
        let u0 = lp / 2.0 - cp * (h * cos / (2.0 * cp * sh)).asinh();
        let chord = self.c_v * h * sin2 / l;
        let parts = [
            cp * (u0 / cp).sinh() - chord,
            cp * ((lp - u0) / cp).sinh() + chord,
        ];
        parts.iter().all(|p| p.is_finite()).then_some(parts)
    }

    /// The tangent of a suspension string's swing across the line, from
    /// straight down, as (across, down) loads over \\( w_v \\), m: on the
    /// wind span `wind`, the weight span `weight`, at the line angle
    /// `angle_deg`, with the string's own weight and wind area.
    fn swing_loads(&self, wind: f64, weight: f64, angle_deg: f64, s: &StringSwing) -> (f64, f64) {
        let cos = self.cos();
        let tan_wire = if cos > 0.0 {
            (1.0 - cos * cos).max(0.0).sqrt() / cos
        } else {
            f64::INFINITY
        };
        let half = (angle_deg.abs().to_radians() / 2.0).sin();
        let across = tan_wire * wind
            + 2.0 * self.c_v * half
            + 0.5 * self.pressure * s.wind_area / self.vertical;
        let down = weight + 0.5 * s.weight / self.vertical;
        (across, down)
    }

    /// The swing across the line of the string `s`, degrees from straight
    /// down (above 90: pushed up).
    pub fn swing_deg(&self, wind: f64, weight: f64, angle_deg: f64, s: &StringSwing) -> f64 {
        let (across, down) = self.swing_loads(wind, weight, angle_deg, s);
        across.atan2(down).to_degrees()
    }

    /// Whether the string `s` keeps its limit (cheaper than
    /// [`Load::swing_deg`]: no arc tangent below 90°).
    pub fn swing_kept(&self, wind: f64, weight: f64, angle_deg: f64, s: &StringSwing) -> bool {
        let (across, down) = self.swing_loads(wind, weight, angle_deg, s);
        if s.max_deg < 90.0 {
            down > 0.0 && across <= down * s.tan_max + 1e-12
        } else {
            across.atan2(down).to_degrees() <= s.max_deg + 1e-9
        }
    }
}

/// A suspension string of a candidate whose swing is checked: its limit
/// across the line (the smaller of its `max_swing` and `max_swing_across`,
/// its own or its insulator's) and what loads it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StringSwing {
    /// The swing it may take across the line, degrees from straight down.
    pub max_deg: f64,
    /// Its weight, N (half of it at the wire point).
    pub weight: f64,
    /// The area the wind blows on, m² (half of its wind at the wire point).
    pub wind_area: f64,
    /// \\( \tan \\) of `max_deg` (kept to compare without arc tangents).
    pub tan_max: f64,
}

impl StringSwing {
    /// A string of limit `max_deg`, weight `weight` (N) and wind area
    /// `wind_area` (m²).
    pub fn new(max_deg: f64, weight: f64, wind_area: f64) -> Self {
        StringSwing {
            max_deg,
            weight: weight.max(0.0),
            wind_area: wind_area.max(0.0),
            tan_max: max_deg.to_radians().tan(),
        }
    }
}

/// The largest swing of a structure's strings found, degrees, its
/// condition and the limit of the string.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swing {
    /// The swing, degrees from straight down.
    pub angle_deg: f64,
    /// The condition it is largest in.
    pub condition: Condition,
    /// The string's limit, degrees.
    pub max_deg: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_core::units::{Force, ForcePerLength, Length};
    use ohl_sagtension::{Catenary, SpanGeometry};

    fn load(h: f64, wv: f64, wh: f64) -> Load {
        let w = wv.hypot(wh);
        Load {
            cond: Condition::Design,
            c: h / w,
            c_v: h / wv,
            vertical: wv,
            pressure: 0.0,
        }
    }

    /// In still air the parts are the arc lengths from the structures to
    /// the low point of the catenary the sag-tension crate solves.
    #[test]
    fn still_air_parts_are_the_arc_lengths_to_the_low_point() {
        for (l, h) in [(300.0, 0.0), (420.0, 35.0), (250.0, -60.0), (500.0, 140.0)] {
            let c = 1500.0;
            let p = load(c * 10.0, 10.0, 0.0).parts(l, h).unwrap();
            let sol = Catenary::new(Force::from_si(c), ForcePerLength::from_si(1.0))
                .unwrap()
                .solve(SpanGeometry::inclined(
                    Length::from_si(l),
                    Length::from_si(h),
                ))
                .unwrap();
            let x0 = sol.low_point_x().si();
            assert!((p[0] - c * (x0 / c).sinh()).abs() < 1e-6, "{l} {h}: {p:?}");
            assert!((p[0] + p[1] - sol.length().si()).abs() < 1e-6, "{l} {h}");
        }
    }

    /// With wind the parts are the vertical loads at the ends over
    /// \\( w_v \\) of the wire integrated as a space curve
    /// (\\( H y'' = w_h s' \\), \\( H z'' = w_v s' \\)), found by
    /// shooting on its end slopes.
    #[test]
    fn wind_parts_match_the_wire_integrated_in_space() {
        for (l, h, wh) in [(400.0, 0.0, 12.0), (380.0, 60.0, 9.0), (300.0, -80.0, 20.0)] {
            let (hh, wv) = (25_000.0, 14.0);
            let p = load(hh, wv, wh).parts(l, h).unwrap();
            // Shoot: initial slopes (y'0, z'0) so that y(l) = 0, z(l) = h.
            let end = |y0: f64, z0: f64| {
                let n = 4000;
                let dx = l / n as f64;
                let (mut y, mut z, mut yp, mut zp) = (0.0, 0.0, y0, z0);
                for _ in 0..n {
                    // Midpoint steps.
                    let s = |yp: f64, zp: f64| (1.0 + yp * yp + zp * zp).sqrt();
                    let k = s(yp, zp);
                    let (ym, zm) = (yp + 0.5 * dx * wh * k / hh, zp + 0.5 * dx * wv * k / hh);
                    let km = s(ym, zm);
                    y += dx * ym;
                    z += dx * zm;
                    yp += dx * wh * km / hh;
                    zp += dx * wv * km / hh;
                }
                (y, z, zp)
            };
            let (mut y0, mut z0) = (-0.1, h / l - 0.1);
            for _ in 0..50 {
                let (y, z, _) = end(y0, z0);
                let e = 1e-7;
                let (ya, za, _) = end(y0 + e, z0);
                let (yb, zb, _) = end(y0, z0 + e);
                let (a, b, c, d) = ((ya - y) / e, (yb - y) / e, (za - z) / e, (zb - z) / e);
                let det = a * d - b * c;
                let (fy, fz) = (y, z - h);
                y0 -= (d * fy - b * fz) / det;
                z0 -= (a * fz - c * fy) / det;
            }
            let (_, _, zl) = end(y0, z0);
            let back = -hh * z0 / wv;
            let ahead = hh * zl / wv;
            assert!((p[0] - back).abs() < 0.05, "{l} {h} {wh}: {p:?} vs {back}");
            assert!(
                (p[1] - ahead).abs() < 0.05,
                "{l} {h} {wh}: {p:?} vs {ahead}"
            );
        }
    }

    /// The swing of a string: the plain pendulum on a level line, the
    /// angle's pull added.
    #[test]
    fn swing_of_a_string() {
        let mut l = load(20_000.0, 10.0, 7.5);
        l.pressure = 500.0;
        let s = StringSwing::new(50.0, 400.0, 0.2);
        // (7.5·300 + 0.5·500·0.2) / (10·250 + 200) = 2300 / 2700.
        let a = l.swing_deg(300.0, 250.0, 0.0, &s);
        assert!((a - (2300.0_f64 / 2700.0).atan().to_degrees()).abs() < 1e-9);
        assert!(l.swing_kept(300.0, 250.0, 0.0, &s));
        // A 10° angle adds 2·20 000·sin 5° = 3486.4 N across.
        let b = l.swing_deg(300.0, 250.0, 10.0, &s);
        let across = 2300.0 + 2.0 * 20_000.0 * 5.0_f64.to_radians().sin();
        assert!((b - (across / 2700.0).atan().to_degrees()).abs() < 1e-9);
        assert!(!l.swing_kept(300.0, 250.0, 10.0, &s));
        // Pulled up: beyond 90°.
        assert!(l.swing_deg(300.0, -100.0, 0.0, &s) > 90.0);
        assert!(!l.swing_kept(300.0, -100.0, 0.0, &s));
    }
}
