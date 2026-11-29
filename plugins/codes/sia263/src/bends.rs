// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A bent plate's bend** (the interface's `joint-check-bends`, 2026-11-19,
//! the decision of that day): the plate's section along its bend
//! line — width w the bend's length, depth t the plate's thickness — under
//! what OpenOHL works out per case: the force N across the bend, the shear
//! V along it, the moment M about the bend line and M_in in the plate's
//! plane.
//!
//! - **The check**: SIA 263:2013, 4.3.5.4, formula (6) — the comparison
//!   stress of a plane state of stress no larger than f_y / γ_M1 anywhere
//!   in the section: σ² + 3 τ² ≤ (f_y / γ_M1)² (σ_y = 0 across the
//!   section), with the stresses distributed **elastically** (5.2.1, the
//!   EE method; 5.2.6: N/N_Rd + M/M_el,Rd + M_in/M_el,Rd): σ = N/A + M/W +
//!   M_in/W_in, W = w t²/6, W_in = t w²/6, τ = V/A taken at the same point
//!   — on the safe side: the plastic resistance a solid plate of class 1
//!   could have (5.1.3, W_pl) is not relied on in a cold-bent zone, and the
//!   peak normal stress and the shear are taken together. In compression
//!   the same (the bend is short across its section; the flats' own strut
//!   checks take their buckling). γ_M1 4.1.3 (or the parameter file's).
//! - **The inside radius**: SIA 263 5.7.1.2, Table 14 — where a weld is
//!   made within 5 t of a cold bend, the inside radius at least 1 t (t ≤
//!   3 mm), 1.5 t (3 < t ≤ 6), 2 t (6 < t ≤ 12), 3 t (12 < t ≤ 24), 10 t
//!   (t > 24). A weld on the bent plate (where, not known: it may be within
//!   the zone) with a smaller radius: NOT ON THE SAFE SIDE, said; without a
//!   weld the table does not apply (said where the radius is below it).

//!
//! **The lap's eccentricity** (the interface's `joint-check-bends-eccentric`,
//! 2026-11-29, roadmap O44 L34, decision 21): the part M_e of M that is the
//! force across the bend of the single angles bolted by one leg onto the
//! flat times their lines' distance out of the plate.
//!
//! - *What SIA 263:2013 says*: the bending from a connection's
//!   eccentricity is taken in the bar's own check (5.4.1.2; a single angle
//!   placed eccentrically buckles about its minor axis with L_K = 0.9 L,
//!   5.4.1.6); a single angle bolted by one row has its connection's
//!   resistance limited for the eccentricity (6.2.4.4, 6.2.4.5; several
//!   rows: 6.2.4.6 asks for particular attention); for an angle joined by
//!   one leg to another part the eccentricity is taken either in the
//!   angle's section or in the other part (6.3.5.2, in the welds' chapter).
//!   A section's plastic resistance may be used with internal forces worked
//!   out elastically (4.3.4.1; 5.1.3 for bending).
//! - *What the program adds* (its own engineering rule): the eccentricity
//!   is taken **in the angle** — the member's check has it (5.4.1.2 in
//!   compression, 6.2.4.4 in tension) —, and the plate keeps of it only
//!   what it attracts: where the bend passes formula (6) with the whole
//!   M_e on its elastic section, the row is as before; where it does not,
//!   the bend is taken as **yielding under the eccentricity**, the plate
//!   taking at most what its section has left — never more than its
//!   plastic moment w t² f_y / (4 γ_M1) — and the member the rest: the row
//!   shows a usage of 1 (at yield), or the usage of the equilibrium parts
//!   alone (N, V, M − M_e, M_in by formula (6), elastic) where that is
//!   larger. A bend failing by its equilibrium parts fails as before.
//! - *Conservative*: the equilibrium parts keep the elastic stresses (no
//!   plastic resistance relied on in the cold-bent zone) at one point.
//! - *NOT ON THE SAFE SIDE*, said on every row that yields ([`YIELDS`]).

use crate::params::gamma_m1;

/// Said (not on the safe side) of a bend that yields under the lap's
/// eccentricity: what is left out, why it can be unsafe, what makes it
/// safe.
pub const YIELDS: &str = "the bend yields under the eccentricity of the angle(s) bolted by one \
     leg onto it: the plate is taken as yielding there and the member as carrying the rest of \
     that moment (its own check: SIA 263 5.4.1.2, 6.2.4.4). Left out: how often the load comes \
     back (fatigue, 4.7, is not checked) and the cold-bent zone's ductility — a bend that \
     yields again and again can crack though each case passes. Safe with a plate thick enough \
     that the bend stays below f_y/γ_M1 with the whole eccentricity under the loads that recur, \
     with the end bolted directly onto the flange or between two plates, or with the bend \
     checked by hand for repeated loads";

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

