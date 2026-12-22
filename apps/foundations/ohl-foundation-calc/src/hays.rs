// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Hays et al. 1974, a rigid pier in clay, as Texas Transportation Institute
//! report 211-3F (1981) gives it, pages 82 to 101, equations 8, 9, 16 and
//! 17: the ground's resistance per metre grows in a straight line from the
//! surface and turns round at the depth the pier rotates about.
//!
//! Equation 17 is printed with the other sign on its first term; the form
//! here is the equilibrium, and gives the report's worked example.

use crate::root;

/// N_p at the surface: Hays' value, the lowest of the report's (it raises it
/// for stiff clay by a figure).
const N_SURFACE: f64 = 2.0;
/// N_p in depth.
const N_DEEP: f64 = 9.0;

/// A pier in clay: width, depth (m), undrained shear strength (Pa), weight
/// per volume (N/m³).
#[derive(Debug, Clone, Copy)]
pub struct Pier {
    /// Its width across the push, m.
    pub width: f64,
    /// Its depth, m.
    pub depth: f64,
    /// Undrained shear strength, Pa.
    pub strength: f64,
    /// Effective weight per volume, N/m³.
    pub weight: f64,
}

/// The state at failure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Failure {
    /// The factor on the loads.
    pub factor: f64,
    /// The depth it rotates about, m.
    pub rotation_depth: f64,
}

impl Pier {
    /// The resistance per metre at the surface (equation 8), N/m, and its
    /// growth with depth (equation 9 and step 9 of the procedure), N/m².
    pub fn resistance(&self) -> (f64, f64) {
        let cb = self.strength * self.width;
        let growth = (N_DEEP - N_SURFACE) * cb;
        let reduced = growth / (self.weight * self.width + 0.5 * self.strength);
        (N_SURFACE * cb, growth / reduced.max(self.depth))
    }

    /// The horizontal force and the moment at the surface the ground can
    /// give when the pier rotates about depth `z` (equations 16 and 17).
    fn given(&self, z: f64) -> (f64, f64) {
        let ((p, a), d) = (self.resistance(), self.depth);
        (
            p * (2.0 * z - d) + 0.5 * a * (2.0 * z * z - d * d),
            p * (0.5 * d * d - z * z) + a / 3.0 * (d.powi(3) - 2.0 * z.powi(3)),
        )
    }

    /// Failure along `h` (N) and `m` (N·m) at the surface.
    pub fn failure(&self, h: f64, m: f64) -> Failure {
        let d = self.depth;
        if h == 0.0 && m == 0.0 {
            return Failure {
                factor: f64::INFINITY,
                rotation_depth: d,
            };
        }
        // Between the depth without a force and the one without a moment
        // the ground gives both, in every proportion once.
        let no_force = root::between(0.0, d, |z| self.given(z).0);
        let no_moment = root::between(0.0, d, |z| self.given(z).1);
        let z = root::between(no_force, no_moment, |z| {
            let (gh, gm) = self.given(z);
            h * gm - m * gh
        });
        let (gh, gm) = self.given(z);
        Failure {
            factor: (gh * h * d * d + gm * m) / (h * h * d * d + m * m),
            rotation_depth: z,
        }
    }

    /// Where the shear is zero and the largest moment, there.
    pub fn largest_moment(&self, h: f64, m: f64) -> (f64, f64) {
        let (p, a) = self.resistance();
        // p x + a x²/2 = h.
        let x = 2.0 * h / (p + (p * p + 2.0 * a * h).sqrt());
        (x, m + h * x - 0.5 * p * x * x - a * x.powi(3) / 6.0)
    }
}

/// How far a pier leans at the share `used` of its resistance, degrees:
/// report 211-3F, equation 7, \\( P/P_u = \omega / (0.538 + 0.731\,\omega)
/// \\), a mean curve of nine piers in clay, up to 2° (none: beyond).
pub fn mean_rotation(used: f64) -> Option<f64> {
    let w = 0.538 * used / (1.0 - 0.731 * used);
    (used * 0.731 < 1.0 && w <= 2.0 + 1e-9).then_some(w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_alone_and_a_force_alone_by_hand() {
        // Weight 0 and a pier so short that the growth is over the depth:
        // c 50 kPa, B 1 m, reduced = 350 / 25 = 14 m; a = 25 kN/m².
        let p = Pier {
            width: 1.0,
            depth: 2.0,
            strength: 50e3,
            weight: 0.0,
        };
        assert_eq!(p.resistance(), (100e3, 25e3));
        // Moment alone: 100 (2z − 2) + 12.5 (2z² − 4) = 0:
        // z² + 8z − 10 = 0: z = √26 − 4.
        let f = p.failure(0.0, 1.0);
        let z = 26f64.sqrt() - 4.0;
        assert!((f.rotation_depth - z).abs() < 1e-9);
        let m = 100e3 * (2.0 - z * z) + 25e3 / 3.0 * (8.0 - 2.0 * z.powi(3));
        assert!((f.factor / m - 1.0).abs() < 1e-9);
        // The two together are less than each alone.
        let both = p.failure(1.0, 1.0).factor;
        assert!(both < f.factor && both < p.failure(1.0, 0.0).factor);
        // 10 kN: 100 x + 12.5 x² = 10.
        let (x, largest) = p.largest_moment(10e3, 0.0);
        assert!((100.0 * x + 12.5 * x * x - 10.0).abs() < 1e-9);
        assert!(largest > 0.0 && largest < 10e3 * x);
    }

    #[test]
    fn the_mean_curve_ends_at_two_degrees() {
        assert!((mean_rotation(1.0).unwrap() - 2.0).abs() < 1e-9);
        assert_eq!(mean_rotation(1.2), None);
        assert_eq!(mean_rotation(0.0), Some(0.0));
    }
}
