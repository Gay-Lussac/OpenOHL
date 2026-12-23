// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What ground that falls away beside a foundation gives less than level
//! ground.
//!
//! The way it falls is not looked at: every load is taken as pushing
//! downhill, the worst way it can act.
//!
//! *Beside a pole, a block or a pile*, in sand: the lower of two shares of
//! the level ground's resistance. L. C. Reese's wedge in front of a pile on a
//! slope θ (FHWA-HIF-18-031, GEC 9, 2018, appendix A.7, equations A-47 to
//! A-50) over the one on level ground, at the surface, where it is the
//! smallest:
//!
//! \\[ s = \frac{K_p / (1 + \tan\beta \tan\theta) - K_a(\theta)}{K_p - K_a(0)},
//!    \quad \beta = 45° + \varphi/2, \quad
//!    K_a(\theta) = \cos\theta \frac{\cos\theta - \sqrt{\cos^2\theta -
//!    \cos^2\varphi}}{\cos\theta + \sqrt{\cos^2\theta - \cos^2\varphi}} \\]
//!
//! and \\( 1 / (1 + a \tan\theta) \\), which has the form of Reese's for clay
//! and goes through the share full-scale tests led to on a slope of 1 in 2
//! (Oregon State University for Caltrans, 2012, section 14: 0.3 on the
//! slope, 0.5 at its edge). In clay \\( 1 / (1 + 2 \tan\theta) \\): the
//! same tests' 0.5, below Reese's \\( 1 / (1 + \tan\theta) \\) (equation
//! A-45). The shares hold at every depth, on the safe side: the sources
//! have the slope matter down to 9 or 10 widths only.
//!
//! *Under a base*: [`under_a_base`]. *Pulled up*: [`rubs`], and in clay
//! [`Falls::clay_pulled`].

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use ohl_foundation_model::ground::GroundProfile;

use crate::broms;
use crate::site::Site;

/// tan θ of the slope the full-scale tests were made on: 1 in 2.
const TESTED: f64 = 0.5;
/// The steepest slope measured in sand (centrifuge, 3 across for 2 down).
const STEEPEST_IN_SAND: f64 = 2.0 / 3.0;
/// Their share on that slope, and at its edge, in sand.
const ON_IT: f64 = 0.3;
/// The second.
const AT_ITS_EDGE: f64 = 0.5;
/// Their share in clay, both.
const IN_CLAY: f64 = 0.5;
/// Beyond that many widths from the edge nobody has seen a difference: the
/// sources give 2.5 to 20.
pub const SEEN_TO: f64 = 20.0;
/// Under a base the most the charts of Meyerhof show, widths.
const UNDER_TO: f64 = 6.0;

/// Ground that falls away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Falls {
    /// How steep, rad (above 0).
    pub angle: f64,
    /// Level ground round the foundation before it does, m (none: the slope
    /// starts under it).
    pub level: Option<f64>,
}

/// The share left on the tested slope as one of any slope: 1 where it is
/// level.
fn through(share: f64, tan: f64) -> f64 {
    1.0 / (1.0 + (1.0 / share - 1.0) * tan / TESTED)
}

/// Rankine's active pressure under a surface that slopes by `slope`
/// (equation A-50).
fn active(slope: f64, friction_angle: f64) -> f64 {
    let (cos, root) = (
        slope.cos(),
        (slope.cos().powi(2) - friction_angle.cos().powi(2))
            .max(0.0)
            .sqrt(),
    );
    cos * (cos - root) / (cos + root)
}

/// Reese's wedge downhill over the one on level ground, at the surface.
fn reese(slope: f64, friction_angle: f64) -> f64 {
    let kp = broms::passive(friction_angle);
    let steep = (FRAC_PI_4 + friction_angle / 2.0).tan() * slope.tan();
    let whole = kp - active(0.0, friction_angle);
    if whole <= 0.0 {
        return 0.0;
    }
    ((kp / (1.0 + steep) - active(slope, friction_angle)) / whole).max(0.0)
}

impl Falls {
    /// Whether the slope starts far enough away not to count beside a
    /// foundation `width` wide.
    pub fn far(&self, width: f64) -> bool {
        self.level.is_some_and(|l| l >= SEEN_TO * width)
    }