/// SIA 263:2013, 5.7.1.2, Table 14: the least inside radius of a cold
/// bend with a weld within 5 t of it, as a multiple of the thickness `t`
/// (m).
pub fn least_radius_welded(t: f64) -> f64 {
    let mm = t * 1000.0;
    if mm <= 3.0 {
        1.0
    } else if mm <= 6.0 {
        1.5
    } else if mm <= 12.0 {
        2.0
    } else if mm <= 24.0 {
        3.0
    } else {
        10.0
    }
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
    let mut out = BendResult::default();
    let (w, t) = (b.width, b.thickness);
    let k = least_radius_welded(t);
    if b.inner_radius < k * t - 1e-6 {
        let words = format!(
            "inside radius {:.0} mm ({:.1} t) below the {k} t SIA 263 5.7.1.2, Table 14 asks \
             where a weld is made within 5 t of the bend",
            b.inner_radius * 1000.0,
            b.inner_radius / t.max(1e-12)
        );
        if b.welded {
            out.not_safe.push(format!(
                "{words}: the bent plate has a weld (where, not known)"
            ));
        } else {
            out.notes.push(format!(
                "{words} (no weld on the bent plate: it does not apply)"
            ));
        }
    }
    let Some(fy) = b.fy else {
        out.not_safe
            .push("the bend's bending not checked (no yield strength)".into());
        out.usages = vec![None; strengths.len()];
        return out;
    };
    if w <= 0.0 || t <= 0.0 {
        out.not_safe
            .push("the bend's bending not checked (its section not known)".into());
        out.usages = vec![None; strengths.len()];
        return out;
    }
    let a = w * t;
    let wel = w * t * t / 6.0;
    let wel_in = t * w * w / 6.0;
    let fd = fy / gamma_m1();
    let mut worst: Option<f64> = None;
    for (n, strength) in strengths.iter().enumerate() {
        let Some(l) = loads.get(n) else {
            out.usages.push(None);
            continue;
        };
        let sigma = l.axial.abs() / a + l.moment.abs() / wel + l.moment_in_plane.abs() / wel_in;
        let tau = l.shear.abs() / a;
        let eq = (sigma * sigma + 3.0 * tau * tau).sqrt();
        let r = fd * strength;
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
            let sigma_eq = l.axial.abs() / a + m_eq / wel + l.moment_in_plane.abs() / wel_in;
            let eq_eq = (sigma_eq * sigma_eq + 3.0 * tau * tau).sqrt();
            let u_eq = eq_eq / r;
            let m_pl = w * t * t * r / 4.0;
            let shown = u_eq.max(1.0);
            let words = format!(
                "the bend of {} ({:.0} × {:.0} mm): N {:.1} kN, M {:.2} kN m — of it {:.2} kN m \
                 the eccentricity of the angle(s) bolted by one leg —, M in its plane {:.2} kN m, \
                 V {:.1} kN: with the whole eccentricity √(σ² + 3τ²) {:.0} MPa, above f_y/γ_M1 \
                 {:.0} MPa — the bend yields under it: the plate takes at most what its section \
                 has left (its plastic moment w t² f_y/(4 γ_M1) {:.2} kN m; the eccentricity \
                 {:.1} times it), the member the rest (SIA 263:2013 5.4.1.2, 6.2.4.4: the \
                 eccentricity in the bar's own check; 6.3.5.2; the program's rule for the \
                 plate). Without it: σ = N/A + M/W_el + M_in/W_el,in {:.0} MPa, τ = V/A {:.0} \
                 MPa, √(σ² + 3τ²) {:.0} MPa, {:.0} % of f_y/γ_M1 (4.3.5.4, formula (6), elastic: \
                 5.2.1, 5.2.6; γ_M1 {}) — shown: {:.0} %{}",
                b.part,
                w * 1000.0,
                t * 1000.0,
                l.axial / 1000.0,
                l.moment / 1000.0,
                m_e / 1000.0,
                l.moment_in_plane / 1000.0,
                l.shear / 1000.0,
                eq / 1e6,
                fd / 1e6,
                m_pl / 1000.0,
                m_e / m_pl,
                sigma_eq / 1e6,
                tau / 1e6,
                eq_eq / 1e6,
                u_eq * 100.0,
                gamma_m1(),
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
            "the bend of {} ({:.0} × {:.0} mm): N {:.1} kN, M {:.2} kN m, M in its plane {:.2} kN m, \
             V {:.1} kN — σ = N/A + M/W_el + M_in/W_el,in {:.0} MPa, τ = V/A {:.0} MPa, √(σ² + 3τ²) \
             {:.0} MPa of f_y/γ_M1 {:.0} MPa (SIA 263:2013 4.3.5.4, formula (6), elastic: 5.2.1, \
             5.2.6; γ_M1 {})",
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
            fd / 1e6,
            gamma_m1()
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

    /// Decision 21, by hand, γ_M1 = 1.05: 50 × 6 mm, f_y 355 MPa, f_y/γ_M1
    /// = 338.10 MPa: A = 300 mm², W_el = 300 mm³, W_el,in = 2 500 mm³, the
    /// plate's plastic moment 50 × 6² × 338.10/4 = 152 143 N mm = 0.152
    /// kN m. (a) N 20 kN, M 0.45 kN m of which 0.40 the eccentricity, M_in
    /// 0.2 kN m: with all of it 1 646.7 MPa (4.87 f_y/γ_M1): the bend
    /// yields; the equilibrium parts 66.7 + 166.7 + 80 = 313.3 MPa, 92.67 %
    /// — shown 100 % (at yield), said not on the safe side. (b) N 30 kN, M
    /// 0.65 (0.60 the eccentricity), M_in 0.3 kN m: 386.7 MPa, 114.37 %:
    /// fails by the equilibrium parts. (c) Within yield (N 5 kN, M 0.05
    /// kN m all the eccentricity): 183.3 MPa, 54.23 %, as before.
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
        let fd = 355.0 / 1.05;
        assert_eq!(u[0], 1.0, "{u:?}");
        assert!(
            (u[1] - (100.0 + 500.0 / 3.0 + 120.0) / fd).abs() < 1e-9,
            "{u:?}"
        );
        assert!(
            (u[2] - (50.0 / 3.0 + 500.0 / 3.0) / fd).abs() < 1e-9,
            "{u:?}"
        );
        let w0 = &r.usages[0].as_ref().unwrap().1;
        assert!(
            w0.contains("the bend yields") && w0.contains("93 % of f_y"),
            "{w0}"
        );
        assert!(w0.contains("0.15 kN m") && w0.contains("5.4.1.2"), "{w0}");
        assert!(w0.ends_with("(at yield)"), "{w0}");
        assert_eq!(r.not_safe, [YIELDS]);
        let plain = check_bend(&b, &loads, &[1.0, 1.0, 1.0]);
        assert_eq!(
            check_bend_eccentric(&b, &loads, &[], &[1.0, 1.0, 1.0]),
            plain
        );
        assert!(plain.not_safe.is_empty());
        let p0 = plain.usages[0].as_ref().unwrap().0;
        assert!(
            (p0 - (200.0 / 3.0 + 1500.0 + 80.0) / fd).abs() < 1e-9,
            "{p0}"
        );
    }

    /// By hand, γ_M1 = 1.05 (4.1.3): 200 × 10 mm, f_y 355 MPa, f_y/γ_M1 =
    /// 338.10 MPa. N 100 kN with M 0.5 kN m: 50 + 150 = 200 MPa, 59.15 %;
    /// V 100 kN alone: √3 × 50 = 86.60 MPa, 25.61 %.
    #[test]
    fn a_bend_by_hand() {
        let l = |axial, shear, moment| BendLoad {
            axial,
            shear,
            moment,
            moment_in_plane: 0.0,
        };
        let r = check_bend(
            &bend(),
            &[l(100e3, 0.0, 500.0), l(0.0, 100e3, 0.0)],
            &[1.0, 1.0],
        );
        let u: Vec<f64> = r.usages.iter().map(|x| x.as_ref().unwrap().0).collect();
        let fd = 355.0 / 1.05;
        assert!((u[0] - 200.0 / fd).abs() < 1e-9, "{u:?}");
        assert!((u[1] - 3f64.sqrt() * 50.0 / fd).abs() < 1e-9, "{u:?}");
        assert!(r.governs.contains("4.3.5.4"), "{}", r.governs);
        assert!(r.not_safe.is_empty() && r.notes.is_empty(), "{r:?}");
    }

    /// Table 14 (5.7.1.2): a 10 mm plate bent to 15 mm (1.5 t) is below
    /// the 2 t asked with a weld within 5 t: said not on the safe side
    /// where the plate has a weld, a note without one; 30 mm needs 10 t.
    #[test]
    fn table_14_radius() {
        assert_eq!(least_radius_welded(0.003), 1.0);
        assert_eq!(least_radius_welded(0.006), 1.5);
        assert_eq!(least_radius_welded(0.010), 2.0);
        assert_eq!(least_radius_welded(0.020), 3.0);
        assert_eq!(least_radius_welded(0.030), 10.0);
        let tight = Bend {
            inner_radius: 0.015,
            ..bend()
        };
        let r = check_bend(&tight, &[], &[]);
        assert!(r.not_safe.is_empty() && r.notes.len() == 1, "{r:?}");
        let r = check_bend(
            &Bend {
                welded: true,
                ..tight
            },
            &[],
            &[],
        );
        assert!(r.not_safe.iter().any(|w| w.contains("Table 14")), "{r:?}");
    }
}
