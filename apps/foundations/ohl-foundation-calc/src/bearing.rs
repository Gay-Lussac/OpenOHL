// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the ground under a base can carry, by Vesić's factors as EPRI
//! EL-2870 (1983) gives them in section 7: equations 7-2 to 7-4 (factors),
//! 7-26 to 7-29 (sum and shape), 7-30 and 7-31 (the effective area of a load
//! off the centre), and those for inclined loads. For a level base; no depth
//! factors, as the source advises for a pit filled again. Ground that falls
//! away beside it: [`crate::downhill::under_a_base`].

use std::f64::consts::{FRAC_PI_4, PI};

use crate::downhill;

/// The ground: weight per volume (N/m³), effective stress beside the base,
/// cohesion (Pa), friction angle (rad).
#[derive(Debug, Clone, Copy)]
pub struct Ground {
    /// Effective weight per volume, N/m³.
    pub weight: f64,
    /// Effective vertical stress beside the base, Pa.
    pub stress: f64,
    /// Cohesion, Pa.
    pub cohesion: f64,
    /// Friction angle, rad.
    pub friction_angle: f64,
    /// How steep the surface falls away from the base, rad (0: level); the
    /// stress is then the one at the edge downhill.
    pub slope: f64,
}

/// The sides of the effective area, m, on which a load `off` the centre of
/// a base of `sides` presses evenly (equations 7-30, 7-31); 0 outside the
/// base.
pub fn effective(sides: [f64; 2], off: [f64; 2]) -> [f64; 2] {
    [0, 1].map(|k| (sides[k] - 2.0 * off[k].abs()).max(0.0))
}

impl Ground {
    /// N_c, N_q, N_γ.
    pub fn factors(&self) -> [f64; 3] {
        let tan = self.friction_angle.tan();
        if tan < 1e-9 {
            return [2.0 + PI, 1.0, 0.0];
        }
        let nq = (PI * tan).exp() * (FRAC_PI_4 + self.friction_angle / 2.0).tan().powi(2);
        [(nq - 1.0) / tan, nq, 2.0 * (nq + 1.0) * tan]
    }

    /// The horizontal force the underside of a base carries, N, pressed by
    /// `down` (N) on an effective `area` (m²): N tan φ', cast on the ground
    /// and without cohesion; without friction the strength over the area
    /// (equation 7-39).
    pub fn carries_along(&self, down: f64, area: f64) -> f64 {
        if self.friction_angle > 0.0 {
            down * self.friction_angle.tan()
        } else {
            self.cohesion * area
        }
    }

    /// The vertical load a base of `sides` (m) carries, N, when it acts
    /// `off` its centre (m); 0 outside the base.
    pub fn carries(&self, sides: [f64; 2], off: [f64; 2]) -> f64 {
        self.carries_pushed(sides, off, [0.0; 2], 1.0)
    }

    /// The same with a horizontal force on the base, `push` along its sides
    /// (N) under `down` (N): the factors for inclined loads (shape and
    /// inclination on the effective sides); 0 where the force alone moves
    /// it.
    pub fn carries_pushed(&self, sides: [f64; 2], off: [f64; 2], push: [f64; 2], down: f64) -> f64 {
        let [x, y] = effective(sides, off);
        let effective = [(x, push[0]), (y, push[1])];
        let [(b, across), (l, along)] = if effective[0].0 <= effective[1].0 {
            effective
        } else {
            [effective[1], effective[0]]
        };
        if b <= 0.0 {
            return 0.0;
        }
        let of_level = self.factors();
        let [nc, nq, _] = of_level;
        let [fc, fq, ng] = downhill::under_a_base(self.slope, self.friction_angle, of_level);
        let (r, tan) = (b / l, self.friction_angle.tan());
        let force = across.hypot(along);
        let [ic, iq, ig] = if force == 0.0 {
            [1.0; 3]
        } else {
            // (From 1 along a long base to 2 across it.)
            let (n_across, n_along) = ((2.0 + r) / (1.0 + r), (2.0 + 1.0 / r) / (1.0 + 1.0 / r));
            let n = (n_along * along * along + n_across * across * across) / (force * force);
            if tan < 1e-9 {
                let c = (1.0 - n * force / (self.cohesion * nc * b * l)).max(0.0);
                [if c.is_finite() { c } else { 0.0 }, 1.0, 0.0]
            } else {
                let left = (1.0 - force / (down + b * l * self.cohesion / tan)).max(0.0);
                let q = left.powf(n);
                [(q - (1.0 - q) / (nc * tan)).max(0.0), q, left.powf(n + 1.0)]
            }
        };
        // (N_γ below 0, clay on a slope: whole, whatever shape and push.)
        let [shape, pushed] = if ng < 0.0 {
            [1.0; 2]
        } else {
            [1.0 - 0.4 * r, ig]
        };
        b * l
            * (self.cohesion * nc * (1.0 + r * nq / nc) * ic * fc
                + 0.5 * b * self.weight * ng * shape * pushed
                + self.stress * self.slope.cos() * nq * (1.0 + r * tan) * iq * fq)
                .max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, rel: f64) {
        assert!((a - b).abs() <= rel * b.abs(), "{a} is not {b}");
    }