    /// What is left of the resistance of sand beside a pole, a block or a
    /// pile `width` wide; the error says why no source reaches.
    pub fn sand(&self, width: f64, friction_angle: f64) -> Result<f64, String> {
        if self.far(width) {
            return Ok(1.0);
        }
        let tan = self.angle.tan();
        if tan > STEEPEST_IN_SAND + 1e-9 {
            return Err(self.steeper(STEEPEST_IN_SAND, "in sand"));
        }
        self.below(friction_angle)?;
        let measured = if self.level.is_some() {
            AT_ITS_EDGE
        } else {
            ON_IT
        };
        Ok(through(measured, tan).min(reese(self.angle, friction_angle)))
    }

    /// The same of clay.
    pub fn clay(&self, width: f64) -> Result<f64, String> {
        if self.far(width) {
            return Ok(1.0);
        }
        let tan = self.angle.tan();
        if tan > TESTED + 1e-9 {
            return Err(self.steeper(TESTED, "in clay"));
        }
        Ok(through(IN_CLAY, tan))
    }

    /// Of a layer whose strength is not given: the lowest a source has.
    pub fn unknown(&self, width: f64) -> Result<f64, String> {
        self.clay(width).map(|clay| {
            if self.far(width) {
                1.0
            } else {
                clay.min(through(ON_IT, self.angle.tan()))
            }
        })
    }

    fn steeper(&self, than: f64, what: &str) -> String {
        format!(
            "resistance to the side on a slope of {:.1}° (the tests {what} end at {:.1}°)",
            self.angle.to_degrees(),
            than.atan().to_degrees()
        )
    }

    /// Ground without cohesion does not stand steeper than its friction
    /// angle, and the methods end there.
    fn below(&self, friction_angle: f64) -> Result<(), String> {
        if self.angle < friction_angle {
            return Ok(());
        }
        Err(format!(
            "resistance on a slope of {:.1}°, which is not below its friction angle of {:.1}°",
            self.angle.to_degrees(),
            friction_angle.to_degrees()
        ))
    }

    /// The slope that counts under a base `width` wide on ground of this
    /// friction angle, rad: 0 where it starts far enough away. The error says
    /// why the method does not reach.
    ///
    /// Far enough: the ground pushed aside reaches
    /// \\( B \tan(45° + \varphi/2)\, e^{(\pi/2) \tan\varphi} \\) from the
    /// base in the figure the factors N_c and N_q come from (L. Prandtl),
    /// and Meyerhof's charts show a difference up to 6 widths; the larger
    /// counts.
    pub fn under(&self, width: f64, friction_angle: f64) -> Result<f64, String> {
        let pushed =
            (FRAC_PI_4 + friction_angle / 2.0).tan() * (FRAC_PI_2 * friction_angle.tan()).exp();
        if (self.level).is_some_and(|l| l >= width * pushed.max(UNDER_TO)) {
            return Ok(0.0);
        }
        if self.angle >= FRAC_PI_4 {
            return Err(format!(
                "bearing capacity on a slope of {:.1}° (the methods end at 45°)",
                self.angle.to_degrees()
            ));
        }
        if friction_angle > 0.0 {
            self.below(friction_angle)?;
        }
        Ok(self.angle)
    }

    /// What clay's undrained strength holds less against a pull: the plates
    /// of S. Narasimha Rao and Y. V. S. N. Prasad (Soils and Foundations
    /// 32(4), 1992, 164 to 170), \\( 1 - \theta/240° \\) up to 30° and
    /// \\( 0.875 - (\theta - 30°)/95° \\) up to 45°; steeper: nothing.
    pub fn clay_pulled(&self, width: f64) -> f64 {
        if self.far(width) {
            return 1.0;
        }
        match self.angle.to_degrees() {
            d if d <= 30.0 => 1.0 - d / 240.0,
            d if d <= 45.0 => 0.875 - (d - 30.0) / 95.0,
            _ => 0.0,
        }
    }
}

/// The least friction on the upright side of a footing pulled up, over the
/// vertical effective stress beside it at the same depth, where the ground
/// falls away from that side by `slope`; 0 where it falls as steeply as its
/// friction angle, or more. Own derivation:
///
/// Ground without cohesion never presses less on an upright side than the
/// wedge that slides down towards it, C. A. Coulomb's active pressure. The
/// side lifted holds that wedge up with all the friction there is, φ, which
/// makes the pressure least. With the surface falling away by θ:
///
/// \\[ K = \frac{\cos^2\varphi}{\cos\varphi \left(1 +
///    \sqrt{\frac{\sin 2\varphi\, \sin(\varphi + \theta)}
///    {\cos\varphi \cos\theta}}\right)^2}, \quad
///    \tau / \sigma'_v = K \sin\varphi \\]
///
/// Beside the other sides the ground stands higher and presses more.
pub fn rubs(slope: f64, friction_angle: f64) -> f64 {
    if slope >= friction_angle {
        return 0.0;
    }
    let (sin, cos) = friction_angle.sin_cos();
    let root = ((2.0 * friction_angle).sin() * (friction_angle + slope).sin()
        / (cos * slope.cos()))
    .sqrt();
    cos * sin / (1.0 + root).powi(2)
}

