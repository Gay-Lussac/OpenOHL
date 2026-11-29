// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A bent plate's bend** (the interface's `joint-check-bends`, 2026-11-19,
//! the decision of that day): the plate's section along its bend
//! line — width w the bend's length, depth t the plate's thickness — under
//! what OpenOHL works out per case: the force P across the bend, the shear
//! V along it, the moment M about the bend line and M_in in the plate's
//! plane.
//!
//! - **Axial force and bending**: ASCE 10-97 3.13, Eq. 3.13-1, P/P_a +
//!   M/M_a + M_in/M_a,in ≤ 1, with P_a = F_y A on the gross section (3.10.1:
//!   no hole at the bend; in compression too — the bend is short across
//!   its section, the flats' own strut checks take their buckling) and the
//!   allowable moments F_y S of the gross section (3.14.1; 3.14.2 and
//!   3.14.3: F_b = F_y, a plate bent about either axis being laterally
//!   supported), S = w t²/6 and t w²/6 — the stresses at the extreme fibre
//!   added: the worst corner of the section.
//! - **With the shear along the bend**: the standard gives no rule for a
//!   plate's shear with its bending; the yield criterion of von Mises
//!   (1913), √(σ² + 3 τ²) ≤ F_y, σ the normal stress of Eq. 3.13-1 at the
//!   extreme fibre and τ = V/A taken there too (its average over the
//!   section, its largest of a thin plate in its own plane) — on the safe
//!   side: the peak normal stress and the shear at one point. It is Eq.
//!   3.13-1 itself where V = 0.
//!
//! The standard gives no least inside radius for a bent connection plate:
//! the radius is the fabricator's (said).
//!
//! **The lap's eccentricity** (the interface's `joint-check-bends-eccentric`,
//! 2026-11-29, roadmap O44 L34, decision 21): the part M_e of M that is the
//! force across the bend of the single angles bolted by one leg onto the
//! flat times their lines' distance out of the plate.
//!
//! - *What ASCE 10-97 says*: the eccentricity of load on an angle bolted by
//!   one leg is provided for in the member's own design — in compression by
//!   the effective slenderness of 3.7.4.2 (Eqs. 3.7-6, 3.7-7: normal framing
//!   eccentricity at one or both ends; 3.12's first sentence), in tension
//!   by 3.10.2's 0.9 F_y on the net area (3.10.3; 3.13's first sentence).
//!   It gives no rule for a connection plate's bending and no plastic
//!   section capacity (3.14.1: allowable moments on the elastic section
//!   modulus).
//! - *What the program adds* (its own engineering rule, from mechanics, not
//!   the standard's): where the bend passes Eq. 3.13-1 with the whole M_e on
//!   its elastic section, the row is as before. Where it does not, the bend
//!   is taken as **yielding under the eccentricity**: the plate takes of
//!   M_e at most what its section has left — never more than its plastic
//!   moment w t² F_y / 4 —, the member the rest, as its own check assumes;
//!   the row then shows a usage of 1 (at yield), or the usage of the
//!   equilibrium parts alone (P, V, M − M_e, M_in by Eq. 3.13-1 as above)
//!   where that is larger. A bend failing by its equilibrium parts fails as
//!   before.
//! - *Conservative*: the equilibrium parts keep the elastic section and the
//!   peak stresses at one point; M_e counts as the lap's eccentricity only
//!   for single angles whose own check takes an eccentric connection (the
//!   host's rule).
//! - *NOT ON THE SAFE SIDE*, said on every row that yields: what is left
//!   out, why it can be unsafe and what makes it safe ([`YIELDS`]).

/// Said (not on the safe side) of a bend that yields under the lap's
/// eccentricity: what is left out, why it can be unsafe, what makes it
/// safe.
pub const YIELDS: &str = "the bend yields under the eccentricity of the angle(s) bolted by one \
     leg onto it: the plate is taken as yielding there and the member as carrying the rest of \
     that moment (its own check: ASCE 10-97 3.7.4.2, 3.10.2). Left out: how often the load \
     comes back and the cold-bent zone's ductility — a bend that yields again and again can \
     crack though each case passes — and a member's eccentricity beyond the normal framing \
     eccentricity its curves take. Safe with a plate thick enough that the bend stays below \
     yield with the whole eccentricity under the loads that recur, with the end bolted directly \
     onto the flange or between two plates, or with the bend checked by hand for repeated loads";

