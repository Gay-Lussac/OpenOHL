// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The shafts of steel poles by **SIA 263:2013** ([`shaft_usage`], the
//! plugin's pole method `sia263-2013`, `pole-check`; decided 2026-11-03):
//! OpenOHL's core had it until 2026-12-22 (`ohl_structures_fe::sia263`),
//! moved here unchanged (O4 stage 3) but for γ_M1, now the parameter
//! file's as the members' ([`crate::params`]; without one the standard's
//! 1.05, as before). Built, in active development, not approved yet.
//! Clause, table and formula numbers are the standard's; the theory page
//! (`docs/theory/sia263.md`, "Steel pole shafts") explains every step.

use crate::params::{self, gamma_m1};
use crate::pole::{Case, Pole, PoleResult, Shaft, check_cases, shafts};
use crate::sia263::{Element, K_INTERNAL, TITLE, epsilon, rho};

/// What SIA 263 asks of a pole that is not checked: its buckling as a
/// member is left out, so a slender pole under a large vertical load can
/// use more than said; a pole's elasticity with P-Delta covers its second
/// order, not the imperfections of 4.2.3 (4.5.1.1).
pub const NOT_CHECKED: &str = "the pole's buckling as a member not checked (SIA 263 4.5.1)";

/// The usage of a steel pole's shaft section by SIA 263 (a round or
/// polygonal tube; decided 2026-11-03): axial force `p` (compression
/// positive), moment `m`, shear `v` and torsion `torsion` of the loads
/// above, yield `fy`, the load case's strength factor.
///
/// - class by Table 5a: a tube's D/t (50, 70, 90 ε²; class 4 has no rule
///   in SIA 263: said, no usage below infinity), a polygon's flats at
///   mid-thickness (D − t) tan(π/n) as internal elements (33, 38, 42 ε);
///   a class 4 polygon by its effective flats (ρ, k = 4: A_eff, and W_eff
///   ≈ ρ W, on the safe side);
/// - σ = N/A(_eff) + M/W(_eff) (5.2, 5.3.5: elastic, on the safe side
///   for classes 1 and 2), τ = 2V/A + T/(2 A_m t) (thin-walled, Bredt);
/// - the von Mises criterion (3.2.2.5) √(σ² + 3τ²) ≤ f_y/γ_M1 on the
///   compression and the tension side.
pub fn shaft_usage(
    s: &Shaft,
    p: f64,
    m: f64,
    v: f64,
    torsion: f64,
    fy: f64,
    strength: f64,
) -> (f64, String) {
    let (a, i) = s.area_inertia();
    let w = i / s.reach();
    let e2 = epsilon(fy).powi(2);
    let (class, rho_eff, what) = match s.sides.filter(|n| *n <= 16) {
        None => {
            let d_t = s.d / s.t;
            let class = Element::Tube(d_t).class(fy);
            if class == 4 {
                return (
                    f64::INFINITY,
                    format!(
                        "D/t {d_t:.0} above 90 ε² = {:.0}: class 4 tube, outside SIA 263",
                        90.0 * e2
                    ),
                );
            }
            (class, 1.0, format!("D/t {d_t:.0}"))
        }
        Some(n) => {
            let n = f64::from(n);
            let flat = (s.d - s.t) * (std::f64::consts::PI / n).tan();
            let class = Element::Internal(flat / s.t).class(fy);
            let r = if class == 4 {
                rho(flat / s.t, K_INTERNAL, fy)
            } else {
                1.0
            };
            (class, r, format!("b/t {:.1}", flat / s.t))
        }
    };
    let (a_eff, w_eff) = if rho_eff < 1.0 {
        let n = f64::from(s.sides.unwrap_or(0));
        let flat = (s.d - s.t) * (std::f64::consts::PI / n.max(3.0)).tan();
        ((a - n * (1.0 - rho_eff) * flat * s.t).max(0.0), rho_eff * w)
    } else {
        (a, w)
    };
    let am = s.enclosed();
    let tau = 2.0 * v.abs() / a + torsion.abs() / (2.0 * am * s.t);
    let sb = m.abs() / w_eff;
    let fyd = strength * fy / gamma_m1();
    let mises = |sigma: f64| (sigma * sigma + 3.0 * tau * tau).sqrt();
    let comp = mises(p.max(0.0) / a_eff + sb);
    let tens = mises((-p).max(0.0) / a + sb);
    let (side, sigma) = if comp >= tens {
        ("compression", comp)
    } else {
        ("tension", tens)
    };
    (
        sigma / fyd,
        format!(
            "{side} side {:.0} MPa of f_y/γ_M1 {:.0} MPa (von Mises, 3.2.2.5), class {class} ({what}){}",
            sigma / 1e6,
            fyd / 1e6,
            if rho_eff < 1.0 {
                format!(", effective flats ρ {rho_eff:.2}")
            } else {
                String::new()
            }
        ),
    )
}

