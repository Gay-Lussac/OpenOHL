// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Ivey 1967, a pier in ground with cohesion and friction, as Texas
//! Transportation Institute report 105-3 (1970) works it through in its
//! appendix A (pages 54 to 58). It counts on friction on the shaft and the
//! base, and gives the load at 5° of rotation; its earth pressure is
//! multiplied by a fit to model tests. For comparison only.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use crate::root;

/// Pounds per square foot in pascals: the fit's cohesion is in them.
const PSF: f64 = 47.880_258_98;
/// The coefficients of report 105-2 the example takes: shear on the shaft
/// and the base, earth pressure at rest, change of weight by the shear.
const J: f64 = 0.7;
const AT_REST: f64 = 0.5;
const K_WEIGHT: f64 = 0.5;

/// The strength over a part of the depth: cohesion (Pa), friction angle.
#[derive(Debug, Clone, Copy)]
pub struct Strength {
    /// Cohesion, Pa.
    pub cohesion: f64,
    /// Friction angle, rad.
    pub friction_angle: f64,
}

/// A pier: diameter, depth (m), weight per volume of the ground (N/m³), its
/// strength above and below the depth it rotates about, and what pushes down
/// on the base, the pier's weight included (N).
#[derive(Debug, Clone, Copy)]
pub struct Pier {
    /// Its diameter, m.
    pub diameter: f64,
    /// Its depth, m.
    pub depth: f64,
    /// Effective weight per volume, N/m³.
    pub weight: f64,
    /// The strength above the depth it rotates about.
    pub above: Strength,
    /// The strength below it.
    pub below: Strength,
    /// What pushes down, N.
    pub vertical: f64,
}

/// The coefficients of one part.
struct Part {
    /// Per depth: γ T and γ (π/2 K₀ + K₁ − K₀) tan φ.
    push: f64,
    shear: f64,
    /// Constant: c V and M tan φ + c π/2.
    push_c: f64,
    shear_c: f64,
}

/// The multiplier β of the earth pressure (report 105-2, page 15).
pub fn modifier(s: Strength) -> f64 {
    let t = (FRAC_PI_4 + s.friction_angle / 2.0).tan();
    6.73e-5 * s.cohesion / PSF + 10.25 * s.friction_angle.tan() + 2.686 * t - 2.141 * t * t
}

impl Part {
    fn new(s: Strength, weight: f64) -> Self {
        let (t, tan) = (
            (FRAC_PI_4 + s.friction_angle / 2.0).tan(),
            s.friction_angle.tan(),
        );
        let beta = modifier(s);
        let (k1, k2) = (beta * t * t, 2.0 * beta * t);
        let side = FRAC_PI_4 + tan / 3.0;
        Self {
            push: weight
                * (AT_REST * (1.0 - FRAC_PI_4 + tan * (FRAC_PI_4 - 1.0 / 3.0)) + k1 * side),
            shear: weight * (FRAC_PI_2 * AT_REST + k1 - AT_REST) * tan,
            push_c: s.cohesion * (FRAC_PI_4 + k2 * side),
            shear_c: s.cohesion * (k2 * tan + FRAC_PI_2),
        }
    }
}

impl Pier {
    /// The horizontal force and the moment at the surface it takes when it
    /// rotates about depth `a`.
    fn given(&self, a: f64) -> (f64, f64) {
        let (d, b) = (self.diameter, self.depth);
        let up = Part::new(
            self.above,
            self.weight * (1.0 + K_WEIGHT * self.above.friction_angle.tan()),
        );
        let low = Part::new(
            self.below,
            self.weight * (1.0 - K_WEIGHT * self.below.friction_angle.tan()),
        );
        let (a2, b2) = (a * a / 2.0, (b * b - a * a) / 2.0);
        let (a3, b3) = (a.powi(3) / 3.0, (b.powi(3) - a.powi(3)) / 3.0);
        let push_a = d * (up.push * a2 + up.push_c * a);
        let push_b = d * (low.push * b2 + low.push_c * (b - a));
        let moment_a = d * (up.push * a3 + up.push_c * a2);
        let moment_b = d * (low.push * b3 + low.push_c * b2);
        let shear_a = J * d * (up.shear * a2 + up.shear_c * a);
        let shear_b = J * d * (low.shear * b2 + low.shear_c * (b - a));
        let shear_moment = 0.74 * d / 2.0 * (shear_a + shear_b);
        let on_base = (self.vertical - shear_a + shear_b).max(0.0);
        let base = J
            * (on_base * self.below.friction_angle.tan() + self.below.cohesion * PI * d * d / 8.0);
        (
            push_a - base - push_b,
            moment_b + base * b + shear_moment - moment_a,
        )
    }

    /// The factor on `h` (N) and `m` (N·m) at the surface at 5° of rotation,
    /// and the depth it rotates about, m.
    pub fn factor(&self, h: f64, m: f64) -> (f64, f64) {
        let d = self.depth;
        if h == 0.0 && m == 0.0 {
            return (f64::INFINITY, d);
        }
        let no_force = root::between(0.0, d, |a| self.given(a).0);
        let no_moment = root::between(no_force, d, |a| self.given(a).1);
        let a = root::between(no_force, no_moment, |a| {
            let (gh, gm) = self.given(a);
            h * gm - m * gh
        });
        let (gh, gm) = self.given(a);
        (
            ((gh * h * d * d + gm * m) / (h * h * d * d + m * m)).max(0.0),
            a,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_of_the_printed_example() {
        // Report 105-3, page 55: β 4.17, T 12.46, V 14.94, each worked out
        // from rounded steps (exactly: V 14.88).
        let s = Strength {
            cohesion: 200.0 * PSF,
            friction_angle: 30f64.to_radians(),
        };
        assert!((modifier(s) - 4.17).abs() < 0.01, "{}", modifier(s));
        let p = Part::new(s, 1.0);
        assert!((p.push - 12.46).abs() < 0.03, "{}", p.push);
        assert!((p.push_c / s.cohesion - 14.94).abs() < 0.07);
    }
}