/// What a cohesion takes off that friction, Pa: ground that holds itself up
/// presses less, \\( 2 c \tan(45° - \varphi/2) \\) at the most, as beside a
/// smooth side; the cohesion itself is not counted.
pub fn cohesion_takes(cohesion: f64, friction_angle: f64) -> f64 {
    2.0 * cohesion * (FRAC_PI_4 - friction_angle / 2.0).tan() * friction_angle.tan()
}

/// What a slope leaves of the three terms of the bearing capacity of ground
/// with the friction angle φ and the factors `n` (N_c, N_q, N_γ by Vesić):
/// what N_c and N_q are taken times, and the N_γ that counts.
///
/// The lower of two for each: Vesić's \\( (1 - \tan\omega)^2 \\) (EPRI
/// EL-2870, equations 7-44 and 7-45) and Hansen's
/// \\( (1 - 0.5 \tan\omega)^5 \\) (EM 1110-1-1905, table 4-5), the second
/// for N_γ with Hansen's own \\( 1.5 (N_q - 1) \tan\varphi \\), which belongs
/// to it and is the smaller one;
/// \\( \zeta_c = \zeta_q - (1 - \zeta_q)/(N_c \tan\varphi) \\) (7-46).
/// Without friction \\( \zeta_c = 1 - 2\omega/(\pi + 2) \\),
/// \\( N_\gamma = -2 \sin\omega \\) (7-47 to 7-49).
pub fn under_a_base(slope: f64, friction_angle: f64, n: [f64; 3]) -> [f64; 3] {
    let ([nc, nq, ng], tan) = (n, friction_angle.tan());
    if slope <= 0.0 {
        return [1.0, 1.0, ng];
    }
    if tan < 1e-9 {
        return [1.0 - 2.0 * slope / (PI + 2.0), 1.0, -2.0 * slope.sin()];
    }
    let vesic = (1.0 - slope.tan()).max(0.0).powi(2);
    let hansen = (1.0 - 0.5 * slope.tan()).max(0.0).powi(5);
    let q = vesic.min(hansen);
    [
        (q - (1.0 - q) / (nc * tan)).max(0.0),
        q,
        (vesic * ng).min(hansen * 1.5 * (nq - 1.0) * tan),
    ]
}

