// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A footing pulled up: the ground straight above its underside is lifted
//! with it, friction acts on the block's upright sides. After F. H.
//! Kulhawy et al. in EPRI EL-2870 (1983), section 9, equations 9-1 and
//! 9-8b, without tension under the base:
//!
//! \\( Q_u = W + \oint \int_0^D K \tan\varphi' \sigma'_v(z)\,dz\,ds \\)
//!
//! Cohesion on the sides is not counted: the source has no value proved for
//! footings.

/// The friction on the side over the vertical effective stress there, with
/// the earth pressure at rest: K tan φ', K = 1 − sin φ' (table 9-1: loose
/// fill). Angle in rad.
pub fn at_rest(friction_angle: f64) -> f64 {
    (1.0 - friction_angle.sin()) * friction_angle.tan()
}

/// The same with Rankine's active pressure, the source's for a wide pit
/// filled loosely.
pub fn active(friction_angle: f64) -> f64 {
    let sin = friction_angle.sin();
    (1.0 - sin) / (1.0 + sin) * friction_angle.tan()
}

/// A part of the depth, m, with the friction on 1 m² of the side at its top
/// and underside, Pa, in a straight line between.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    /// Its top.
    pub from: f64,
    /// Its underside.
    pub to: f64,
    /// The friction at both.
    pub friction: [f64; 2],
}

/// The friction on the sides of the block lifted, N, over its perimeter, m.
pub fn side_friction(perimeter: f64, parts: &[Part]) -> f64 {
    let sum = |p: &Part| 0.5 * (p.friction[0] + p.friction[1]) * (p.to - p.from);
    perimeter * parts.iter().map(sum).sum::<f64>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_layer_by_hand() {
        // (B + L) γ D² K tan φ (the source's form for even ground): 5 m ×
        // 20 kN/m³ × 4 m² × 0.5 × tan 30°.
        let phi = 30f64.to_radians();
        let part = Part {
            from: 0.0,
            to: 2.0,
            friction: [0.0, at_rest(phi) * 40e3],
        };
        let expected = 5.0 * 20e3 * 4.0 * 0.5 * phi.tan();
        assert!((side_friction(10.0, &[part]) - expected).abs() < 1e-6);
        // K_a = 1/3 is less than 1/2.
        assert!((active(phi) / at_rest(phi) - 2.0 / 3.0).abs() < 1e-12);
    }
}