/// The governing section of a steel pole in each load case
/// ([`shaft_usage`] at every section, with the γ_M1 of the call: one that
/// is not the standard's is said). Err: no yield strength, a solid
/// section, or forces not as they must be.
pub fn check_pole(pole: &Pole, cases: &[Case]) -> Result<Vec<PoleResult>, String> {
    let (fy, shafts) = shafts(pole, TITLE)?;
    let basis = if gamma_m1() == params::GAMMA_M1 {
        String::new()
    } else {
        format!(
            "γ_M1 {} (from the parameter file; the standard's {})",
            gamma_m1(),
            params::GAMMA_M1
        )
    };
    check_cases(pole, cases, &basis, Some(NOT_CHECKED), |k, f, strength| {
        let s = &shafts[k];
        let (u, words) = shaft_usage(s, f.axial, f.moment, f.shear, f.torsion, fy, strength);
        (u, s.yield_moment(fy), words)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::GAMMA_M1;

    /// A round tube's section by hand: σ = N/A + M/W, τ = 2V/A + T/(2A_m t),
    /// von Mises against f_y/γ_M1; a tube above 90 ε² is outside.
    #[test]
    fn pole_shaft_by_hand() {
        let shaft = Shaft {
            sides: None,
            d: 0.5,
            t: 0.010,
            bend_radius: None,
        };
        let (fy, p, m, v, t) = (355e6, 50e3, 200e3, 20e3, 5e3);
        let (a, i) = shaft.area_inertia();
        let w = i / 0.25;
        // D/t 50: class 3 in S 355 (above 70 ε² = 46.4, within 90 ε²).
        let am = std::f64::consts::PI / 4.0 * (0.5f64 - 0.010).powi(2);
        let tau = 2.0 * v / a + t / (2.0 * am * 0.010);
        let sigma = p / a + m / w;
        let want = (sigma * sigma + 3.0 * tau * tau).sqrt() / (fy / GAMMA_M1);
        let (u, words) = shaft_usage(&shaft, p, m, v, t, fy, 1.0);
        assert!((u - want).abs() < 1e-12, "{u} {want} {words}");
        assert!(words.contains("class 3"), "{words}");
        let thin = Shaft { t: 0.008, ..shaft };
        let (u, words) = shaft_usage(&thin, p, m, v, t, fy, 1.0);
        assert!(
            u.is_infinite() && words.contains("outside SIA 263"),
            "{words}"
        );
    }

    /// Nothing jumps where the axial force changes its sign, round and
    /// polygonal shafts, with bending, shear and torsion.
    #[test]
    fn a_shafts_usage_at_no_axial_force() {
        for k in 0..400 {
            let x = |m: u32| f64::from((k * 37 + 11) % m) / f64::from(m);
            let s = Shaft {
                sides: [None, Some(8), Some(12), Some(16)][k as usize % 4],
                d: 0.2 + 0.8 * x(101),
                t: 0.006 + 0.014 * x(53),
                bend_radius: None,
            };
            let (a, i) = s.area_inertia();
            let m = 1.5 * 355e6 * i / s.reach() * x(97);
            let (v, t) = (0.05 * a * 355e6 * x(31), 0.2 * m * x(29));
            let at = |n: f64| shaft_usage(&s, n, m, v, t, 355e6, 1.0).0;
            let (u0, small) = (at(0.0), 1e-7 * a * 355e6);
            for n in [-small, small] {
                assert!(
                    at(n) == u0 || (at(n) - u0).abs() < 1e-5 * (1.0 + u0),
                    "{k} {s:?} {} {u0}",
                    at(n)
                );
            }
        }
    }
}