/// What is not calculated of a slope, and what whoever builds on it has to
/// see to.
pub(crate) fn not_calculated(sites: &[Site], given: &GroundProfile) -> Vec<String> {
    let steepest = (sites.iter())
        .filter(|s| s.falls().is_some())
        .max_by(|a, b| {
            let of = |s: &Site| s.falls().map_or(0.0, |f| f.angle);
            of(a).total_cmp(&of(b))
        });
    let mut out = Vec::new();
    if sites.iter().any(Site::slope_not_given) {
        out.push(
            "NOT ON THE SAFE SIDE: the slope is not given, and the ground is taken as level; \
             ground falling away beside the foundation carries and holds less, and a steep slope \
             can slide as a whole; safe once the slope is given, 0 deg where the ground is level"
                .to_owned(),
        );
    }
    let (Some(site), Some(falls)) = (steepest, steepest.and_then(Site::falls)) else {
        return out;
    };
    let degrees = falls.angle.to_degrees();
    if given.slope.is_none() {
        out.push(format!(
            "NOT ON THE SAFE SIDE: the slope, up to {degrees:.1}°, is the one straight between \
             the boreholes; the ground can be steeper beside a foot; safe with the steepest slope \
             at the feet given (`slope`)"
        ));
    }
    let half = (site.under_base().ok())
        .and_then(|u| u.friction_angle)
        .is_some_and(|a| falls.angle > a / 2.0);
    out.push(format!(
        "NOT ON THE SAFE SIDE: the slope as a whole is not calculated: ground that slopes by \
         {degrees:.1}° can slide with the foundation in it, wet or cut at its foot sooner{}. Have a \
         geotechnical engineer show that the slope stands with the foundation's loads on it, in \
         the wettest season too; safe once that is shown",
        if half {
            "; this one is steeper than half the ground's friction angle, where the source of the \
             bearing capacity asks for that proof itself"
        } else {
            ""
        }
    ));
    if site.pad() && site.falls_beside().is_some() {
        out.push(
            "NOT ON THE SAFE SIDE: how far a footing settles, rises and tilts is calculated as on \
             level ground, no source read has it for a slope; the ground downhill gives more; safe \
             where the footing stands far from the edge of level ground, or with the movements \
             measured"
                .to_owned(),
        );
    }
    if !site.embedded && falls.level.is_none() {
        let push = site.pushes_from_uphill(falls).map_or(String::new(), |p| {
            format!(
                ", here about {:.0} kN, the weight of the ground in its place times K_0 tan θ \
                 (own estimate)",
                p / 1e3
            )
        });
        out.push(format!(
            "NOT ON THE SAFE SIDE: the ground uphill stands higher and pushes the foundation \
             downhill all the time{push}; that push is not in the loads; safe once it is added to \
             them, or with drained level ground round the foundation"
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, abs: f64) {
        assert!((a - b).abs() <= abs, "{a} is not {b}");
    }

    fn on(degrees: f64) -> Falls {
        Falls {
            angle: degrees.to_radians(),
            level: None,
        }
    }

    fn at_the_edge(degrees: f64) -> Falls {
        Falls {
            level: Some(0.0),
            ..on(degrees)
        }
    }

    /// The wedge by trial: of the ground above a plane through the foot of an
    /// upright side 1 m high, the surface falling away from it, γ 1 N/m³,
    /// cohesion `c`, the side holding it up with the friction φ. The largest
    /// push of all planes, its upright part.
    fn by_trial(slope: f64, phi: f64, c: f64) -> f64 {
        (1..9000)
            .map(|k| (f64::from(k) * 0.01).to_radians())
            .filter(|a| *a > phi)
            .map(|a| {
                // Where the plane meets the surface.
                let out = 1.0 / (a.tan() + slope.tan());
                let (weight, long) = (0.5 * out, out / a.cos());
                (weight * (a - phi).sin() - c * long * phi.cos()) / (a - 2.0 * phi).cos()
            })
            .fold(0.0, f64::max)
            * phi.sin()
    }

    #[test]
    fn the_least_that_rubs_on_a_side_by_trial_wedges() {
        // By hand: φ 30°, level: 0.866 · 0.5 / (1 + √0.5)² = 0.1486.
        near(rubs(0.0, 30f64.to_radians()), 0.1486, 1e-4);
        for phi in [15f64, 25.0, 30.0, 40.0].map(f64::to_radians) {
            let mut before = f64::INFINITY;
            for share in [0.0, 0.1, 0.4, 0.8, 0.99] {
                let slope = share * phi;
                let least = rubs(slope, phi);
                near(0.5 * least, by_trial(slope, phi, 0.0), 1e-5);
                // Steeper never more, and less than what counts on level
                // ground.
                assert!(least < before && least < crate::uplift::active(phi));
                before = least;
                // Cohesion takes no more off than is counted.
                for c in [0.02, 0.1] {
                    let off = cohesion_takes(c, phi);
                    assert!(by_trial(slope, phi, c) >= 0.5 * least - off - 1e-9);
                }
            }
            near(rubs(phi, phi), 0.0, 0.0);
        }
    }

    /// EM 1110-1-1905, pages 4-27 and 4-28: φ 26°, a slope of 15°: Hansen
    /// 0.487, Vesić 0.536.
    #[test]
    fn the_manuals_example_under_a_base() {
        let (slope, phi) = (15f64.to_radians(), 26f64.to_radians());
        near((1.0 - 0.5 * slope.tan()).powi(5), 0.487, 5e-4);
        near((1.0 - slope.tan()).powi(2), 0.536, 5e-4);
        let [c, q, _] = under_a_base(slope, phi, [22.25, 11.85, 12.54]);
        near(q, 0.487, 5e-4);
        // 0.487 − 0.513 / (22.25 · 0.4877)
        near(c, 0.4397, 5e-4);
        // Steeper than 29.9° Vesić's is the lower one.
        let [_, q, _] = under_a_base(30f64.to_radians(), 35f64.to_radians(), [46.1, 33.3, 48.0]);
        near(q, 0.1786, 1e-4);
        // Level: as without.
        assert_eq!(under_a_base(0.0, phi, [1.0, 2.0, 3.0]), [1.0, 1.0, 3.0]);
    }

    /// Without friction at 30°: 1 − 30/147.3 as the manual writes it.
    #[test]
    fn clay_under_a_base() {
        let [c, q, g] = under_a_base(30f64.to_radians(), 0.0, [5.142, 1.0, 0.0]);
        near(c, 1.0 - 30.0 / 147.3, 1e-4);
        assert_eq!(q, 1.0);
        near(g, -1.0, 1e-12);
    }

    /// Meyerhof's chart for a base on the surface of a slope (GEC 6, figure
    /// 5-7 c; read off, about 10 %): φ 40°, 20°: 30, 30°: 14.
    #[test]
    fn a_base_on_the_surface_against_meyerhofs_chart() {
        let phi = 40f64.to_radians();
        let n = crate::bearing::Ground {
            weight: 0.0,
            stress: 0.0,
            cohesion: 0.0,
            friction_angle: phi,
            slope: 0.0,
        }
        .factors();
        for (slope, chart) in [(20f64, 30.0), (30.0, 14.0)] {
            let [_, _, g] = under_a_base(slope.to_radians(), phi, n);
            assert!(g < 1.1 * chart && g > 0.8 * chart, "{slope}: {g}, {chart}");
        }
    }

    /// Reese's share by hand: φ 40°, 26.57°: tan β 2.1445, K_p 4.599,
    /// K_a(θ) 0.2849, K_a(0) 0.2174:
    /// (4.599/2.0722 − 0.2849)/(4.599 − 0.2174) = 0.4415.
    #[test]
    fn reeses_wedge_by_hand() {
        near(reese(0.5f64.atan(), 40f64.to_radians()), 0.4415, 5e-4);
        near(reese(0.0, 40f64.to_radians()), 1.0, 1e-12);
    }

    /// No share above a measured one: the full-scale tests at 1 in 2, piles
    /// 0.3 m wide, whole loads 0.55 on the slope and 0.70 at its edge; the
    /// centrifuge of Terashi at the edge in dense sand.
    #[test]
    fn below_what_was_measured() {
        let phi = 40f64.to_radians();
        let slope = 0.5f64.atan().to_degrees();
        near(on(slope).sand(0.3, phi).unwrap(), 0.3, 1e-9);
        assert!(at_the_edge(slope).sand(0.3, phi).unwrap() < 0.5);
        near(on(slope).clay(0.3).unwrap(), 0.5, 1e-9);
        for (degrees, measured) in [(33.69, 0.44), (26.5, 0.63), (18.4, 0.64)] {
            let s = at_the_edge(degrees).sand(0.3, phi).unwrap();
            assert!(s < measured, "{degrees}: {s}, measured {measured}");
        }
    }

    #[test]
    fn where_the_sources_end() {
        let phi = 40f64.to_radians();
        assert!(on(34.0).sand(1.0, phi).unwrap_err().contains("33.7°"));
        assert!(on(27.0).clay(1.0).unwrap_err().contains("26.6°"));
        assert!(on(30.0).sand(1.0, 30f64.to_radians()).is_err());
        assert!(on(45.0).under(1.0, 0.0).is_err());
        assert!(on(35.0).under(1.0, 34f64.to_radians()).is_err());
        // Far from the edge: level, however steep it is there.
        let far = |level| Falls {
            level: Some(level),
            ..on(60.0)
        };
        assert_eq!(far(20.0).sand(1.0, phi), Ok(1.0));
        assert!(far(19.9).sand(1.0, phi).is_err());
        // φ 40°: tan 65° · e^(π/2 · 0.8391) = 8.01 widths; φ 0: 6.
        assert_eq!(far(8.1).under(1.0, phi), Ok(0.0));
        assert!(far(7.9).under(1.0, phi).is_err());
        assert_eq!(far(6.0).under(1.0, 0.0), Ok(0.0));
    }

    #[test]
    fn steeper_never_gives_more() {
        for phi in [20.0f64, 30.0, 40.0] {
            let of = |d: f64| on(d).sand(1.0, phi.to_radians()).unwrap_or(0.0);
            let mut before = 1.0 + 1e-12;
            for k in 0..=80 {
                let now = of(0.5 * f64::from(k));
                assert!(now <= before, "{phi}, {k}");
                before = now;
            }
        }
    }

    #[test]
    fn clay_pulled_as_measured() {
        near(on(30.0).clay_pulled(1.0), 0.875, 1e-12);
        near(on(45.0).clay_pulled(1.0), 0.875 - 15.0 / 95.0, 1e-9);
        assert_eq!(on(46.0).clay_pulled(1.0), 0.0);
    }
}