/// One bend as the interface gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Bend {
    /// The two flats, in words.
    pub part: String,
    /// Thickness, m.
    pub thickness: f64,
    /// Yield strength, Pa.
    pub fy: Option<f64>,
    /// The bend's length (the section's width), m.
    pub width: f64,
    /// Its inside radius, m.
    pub inner_radius: f64,
    /// A weld on either flat.
    pub welded: bool,
}

/// What acts on the section in one case: across (N, tension +), along
/// (N), about the bend line (N m), in the plate's plane (N m).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BendLoad {
    pub axial: f64,
    pub shear: f64,
    pub moment: f64,
    pub moment_in_plane: f64,
}

/// A bend's result: per case its usage and check, what governs, notes,
/// what is not on the safe side.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BendResult {
    pub usages: Vec<Option<(f64, String)>>,
    pub governs: String,
    pub notes: Vec<String>,
    pub not_safe: Vec<String>,
}

/// The bend `b` in every case (`strengths`: each case's strength factor),
/// the whole moment about the bend line on its elastic section.
pub fn check_bend(b: &Bend, loads: &[BendLoad], strengths: &[f64]) -> BendResult {
    check_bend_eccentric(b, loads, &[], strengths)
}

/// [`check_bend`] with, per case, the part of the moment about the bend
/// line that is the lap's eccentricity (`eccentric`, N m; a case beyond the
/// list: none) — the [module](self)'s rule for it.
pub fn check_bend_eccentric(
    b: &Bend,
    loads: &[BendLoad],
    eccentric: &[f64],
    strengths: &[f64],
) -> BendResult {
    let mut out = BendResult {
        notes: vec![format!(
            "inside radius {:.0} mm ({:.1} t): ASCE 10-97 gives no least bend radius for a \
             connection plate (the fabricator's)",
            b.inner_radius * 1000.0,
            b.inner_radius / b.thickness.max(1e-12)
        )],
        ..BendResult::default()
    };
    let Some(fy) = b.fy else {
        out.not_safe
            .push("the bend's bending not checked (no yield strength)".into());
        out.usages = vec![None; strengths.len()];
        return out;
    };
    let (w, t) = (b.width, b.thickness);
    if w <= 0.0 || t <= 0.0 {
        out.not_safe
            .push("the bend's bending not checked (its section not known)".into());
        out.usages = vec![None; strengths.len()];
        return out;
    }
    let a = w * t;
    let s = w * t * t / 6.0;
    let s_in = t * w * w / 6.0;
    let mut worst: Option<f64> = None;
    for (n, strength) in strengths.iter().enumerate() {
        let Some(l) = loads.get(n) else {
            out.usages.push(None);
            continue;
        };
        let sigma = l.axial.abs() / a + l.moment.abs() / s + l.moment_in_plane.abs() / s_in;
        let tau = l.shear.abs() / a;
        let eq = (sigma * sigma + 3.0 * tau * tau).sqrt();
        let r = fy * strength;
        let u = if r > 0.0 { eq / r } else { f64::INFINITY };
        // The lap's eccentricity (decision 21): within the section's yield
        // it stays on the plate (the row as before); beyond, the bend
        // yields, the member takes the rest, and the equilibrium parts
        // alone decide.
        let m_e = eccentric
            .get(n)
            .map_or(0.0, |m| m.abs().min(l.moment.abs()));
        if m_e > 0.0 && u > 1.0 && r > 0.0 {
            let m_eq = l.moment.abs() - m_e;
            let sigma_eq = l.axial.abs() / a + m_eq / s + l.moment_in_plane.abs() / s_in;
            let eq_eq = (sigma_eq * sigma_eq + 3.0 * tau * tau).sqrt();
            let u_eq = eq_eq / r;
            let m_pl = w * t * t * r / 4.0;
            let shown = u_eq.max(1.0);
            let words = format!(
                "the bend of {} ({:.0} × {:.0} mm): P {:.1} kN, M {:.2} kN m — of it {:.2} kN m \
                 the eccentricity of the angle(s) bolted by one leg —, M in its plane {:.2} kN m, \
                 V {:.1} kN: with the whole eccentricity √(σ² + 3τ²) {:.0} MPa, above F_y {:.0} \
                 MPa — the bend yields under it: the plate takes at most what its section has \
                 left (its plastic moment w t² F_y/4 {:.2} kN m; the eccentricity {:.1} times \
                 it), the member the rest (ASCE 10-97 3.7.4.2, 3.10.2: the eccentric connection \
                 in the member's own design; the program's rule for the plate). Without it: σ = \
                 P/A + M/S + M_in/S_in {:.0} MPa, τ = V/A {:.0} MPa, √(σ² + 3τ²) {:.0} MPa, {:.0} \
                 % of F_y (ASCE 10-97 3.13-1 with 3.10.1 and 3.14.1–3.14.3, the gross elastic \
                 section; the shear by von Mises' criterion) — shown: {:.0} %{}",
                b.part,
                w * 1000.0,
                t * 1000.0,
                l.axial / 1000.0,
                l.moment / 1000.0,
                m_e / 1000.0,
                l.moment_in_plane / 1000.0,
                l.shear / 1000.0,
                eq / 1e6,
                fy / 1e6,
                m_pl / 1000.0,
                m_e / m_pl,
                sigma_eq / 1e6,
                tau / 1e6,
                eq_eq / 1e6,
                u_eq * 100.0,
                shown * 100.0,
                if u_eq > 1.0 { "" } else { " (at yield)" }
            );
            if !out.not_safe.iter().any(|x| x == YIELDS) {
                out.not_safe.push(YIELDS.into());
            }
            if worst.is_none_or(|x| crate::check::usage_order(shown, x).is_gt()) {
                worst = Some(shown);
                out.governs = words.clone();
            }
            out.usages.push(Some((shown, words)));
            continue;
        }
        let words = format!(
            "the bend of {} ({:.0} × {:.0} mm): P {:.1} kN, M {:.2} kN m, M in its plane {:.2} kN m, \
             V {:.1} kN — σ = P/A + M/S + M_in/S_in {:.0} MPa, τ = V/A {:.0} MPa, √(σ² + 3τ²) \
             {:.0} MPa of F_y {:.0} MPa (ASCE 10-97 3.13-1 with 3.10.1 and 3.14.1–3.14.3, the \
             gross elastic section; the shear by von Mises' criterion, no rule in the standard)",
            b.part,
            w * 1000.0,
            t * 1000.0,
            l.axial / 1000.0,
            l.moment / 1000.0,
            l.moment_in_plane / 1000.0,
            l.shear / 1000.0,
            sigma / 1e6,
            tau / 1e6,
            eq / 1e6,
            fy / 1e6
        );
        if worst.is_none_or(|x| crate::check::usage_order(u, x).is_gt()) {
            worst = Some(u);
            out.governs = words.clone();
        }
        out.usages.push(Some((u, words)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bend() -> Bend {
        Bend {
            part: "P2/P1".into(),
            thickness: 0.010,
            fy: Some(355e6),
            width: 0.2,
            inner_radius: 0.02,
            welded: false,
        }
    }

    /// Decision 21, by hand: 50 × 6 mm, F_y 355 MPa: A = 300 mm², S = 50 ×
    /// 6²/6 = 300 mm³, S_in = 6 × 50²/6 = 2 500 mm³, the plate's plastic
    /// moment 50 × 6² × 355/4 = 159 750 N mm = 0.160 kN m.
    /// (a) P 20 kN, M 0.45 kN m of which 0.40 the eccentricity (20 kN × 20
    /// mm), M_in 0.2 kN m. With all of it: 66.7 + 1 500 + 80 = 1 646.7 MPa,
    /// 4.64 F_y: the bend yields. The equilibrium parts: 66.7 + 50/0.3 +
    /// 80 = 313.3 MPa, 88.26 % — shown 100 % (at yield), said not on the
    /// safe side. (b) The same with P 30 kN and M_in 0.3 kN m (M 0.65, 0.60
    /// of it the eccentricity): the equilibrium parts 100 + 166.7 + 120 =
    /// 386.7 MPa, 108.92 %: fails by them, shown so. (c) A small
    /// eccentricity within yield, P 5 kN, M 0.05 kN m all of it the
    /// eccentricity: 16.7 + 166.7 = 183.3 MPa, 51.64 % — on the plate, as
    /// before, nothing said. (d) No eccentricity sent: as `check_bend`.
    #[test]
    fn the_laps_eccentricity_by_hand() {
        let b = Bend {
            part: "P2/P1".into(),
            thickness: 0.006,
            fy: Some(355e6),
            width: 0.05,
            inner_radius: 0.012,
            welded: false,
        };
        let l = |axial, moment, moment_in_plane| BendLoad {
            axial,
            shear: 0.0,
            moment,
            moment_in_plane,
        };
        let loads = [
            l(20e3, 450.0, 200.0),
            l(30e3, 650.0, 300.0),
            l(5e3, 50.0, 0.0),
        ];
        let r = check_bend_eccentric(&b, &loads, &[400.0, 600.0, 50.0], &[1.0, 1.0, 1.0]);
        let u: Vec<f64> = r.usages.iter().map(|x| x.as_ref().unwrap().0).collect();
        assert_eq!(u[0], 1.0, "{u:?}");
        assert!(
            (u[1] - (100.0 + 500.0 / 3.0 + 120.0) / 355.0).abs() < 1e-9,
            "{u:?}"
        );
        assert!(
            (u[2] - (50.0 / 3.0 + 500.0 / 3.0) / 355.0).abs() < 1e-9,
            "{u:?}"
        );
        let w0 = &r.usages[0].as_ref().unwrap().1;
        assert!(
            w0.contains("the bend yields") && w0.contains("88 % of F_y"),
            "{w0}"
        );
        assert!(w0.contains("0.16 kN m") && w0.contains("2.5 times"), "{w0}");
        assert!(w0.contains("3.7.4.2") && w0.ends_with("(at yield)"), "{w0}");
        assert_eq!(r.not_safe, [YIELDS]);
        assert!(r.governs.contains("109 % of F_y"), "{}", r.governs);
        // Within yield: nothing said.
        let r2 = check_bend_eccentric(&b, &loads[2..], &[50.0], &[1.0]);
        assert!(r2.not_safe.is_empty());
        // No eccentricity sent: the whole moment on the elastic section.
        let plain = check_bend(&b, &loads, &[1.0, 1.0, 1.0]);
        assert_eq!(
            check_bend_eccentric(&b, &loads, &[], &[1.0, 1.0, 1.0]),
            plain
        );
        let p0 = plain.usages[0].as_ref().unwrap().0;
        assert!(
            (p0 - (200.0 / 3.0 + 1500.0 + 80.0) / 355.0).abs() < 1e-9,
            "{p0}"
        );
        assert!(plain.not_safe.is_empty());
    }

    /// By hand: 200 × 10 mm, F_y 355 MPa. P 100 kN alone: 100e3/2e-3 =
    /// 50 MPa, 14.08 %. M 0.5 kN m: S = 0.2 × 0.01² / 6 = 3.333e-6 m³,
    /// 150 MPa; with P: 200 MPa, 56.34 % (Eq. 3.13-1). V 100 kN alone:
    /// τ 50 MPa, √3 × 50 = 86.6 MPa, 24.40 %. A strength factor 0.9
    /// divides it.
    #[test]
    fn a_bend_by_hand() {
        let b = bend();
        let l = |axial, shear, moment| BendLoad {
            axial,
            shear,
            moment,
            moment_in_plane: 0.0,
        };
        let r = check_bend(
            &b,
            &[
                l(100e3, 0.0, 0.0),
                l(-100e3, 0.0, 500.0),
                l(0.0, 100e3, 0.0),
                l(100e3, 0.0, 500.0),
            ],
            &[1.0, 1.0, 1.0, 0.9],
        );
        let u: Vec<f64> = r.usages.iter().map(|x| x.as_ref().unwrap().0).collect();
        assert!((u[0] - 50.0 / 355.0).abs() < 1e-12, "{u:?}");
        assert!((u[1] - 200.0 / 355.0).abs() < 1e-9, "{u:?}");
        assert!((u[2] - 3f64.sqrt() * 50.0 / 355.0).abs() < 1e-9, "{u:?}");
        assert!((u[3] - 200.0 / 355.0 / 0.9).abs() < 1e-9, "{u:?}");
        assert!(r.governs.contains("3.13-1"), "{}", r.governs);
        assert!(r.not_safe.is_empty());
        // No yield strength: not checked, said.
        let r = check_bend(&Bend { fy: None, ..bend() }, &[l(1.0, 0.0, 0.0)], &[1.0]);
        assert!(r.usages[0].is_none() && !r.not_safe.is_empty());
    }
}
