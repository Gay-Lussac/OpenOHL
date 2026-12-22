// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Broms 1964, short free-headed piles, as FHWA GEC 9 (2018) gives them in
//! section 6.5, equations 6-8 to 6-17. The numbers of the method (3, 9 and
//! 1.5) are the source's.
//!
//! All loads are at the ground's surface: a horizontal force `h` (N) and an
//! overturning moment `m` (N·m) acting together. The resistance is found
//! along them: [`Sand::factor`] and [`Clay::factor`] give the factor both
//! can be multiplied with until the ground fails.

use crate::root;

/// Rankine's passive earth pressure coefficient (equation 6-14).
pub fn passive(friction_angle: f64) -> f64 {
    (std::f64::consts::FRAC_PI_4 + friction_angle / 2.0)
        .tan()
        .powi(2)
}

/// The depth from the surface, in widths, over which the resistance of clay
/// is left out.
pub const LEFT_OUT: f64 = 1.5;

/// What sand carries beside a pole at most, N/m of depth: three times
/// Rankine's passive pressure over the width (section 6.5.2).
pub fn sand_carries(friction_angle: f64, stress: f64, width: f64) -> f64 {
    3.0 * passive(friction_angle) * stress * width
}

/// What clay carries beside a pole at most `z` m below the surface, N/m of
/// depth: nothing down to 1.5 widths, 9 c_u over the width below
/// (section 6.5.1).
pub fn clay_carries(strength: f64, z: f64, width: f64) -> f64 {
    if z < LEFT_OUT * width {
        0.0
    } else {
        9.0 * strength * width
    }
}

/// A pole in sand: width, depth (m), effective weight per volume (N/m³),
/// friction angle (rad).
#[derive(Debug, Clone, Copy)]
pub struct Sand {
    /// Its width across the push, m.
    pub width: f64,
    /// Its depth, m.
    pub depth: f64,
    /// Effective weight per volume, N/m³.
    pub weight: f64,
    /// Friction angle, rad.
    pub friction_angle: f64,
}

impl Sand {
    /// 1.5 γ' B K_p, N/m³ × m: half the growth of the resistance per metre.
    fn half(&self) -> f64 {
        1.5 * self.weight * self.width * passive(self.friction_angle)
    }

    /// The factor on `h` and `m` at failure (equation 6-15 solved for the
    /// loads: \\( \lambda (P L + M) = \gamma' B L^3 K_p / 2 \\)); infinite
    /// without load.
    pub fn factor(&self, h: f64, m: f64) -> f64 {
        self.half() / 3.0 * self.depth.powi(3) / (h * self.depth + m)
    }

    /// Where the shear is zero (equation 6-16) and the largest moment, there
    /// (equation 6-17), m and N·m.
    pub fn largest_moment(&self, h: f64, m: f64) -> (f64, f64) {
        let f = (h / self.half()).sqrt();
        (f, m + h * f - self.half() / 3.0 * f.powi(3))
    }
}

/// A pole in clay: width, depth (m), undrained shear strength (Pa).
#[derive(Debug, Clone, Copy)]
pub struct Clay {
    /// Its width across the push, m.
    pub width: f64,
    /// Its depth, m.
    pub depth: f64,
    /// Undrained shear strength, Pa.
    pub strength: f64,
}

impl Clay {
    /// Where the shear is zero below 1.5 B (equation 6-8), and the largest
    /// moment (equation 6-9).
    fn f_and_moment(&self, h: f64, m: f64) -> (f64, f64) {
        let f = h / (9.0 * self.strength * self.width);
        (f, m + h * (1.5 * self.width + 0.5 * f))
    }

    /// The length needed for the loads (equations 6-11 and 6-12), m.
    pub fn length_needed(&self, h: f64, m: f64) -> f64 {
        let (f, largest) = self.f_and_moment(h, m);
        1.5 * self.width + f + (largest / (2.25 * self.strength * self.width)).sqrt()
    }

    /// The factor on `h` and `m` at failure: the length needed is the depth.
    /// Infinite without load, 0 for a pole not deeper than 1.5 B.
    pub fn factor(&self, h: f64, m: f64) -> f64 {
        if h == 0.0 && m == 0.0 {
            return f64::INFINITY;
        }
        if self.depth <= 1.5 * self.width {
            return 0.0;
        }
        root::rising_from_zero(|k| self.length_needed(k * h, k * m) - self.depth)
    }

    /// Its depth and the largest moment, m and N·m.
    pub fn largest_moment(&self, h: f64, m: f64) -> (f64, f64) {
        let (f, largest) = self.f_and_moment(h, m);
        (1.5 * self.width + f, largest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, rel: f64) {
        assert!((a - b).abs() <= rel * b.abs(), "{a} is not {b}");
    }

    #[test]
    fn sand_by_hand() {
        // φ' 30°: K_p 3. γ' 20 kN/m³, B 0.5 m, L 2 m:
        // γ' B L³ K_p / 2 = 20 × 0.5 × 8 × 3 / 2 = 120 kN·m about the toe.
        let s = Sand {
            width: 0.5,
            depth: 2.0,
            weight: 20e3,
            friction_angle: 30f64.to_radians(),
        };
        near(passive(s.friction_angle), 3.0, 1e-12);
        // 5 kN with 50 kN·m at the surface: 60 kN·m about the toe.
        near(s.factor(5e3, 50e3), 2.0, 1e-12);
        assert_eq!(s.factor(0.0, 0.0), f64::INFINITY);
        // 1 m deep: 3 × 3 × 20 kPa × 0.5 m.
        near(sand_carries(s.friction_angle, 20e3, 0.5), 90e3, 1e-12);
        // f = √(5 / (1.5 × 0.5 × 20 × 3)) = 1/3 m; M = 50 + 5/3 − 15/27.
        let (f, m) = s.largest_moment(5e3, 50e3);
        near(f, 1.0 / 3.0, 1e-12);
        near(m, 50e3 + 5e3 / 3.0 - 15e3 / 27.0, 1e-12);
    }

    #[test]
    fn clay_by_hand() {
        // c_u 50 kPa, B 0.4 m: 180 kN/m below 0.6 m. H 36 kN: f 0.2 m.
        // M 23.4 kN·m: largest 23.4 + 36 (0.6 + 0.1) = 48.6 = 45 g²:
        // g = √1.08 m.
        let c = |depth| Clay {
            width: 0.4,
            depth,
            strength: 50e3,
        };
        let l = 0.8 + 1.08f64.sqrt();
        near(c(1.0).length_needed(36e3, 23.4e3), l, 1e-12);
        near(c(l).factor(36e3, 23.4e3), 1.0, 1e-9);
        assert!(c(l + 0.1).factor(36e3, 23.4e3) > 1.0);
        // 9 × 50 kPa × 0.4 m, from 0.6 m down.
        assert_eq!(clay_carries(50e3, 0.59, 0.4), 0.0);
        near(clay_carries(50e3, 0.61, 0.4), 180e3, 1e-12);
        // A moment alone: 45 g² = M.
        near(c(1.6).factor(0.0, 45e3), 1.0, 1e-9);
        assert_eq!(c(0.6).factor(1.0, 0.0), 0.0);
        assert_eq!(c(2.0).factor(0.0, 0.0), f64::INFINITY);
    }
}
