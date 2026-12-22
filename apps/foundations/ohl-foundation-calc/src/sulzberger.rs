// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Sulzberger's block on subgrade springs, as two open sources derive it
//! (a master's thesis of the University of Seville, equations 6.1 to 6.42,
//! and a grid operator's guide, LRZ001 of 2024, section 8.3.1). The block
//! rotates about a point at two thirds of its depth; the subgrade modulus
//! of the sides grows from zero at the surface; the base lifts off where it
//! would pull. A rotation, not a failure: the ground never yields in it.

use crate::root;

/// A block seen from the side: its side along the force and the one across
/// it, its depth (m), the subgrade modulus of the sides at that depth and
/// of the base (N/m³), what pushes down on the base (N).
#[derive(Debug, Clone, Copy)]
pub struct Block {
    /// Its side along the force, m.
    pub along: f64,
    /// Its side across the force, m.
    pub across: f64,
    /// Its depth, m.
    pub depth: f64,
    /// Subgrade modulus of the sides at its depth, N/m³.
    pub side_modulus: f64,
    /// Subgrade modulus of the base, N/m³.
    pub base_modulus: f64,
    /// What pushes down, N.
    pub vertical: f64,
}

impl Block {
    /// The moment of the sides at the rotation `tan`, N·m (thesis, equation
    /// 6.19: \\( M_s = b h^3 C_h \tan\alpha / 36 \\)).
    pub fn sides(&self, tan: f64) -> f64 {
        self.across * self.depth.powi(3) * self.side_modulus * tan / 36.0
    }

    /// The moment of the base, N·m: lifted off on one side
    /// (\\( M_b = P (a/2 - \tfrac13 \sqrt{2P / (b C_k \tan\alpha)}) \\));
    /// pressed all over, the straight-line pressure's
    /// (\\( C_k b a^3 \tan\alpha / 12 \\)). Both are P a / 6 between.
    pub fn base(&self, tan: f64) -> f64 {
        let p = self.vertical.max(0.0);
        if p == 0.0 || tan <= 0.0 {
            return 0.0;
        }
        let stiffness = self.across * self.base_modulus * tan;
        let pressed = (2.0 * p / stiffness).sqrt();
        if pressed <= self.along {
            p * (self.along / 2.0 - pressed / 3.0)
        } else {
            stiffness * self.along.powi(3) / 12.0
        }
    }

    /// The pressure on the sides `z` m deep, Pa: the modulus there times
    /// the way from the point at two thirds of the depth.
    pub fn side_pressure(&self, tan: f64, z: f64) -> f64 {
        self.side_modulus * z / self.depth * (self.depth * 2.0 / 3.0 - z).abs() * tan
    }

    /// The largest pressure under the base, Pa.
    pub fn base_pressure(&self, tan: f64) -> f64 {
        let p = self.vertical.max(0.0);
        let slope = self.base_modulus * tan;
        // (Pressed over √(2 P / (b C tan α)) from its edge.)
        let lifted = (2.0 * p * slope / self.across).sqrt();
        if lifted < slope * self.along {
            lifted
        } else {
            p / (self.across * self.along) + slope * self.along / 2.0
        }
    }

    /// Both, N·m.
    pub fn moment(&self, tan: f64) -> f64 {
        self.sides(tan) + self.base(tan)
    }

    /// The rotation (tan α) under the moment `m`, N·m, about the point at
    /// two thirds of the depth.
    pub fn rotation(&self, m: f64) -> f64 {
        if m <= 0.0 {
            return 0.0;
        }
        root::rising_from_zero(|t| self.moment(t) - m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: Block = Block {
        along: 2.0,
        across: 1.5,
        depth: 2.5,
        side_modulus: 60e6,
        base_modulus: 80e6,
        vertical: 300e3,
    };

    #[test]
    fn the_base_by_hand_and_without_a_step() {
        // Pressed over 2 m at tan = 2 P / (b C a²) = 0.00125: P a / 6.
        let t = 2.0 * 300e3 / (1.5 * 80e6 * 4.0);
        assert!((BLOCK.base(t) - 100e3).abs() < 1e-6);
        assert!((BLOCK.base(t * 1.000_001) - 100e3).abs() < 1.0);
        assert!((BLOCK.base(t * 0.999_999) - 100e3).abs() < 1.0);
        // Four times it: pressed over 1 m: 300 (1 − 1/3) = 200 kN·m.
        assert!((BLOCK.base(4.0 * t) - 200e3).abs() < 1e-6);
        // Sides: 1.5 × 15.625 × 60 000 × 0.005 / 36 = 195.3125 kN·m.
        assert!((BLOCK.sides(4.0 * t) - 195_312.5).abs() < 1e-6);
        assert!((BLOCK.rotation(395_312.5) / (4.0 * t) - 1.0).abs() < 1e-9);
        // The base's largest pressure: twice the mean over the 1 m, and at
        // the change, 2 × 300 / 3 = 200 kPa, from either side.
        assert!((BLOCK.base_pressure(4.0 * t) - 400e3).abs() < 1e-3);
        assert!((BLOCK.base_pressure(t * 1.000_001) - 200e3).abs() < 1.0);
        assert!((BLOCK.base_pressure(t * 0.999_999) - 200e3).abs() < 1.0);
        assert!((BLOCK.base_pressure(0.0) - 100e3).abs() < 1e-6);
    }

    #[test]
    fn the_pressure_on_the_sides_adds_up_to_its_moment() {
        // Strips over the depth: no force left, the moment of equation 6.19.
        let (n, t) = (20_000, 0.003);
        let dz = BLOCK.depth / f64::from(n);
        let (mut force, mut moment) = (0.0, 0.0);
        for k in 0..n {
            let z = (f64::from(k) + 0.5) * dz;
            let arm = BLOCK.depth * 2.0 / 3.0 - z;
            let p = BLOCK.side_pressure(t, z) * arm.signum() * BLOCK.across * dz;
            force += p;
            moment += p * arm;
        }
        assert!(force.abs() * BLOCK.depth < 1e-5 * moment);
        assert!((moment / BLOCK.sides(t) - 1.0).abs() < 1e-6);
    }
}