    #[test]
    fn the_worked_example_of_gec_6() {
        // FHWA-SA-02-054 (2002), appendix B, example 1: φ 35°, 19.6 kN/m³,
        // 2.3 m deep: N_q 33.3, N_γ 48.0; square, 2553 + 254 B kPa with a
        // water factor of 0.9 in the second term.
        let g = Ground {
            weight: 0.9 * 19.6e3,
            stress: 2.3 * 19.6e3,
            cohesion: 0.0,
            friction_angle: 35f64.to_radians(),
            slope: 0.0,
        };
        let [_, nq, ng] = g.factors();
        near(nq, 33.3, 1e-3);
        near(ng, 48.0, 1e-3);
        near(
            g.carries([4.9; 2], [0.0; 2]) / (4.9 * 4.9),
            2553e3 + 254e3 * 4.9,
            2e-3,
        );
        // Off the centre: the printed effective sides 4.75 and 4.67 m.
        let off = [(4.9 - 4.75) / 2.0, (4.9 - 4.67) / 2.0];
        near(
            g.carries([4.9; 2], off),
            g.carries([4.75, 4.67], [0.0; 2]),
            1e-12,
        );
    }

    #[test]
    fn a_push_along_the_base_by_hand() {
        // Square, 1 m, sand without weight beside: only N_γ; n = 1.5, the
        // factor (1 − 0.2)^2.5.
        let g = Ground {
            weight: 20e3,
            stress: 0.0,
            cohesion: 0.0,
            friction_angle: 35f64.to_radians(),
            slope: 0.0,
        };
        let whole = g.carries([1.0; 2], [0.0; 2]);
        let pushed = |push| g.carries_pushed([1.0; 2], [0.0; 2], push, 100e3);
        near(pushed([20e3, 0.0]), whole * 0.8f64.powf(2.5), 1e-12);
        near(pushed([12e3, -16e3]), whole * 0.8f64.powf(2.5), 1e-12);
        assert_eq!(pushed([100e3, 0.0]), 0.0);
        // A long base: across it n = 2, along it 1; the sides in any order.
        let long = |push, sides| {
            g.carries_pushed(sides, [0.0; 2], push, 100e3) / g.carries(sides, [0.0; 2])
        };
        near(long([20e3, 0.0], [1.0, 1e6]), 0.8f64.powi(3), 1e-5);
        near(long([0.0, 20e3], [1.0, 1e6]), 0.8f64.powi(2), 1e-5);
        near(long([0.0, 20e3], [1e6, 1.0]), 0.8f64.powi(3), 1e-5);
        // Clay, square: 1 − 1.5 H/(5.14 c A).
        let c = Ground {
            weight: 0.0,
            stress: 0.0,
            cohesion: 50e3,
            friction_angle: 0.0,
            slope: 0.0,
        };
        near(
            c.carries_pushed([2.0; 2], [0.0; 2], [40e3, 0.0], 300e3),
            c.carries([2.0; 2], [0.0; 2]) * (1.0 - 60e3 / (5.14159 * 200e3)),
            1e-5,
        );
    }

    #[test]
    fn clay_without_friction() {
        // A long strip: (2 + π) c.
        let g = Ground {
            weight: 0.0,
            stress: 0.0,
            cohesion: 100e3,
            friction_angle: 0.0,
            slope: 0.0,
        };
        near(g.carries([1.0, 1e9], [0.0; 2]) / 1e9, 514.16e3, 1e-4);
        assert_eq!(g.carries([1.0, 1.0], [0.5, 0.0]), 0.0);
    }
}
