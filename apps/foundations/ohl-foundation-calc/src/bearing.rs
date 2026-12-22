// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the ground under a base can carry, by Vesić's factors as EPRI
//! EL-2870 (1983) gives them in section 7: equations 7-2 to 7-4 (factors),
//! 7-26 to 7-29 (sum and shape), 7-30 and 7-31 (the effective area of a load
//! off the centre). For a vertical load on a level base; no depth factors,
//! as the source advises for a pit filled again.

use std::f64::consts::{FRAC_PI_4, PI};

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

    /// The vertical load a base of `sides` (m) carries, N, when it acts
    /// `off` its centre (m); 0 outside the base.
    pub fn carries(&self, sides: [f64; 2], off: [f64; 2]) -> f64 {
        let a = sides[0] - 2.0 * off[0].abs();
        let b = sides[1] - 2.0 * off[1].abs();
        let (b, l) = (a.min(b), a.max(b));
        if b <= 0.0 {
            return 0.0;
        }
        let [nc, nq, ng] = self.factors();
        let r = b / l;
        b * l
            * (self.cohesion * nc * (1.0 + r * nq / nc)
                + 0.5 * b * self.weight * ng * (1.0 - 0.4 * r)
                + self.stress * nq * (1.0 + r * self.friction_angle.tan()))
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
    fn clay_without_friction() {
        // A long strip: (2 + π) c.
        let g = Ground {
            weight: 0.0,
            stress: 0.0,
            cohesion: 100e3,
            friction_angle: 0.0,
        };
        near(g.carries([1.0, 1e9], [0.0; 2]) / 1e9, 514.16e3, 1e-4);
        assert_eq!(g.carries([1.0, 1.0], [0.5, 0.0]), 0.0);
    }
}
