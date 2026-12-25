// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A joint's bolt groups under the members' forces together by SIA
//! 263:2013 (stage 4.5 of the joint details, 2026-11-19; built, in active
//! development, not approved yet): OpenOHL sends each physical bolt with
//! the force it carries in every case (the vector sum of every member end's
//! and plate's share, the group's moment shared out elastically) and its
//! distances to the checked plies' edges along and square to that force;
//! here each bolt is checked by the standard's rules (theory page
//! `docs/theory/joint-groups.md`):
//!
//! - bolt shear per plane, Table 16 (73), (74) or (75), on the planes sent;
//! - bearing on each ply, Table 16 (76): F_b,Rd = min(0.85 e_1/d_0, 2.4)
//!   f_u d t / γ_M2 with e_1 the distance along the bolt's force to the
//!   ply's edge (none: 2.4), replaced by p_1 − d_0/2 where the next hole
//!   along the force is nearer than e_1 + d_0/2;
//! - the end, spacing and edge distances of Table 17 along and square to
//!   the force (Figure 31: e_2 and p_2 also oblique to the force).
//!
//! Where a ply's distances are not known (where its steel stops not
//! given), e_1 is taken as the smaller of the one found and Table 17's
//! minimum (the ply may end as near the bolt as the code allows: on the
//! safe side, said), as the member check does for the leg a member bolts
//! onto.
//!
//! **The bolts in tension** (2026-11-19, `joint-check-groups-tension`):
//! OpenOHL sends each bolt's pull per case and the flanges it bends; here
//! the prying force (6.2.2.4 asks for the added tension of prying, Figure
//! 26, without a method: the T-stub model of Struik and de Back,
//! [`groups::prying`], on the safe side), the bolt's tension (Table 16, (77)), its
//! shear and tension together (6.2.2.6, (78)) and each flange's bending
//! (the model's mechanism, f_y / γ_M1).

use crate::joints::{Checked, PlateCheck};
use crate::params::{gamma_m1, gamma_m2};
use crate::sia263;
use ohl_lattice_common::groups::{
    self, Distance, NO_TENSION_CAPACITY, PryingCode, bolt_in_shear, bolt_tension, ply_distance,
    shear_with_tension,
};
pub use ohl_lattice_common::groups::{
    Bolt, BoltTension, Group, GroupResult, GroupTension, Load, Ply, Tee,
};
use ohl_lattice_common::joints::{GIVE_ULTIMATE, NO_ULTIMATE, note_once};
use ohl_lattice_common::mm;

/// The tension checks of bolt `b` pulled by `t` (N) with its shear force
/// `v` (N) by SIA 263: the prying force from its flanges ([`groups::prying`];
/// 6.2.2.4), its tension (Table 16, (77)) and its shear and tension
/// together (6.2.2.6, (78)).
pub fn tension_checks(
    b: &Bolt,
    bt: &BoltTension,
    t: f64,
    v: f64,
    reduce: &(f64, String),
) -> Checked {
    let mut out = Checked::default();
    let d = b.diameter;
    let d0 = b
        .hole
        .or_else(|| sia263::standard_hole(d))
        .unwrap_or(d + 0.003);
    let code = PryingCode {
        gamma: gamma_m1(),
        limit: format!("f_y / (4 γ_M1 {})", gamma_m1()),
    };
    let pull = groups::pull(b, bt, t, d0, &code, &mut out);
    let gross = std::f64::consts::PI * d * d / 4.0;
    // (77): F_t,Rd = 0.9 f_ub A_s / γ_M2.
    let (rt, words) = match (bt.capacity, b.ultimate) {
        (Some(c), _) => (
            0.9 * c / gamma_m2(),
            format!(
                "0.9 × the bolt's given tension capacity (its f_ub A_s) / γ_M2 {}",
                gamma_m2()
            ),
        ),
        (None, Some(fub)) => (
            0.9 * fub * 0.6 * gross / gamma_m2(),
            format!(
                "0.9 f_ub A_s / γ_M2 {}, A_s taken as 0.6 of the gross area (on the safe side)",
                gamma_m2()
            ),
        ),
        (None, None) => {
            out.not_safe.push(NO_TENSION_CAPACITY.into());
            return out;
        }
    };
    note_once(
        &mut out.notes,
        "bolts in tension: SIA 263 6.2.2.3 (loads not essentially static: preloaded high-strength \
         bolts) and 6.2.1.4 (countersunk bolts, thin nuts: 25 % less) not checked — the bolts' \
         kind and the loads' character are the engineer's"
            .into(),
    );
    out.checks.push(bolt_tension(
        t,
        &pull,
        rt,
        &format!("SIA 263 Table 16, (77): {words}"),
    ));
    let grade = crate::model::Grade::parse(&b.grade);
    if let Some((rv, _)) = sia263::bolt_shear(
        d,
        b.planes.max(1),
        b.shear_capacity,
        b.shank,
        b.threads_in,
        b.ultimate,
        grade,
    ) && rv * reduce.0 > 0.0
        && v > 0.0
    {
        let rv = rv * reduce.0;
        let words = if reduce.1.is_empty() {
            String::new()
        } else {
            format!("; F_v,Rd {}", reduce.1)
        };
        out.checks.push(shear_with_tension(
            v,
            rv,
            &pull,
            rt,
            &format!(
                "SIA 263 6.2.2.6, (78): (F_v,Ed/F_v,Rd)² + (F_t,Ed/F_t,Rd)² ≤ 1, its square root \
                 shown{words}"
            ),
        ));
    }
    out
}

/// The reductions of a group's bolts' shear resistance (O49 stage 1c,
/// 2026-11-27): per bolt the product of SIA 263 6.2.2.2's β_Lf (a long
/// joint) and 6.2.2.5's β_p (packings in its grip), with their words, and
/// what is not on the safe side.
///
/// **L_j** (6.2.2.2, the length the force is passed on over, Figure 25):
/// per bolt, the largest over the parts it carries (member ends, plates)
/// of the largest distance between two bolts of the group carrying that
/// part — at least the length along the force (the distance between two
/// bolts is never shorter than its part along the force: on the safe
/// side).
pub fn shear_reductions(g: &Group) -> (Vec<(f64, String)>, Vec<String>) {
    let mut out = Vec::with_capacity(g.bolts.len());
    let mut not_safe: Vec<String> = Vec::new();
    for (k, b) in g.bolts.iter().enumerate() {
        let d = b.diameter;
        let mut lj = 0.0f64;
        for part in &b.carries {
            for (i, x) in g.bolts.iter().enumerate() {
                if !x.carries.contains(part) {
                    continue;
                }
                for y in g.bolts.iter().skip(i + 1) {
                    if y.carries.contains(part) {
                        lj = lj.max((x.at[0] - y.at[0]).hypot(x.at[1] - y.at[1]));
                    }
                }
            }
        }
        let mut beta = 1.0;
        let mut words: Vec<String> = Vec::new();
        let bl = sia263::long_joint(lj, d);
        if bl < 1.0 {
            beta *= bl;
            words.push(format!(
                "× β_Lf {bl:.3}: a long joint, L_j {:.0} mm above 15 d {:.0} mm (SIA 263 \
                 6.2.2.2, Figure 25)",
                mm(lj),
                mm(15.0 * d)
            ));
        }
        match g.packings.as_ref().map(|p| p.get(k).copied().flatten()) {
            Some(Some(tp)) => {
                let bp = sia263::packing_factor(tp, d);
                if bp < 1.0 {
                    beta *= bp;
                    words.push(format!(
                        "× β_p {bp:.3}: packings {:.0} mm in its grip above d/3 {:.1} mm (SIA \
                         263 6.2.2.5: β_p = 9 d/(8 d + 3 t_p))",
                        mm(tp),
                        mm(d / 3.0)
                    ));
                }
            }
            Some(None) => note_once(
                &mut not_safe,
                "the packings in a bolt's grip not known: SIA 263 6.2.2.5's reduction (packings \
                 thicker than d/3 lower the bolt shear by β_p = 9 d/(8 d + 3 t_p)) not applied \
                 — give the packings"
                    .into(),
            ),
            None => {}
        }
        out.push((beta, words.join(", ")));
    }
    (out, not_safe)
}

/// The checks of bolt `b` bearing on `plies` under load `l`, its shear
/// resistance reduced by `reduce` (the factor and its words, O49 stage
/// 1c: [`shear_reductions`]).
pub fn bolt_checks(b: &Bolt, plies: &[Ply], l: &Load, reduce: &(f64, String)) -> Checked {
    let mut out = Checked::default();
    let d = b.diameter;
    let f = l.force;
    let grade = crate::model::Grade::parse(&b.grade);
    let shear = sia263::bolt_shear(
        d,
        b.planes.max(1),
        b.shear_capacity,
        b.shank,
        b.threads_in,
        b.ultimate,
        grade,
    );
    if shear.is_some() && b.shear_capacity.is_none() && !sia263::shear_factor(grade).1 {
        note_once(
            &mut out.notes,
            "bolt grade not known: the lower shear factor 0.5 (SIA 263 Table 16, (74))".into(),
        );
    }
    let shear = shear.map(|(cap, words)| {
        let words = match reduce.1.as_str() {
            "" => words,
            r => format!("{words} {r}"),
        };
        (cap * reduce.0, words)
    });
    bolt_in_shear(b, f, shear, &mut out);
    let d0 = match b.hole.or_else(|| sia263::standard_hole(d)) {
        Some(h) => {
            if b.hole.is_none() {
                note_once(&mut out.notes, "standard hole (SIA 263 Table 17)".into());
            }
            h
        }
        None => {
            note_once(&mut out.notes, "hole: the bolt + 3 mm".into());
            d + 0.003
        }
    };
    let minimums = sia263::bolt_minimums(d);
    for (i, p) in plies.iter().enumerate() {
        let t = p.thickness;
        let end = l.ends.get(i).copied().flatten();
        let side = l.sides.get(i).copied().flatten();
        let ahead = l.ahead.get(i).copied().flatten();
        // e_1: the distance to the edge along the force; not known: at
        // most Table 17's minimum (on the safe side).
        let mut e1 = end.unwrap_or(f64::INFINITY);
        let mut why = String::new();
        if !p.known && end.is_some() {
            match minimums {
                Some([e1_min, _, _]) => {
                    if e1_min < e1 {
                        e1 = e1_min;
                        why = format!(
                            ", e_1 at most Table 17's {:.0} mm (where {}'s steel stops is not \
                             given: on the safe side)",
                            mm(e1_min),
                            p.part
                        );
                    }
                }
                None => out.not_safe.push(format!(
                    "bearing on {}: where its steel stops is not given and SIA 263 Table 17 has \
                     no M{:.0} — e_1 as found, not checked whether it ends nearer",
                    p.part,
                    mm(d)
                )),
            }
        }
        if let Some(p1) = ahead
            && p1 < e1 + d0 / 2.0
        {
            e1 = p1 - d0 / 2.0;
            why = format!(", e_1 = p_1 − d_0/2 = {:.0} mm (the next hole)", mm(e1));
        }
        match p.fu {
            Some(fu) => {
                let k = (0.85 * e1 / d0).clamp(0.0, 2.4);
                out.checks.push(PlateCheck {
                    what: format!(
                        "bearing on {} (SIA 263 Table 16, (76): {}{why})",
                        p.part,
                        if e1.is_finite() {
                            format!("e_1 {:.0} mm along the force, k {:.2}", mm(e1), k)
                        } else {
                            "no edge along the force, k 2.4".to_owned()
                        }
                    ),
                    demand: f,
                    resistance: k * fu * d * t / gamma_m2(),
                    distance: false,
                });
            }
            None => out.left_out(
                &format!("bearing on {}", p.part),
                NO_ULTIMATE,
                GIVE_ULTIMATE,
            ),
        }
        if side.is_some_and(|e2| e2 < d0) {
            note_once(
                &mut out.not_safe,
                format!(
                    "(76) asks e_2 ≥ d_0 ({:.0} mm): not met in {} for a bolt — its bearing can \
                     be less than taken; set the bolt farther in",
                    mm(d0),
                    p.part
                ),
            );
        }
        match minimums {
            Some([e1_min, p1_min, e2_min]) => {
                if let Some(e) = end
                    && p.known
                {
                    out.checks.push(ply_distance(
                        Distance::End,
                        &p.part,
                        e,
                        e1_min,
                        "SIA 263 Table 17, e_1",
                    ));
                }
                if let Some(a) = ahead {
                    out.checks.push(ply_distance(
                        Distance::Spacing,
                        &p.part,
                        a,
                        p1_min,
                        "SIA 263 Table 17, p_1",
                    ));
                }
                if let Some(s) = side {
                    out.checks.push(ply_distance(
                        Distance::Edge,
                        &p.part,
                        s,
                        e2_min,
                        "SIA 263 Table 17, e_2",
                    ));
                }
            }
            None => out.left_out(
                "the bolts' distances",
                &format!("SIA 263 Table 17 has no M{:.0}", mm(d)),
                "check them by hand",
            ),
        }
    }
    out
}

/// Every bolt of `g` checked in every case (`strengths`: each case's
/// strength factor), in tension too where `tension` gives its pull: per
/// case the most loaded bolt's usage and check.
pub fn check_group(g: &Group, strengths: &[f64], tension: Option<&GroupTension>) -> GroupResult {
    let (reduce, not_safe) = shear_reductions(g);
    let said = GroupResult {
        not_safe,
        ..GroupResult::default()
    };
    let one = (1.0, String::new());
    let of = |k: usize| reduce.get(k).unwrap_or(&one);
    groups::check_group(
        g,
        strengths,
        tension,
        said,
        |k, b, l| bolt_checks(b, &g.plies, l, of(k)),
        |k, b, bt, t, v| tension_checks(b, bt, t, v, of(k)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leg(known: bool) -> Ply {
        Ply {
            part: "L1".into(),
            member: true,
            thickness: 0.008,
            fy: Some(355e6),
            fu: Some(510e6),
            redundant: false,
            known,
        }
    }

    fn m16() -> Bolt {
        Bolt {
            diameter: 0.016,
            hole: None,
            ultimate: Some(800e6),
            shear_capacity: None,
            shank: None,
            threads_in: None,
            grade: "8.8".into(),
            planes: 1,
            carries: vec!["D1".into(), "R1".into()],
            at: [0.0, 0.0],
        }
    }

    /// A bolt on the leg pushed towards its toe (invented, by hand): e_1 =
    /// 30 mm along the force, d_0 18 mm (Table 17): k = 0.85 × 30 / 18 =
    /// 1.417, F_b,Rd = 1.417 × 510 × 16 × 8 / 1.25 = 73.98 kN; pushed along
    /// the leg (no edge): k 2.4, 125.34 kN; the leg's end not known:
    /// e_1 = min(30, 25) mm → k 1.181, 61.65 kN. Bolt shear (73), 8.8:
    /// 0.6 × 800 × 0.6 × 201.06 / 1.25 = 46.32 kN per plane.
    #[test]
    fn bearing_along_the_bolts_force() {
        let l = |end: Option<f64>| Load {
            force: 40e3,
            ends: vec![end],
            sides: vec![Some(0.040)],
            ahead: vec![None],
        };
        let bearing = |c: &Checked| {
            c.checks
                .iter()
                .find(|x| x.what.starts_with("bearing"))
                .unwrap()
                .resistance
        };
        let c = bolt_checks(&m16(), &[leg(true)], &l(Some(0.030)), &(1.0, String::new()));
        let want = 0.85 * 30.0 / 18.0 * 510e6 * 0.016 * 0.008 / 1.25;
        assert!((bearing(&c) - want).abs() < 1e-6, "{}", bearing(&c));
        let c = bolt_checks(&m16(), &[leg(true)], &l(None), &(1.0, String::new()));
        assert!((bearing(&c) - 2.4 * 510e6 * 0.016 * 0.008 / 1.25).abs() < 1e-6);
        let c = bolt_checks(
            &m16(),
            &[leg(false)],
            &l(Some(0.030)),
            &(1.0, String::new()),
        );
        let want = 0.85 * 25.0 / 18.0 * 510e6 * 0.016 * 0.008 / 1.25;
        assert!((bearing(&c) - want).abs() < 1e-6);
        assert!(!c.checks.iter().any(|x| x.what.starts_with("end distance")));
        let shear = c
            .checks
            .iter()
            .find(|x| x.what.starts_with("bolt shear"))
            .unwrap();
        let area = std::f64::consts::PI * 0.016f64.powi(2) / 4.0;
        assert!((shear.resistance - 0.6 * 800e6 * 0.6 * area / 1.25).abs() < 1e-6);
    }

    /// A plate's prying without a web (2026-11-19; invented, by hand, as the
    /// ASCE 10-97 plugin's test): an M16 8.8 pulled by 20 kN through a 10 mm
    /// plate (S355), a = 40, b = 60 mm, w 50 mm: a′ = 48, b′ = 52 mm, Q = 20
    /// × 52 / 48 = 21.667 kN, B = 41.667 kN against (77)'s 69.49 kN. The
    /// plate with d₀ 18 mm (Table 17): δ = 1 − 18/50 = 0.64, δ w t² f_y /
    /// (4 γ_M1) against T b′ = 1040 N m.
    #[test]
    fn a_plates_prying_without_a_web() {
        let bt = BoltTension {
            capacity: None,
            tees: Vec::new(),
            plates: vec![Tee {
                part: "G1".into(),
                thickness: 0.010,
                fy: Some(355e6),
                edge: 0.040,
                web: 0.060,
                width: 0.050,
            }],
            unknown: Vec::new(),
        };
        let c = tension_checks(&m16(), &bt, 20e3, 0.0, &(1.0, String::new()));
        let find = |w: &str| c.checks.iter().find(|x| x.what.starts_with(w)).unwrap();
        let q = 20e3 * 0.052 / 0.048;
        let area = std::f64::consts::PI * 0.016f64.powi(2) / 4.0;
        let rt = 0.9 * 800e6 * 0.6 * area / 1.25;
        let pull = find("bolt tension");
        assert!((pull.demand - (20e3 + q)).abs() < 1e-6 && (pull.resistance - rt).abs() < 1e-6);
        let bend = find("bending of plate G1");
        let r = 0.64 * 0.050 * 0.010f64.powi(2) * 355e6 / 4.0 / gamma_m1();
        assert!((bend.resistance - r).abs() < 1e-9 && (bend.demand - 1040.0).abs() < 1e-9);
        assert!(c.not_safe.is_empty(), "{:?}", c.not_safe);
    }

    /// A bolt pulled through an angle's flange (invented, by hand; as the
    /// ASCE 10-97 plugin's test): an M16 8.8 pulled by 20 kN through a 60 ×
    /// 6 mm leg (S355), a = 30, b = 24 mm, w 32 mm: Q = 20 × 16 / (2 × 38)
    /// = 4.211 kN, together 24.211 kN. (77): 0.9 × 800 × 0.6 × 201.06 /
    /// 1.25 = 69.49 kN: 34.8 %. The flange with d_0 18 mm (Table 17): δ =
    /// 1 − 18/32 = 0.4375, (1 + δ) w t² f_y / (4 γ_M1) against T b′ = 320
    /// N m. (78) with a shear of 30 kN (46.32 kN): √(0.348² + 0.648²).
    #[test]
    fn a_bolt_in_tension_with_prying() {
        let bt = BoltTension {
            capacity: None,
            tees: vec![Tee {
                part: "L1".into(),
                thickness: 0.006,
                fy: Some(355e6),
                edge: 0.03,
                web: 0.024,
                width: 0.032,
            }],
            plates: Vec::new(),
            unknown: Vec::new(),
        };
        let c = tension_checks(&m16(), &bt, 20e3, 30e3, &(1.0, String::new()));
        let find = |w: &str| c.checks.iter().find(|x| x.what.starts_with(w)).unwrap();
        let q = 20e3 * 0.016 / (2.0 * 0.038);
        let area = std::f64::consts::PI * 0.016f64.powi(2) / 4.0;
        let rt = 0.9 * 800e6 * 0.6 * area / 1.25;
        let pull = find("bolt tension");
        assert!((pull.demand - (20e3 + q)).abs() < 1e-6 && (pull.resistance - rt).abs() < 1e-6);
        assert!(pull.what.contains("(77)"), "{}", pull.what);
        let flange = find("bending of L1");
        let mp =
            (1.0 + (1.0 - 0.018 / 0.032)) * 0.032 * 0.006f64.powi(2) * 355e6 / 4.0 / gamma_m1();
        assert!((flange.resistance - mp).abs() < 1e-9 && (flange.demand - 320.0).abs() < 1e-9);
        let rv = 0.6 * 800e6 * 0.6 * area / 1.25;
        let both = find("bolt shear and tension");
        let want = (((20e3 + q) / rt).powi(2) + (30e3 / rv).powi(2)).sqrt();
        assert!((both.demand - want).abs() < 1e-12, "{}", both.demand);
        assert!(both.what.contains("(78)"));
        // Checked with the group: tension governs where it is larger.
        let g = Group {
            plies: vec![leg(true)],
            bolts: vec![m16()],
            loads: vec![vec![Load {
                force: 1e3,
                ends: vec![None],
                sides: vec![None],
                ahead: vec![None],
            }]],
            packings: None,
        };
        let gt = GroupTension {
            bolts: vec![bt],
            loads: vec![vec![60e3]],
        };
        let r = check_group(&g, &[1.0], Some(&gt));
        let (u, w) = r.usages[0].clone().unwrap();
        assert!(u > 1.0 && w.contains("bending of L1"), "{u} {w}");
    }

    /// A long joint and a packing (O49 stage 1c, invented, by hand): two
    /// M16 8.8 carrying D1, 300 mm apart — L_j 300 mm above 15 d = 240 mm:
    /// β_Lf = 1 − (300 − 240)/(200 × 16) = 0.98125 (SIA 263 6.2.2.2); a 10
    /// mm packing in their grip, above d/3 = 5.33 mm:
    /// β_p = 9 × 16/(8 × 16 + 3 × 10) = 144/158 = 0.91139 (6.2.2.5).
    /// Shear per plane 46.32 kN (73) × 0.98125 × 0.91139 = 41.42 kN. A
    /// third bolt carrying R1 alone takes β_p only; a packing not known is
    /// said not on the safe side.
    #[test]
    fn a_long_joint_and_a_packing_reduce_the_bolt_shear() {
        let at = |x: f64, carries: &[&str]| Bolt {
            at: [x, 0.0],
            carries: carries.iter().map(|c| c.to_string()).collect(),
            ..m16()
        };
        let load = Load {
            force: 30e3,
            ends: vec![None],
            sides: vec![None],
            ahead: vec![None],
        };
        let g = Group {
            plies: vec![leg(true)],
            bolts: vec![at(-0.15, &["D1"]), at(0.15, &["D1"]), at(0.0, &["R1"])],
            loads: vec![vec![load.clone(), load.clone(), load]],
            packings: Some(vec![Some(0.010), Some(0.010), Some(0.010)]),
        };
        let (r, said) = shear_reductions(&g);
        assert!(said.is_empty());
        let bl = 1.0 - (0.300 - 0.240) / (200.0 * 0.016);
        let bp = 144.0 / 158.0;
        assert!((r[0].0 - bl * bp).abs() < 1e-12, "{:?}", r[0]);
        assert!((r[2].0 - bp).abs() < 1e-12, "{:?}", r[2]);
        assert!(
            r[0].1.contains("6.2.2.2") && r[0].1.contains("6.2.2.5"),
            "{}",
            r[0].1
        );
        let area = std::f64::consts::PI * 0.016f64.powi(2) / 4.0;
        let res = check_group(&g, &[1.0], None);
        let (u, w) = res.usages[0].clone().unwrap();
        let want = 30e3 / (0.6 * 800e6 * 0.6 * area / 1.25 * bl * bp);
        assert!(
            (u - want).abs() < 1e-9 && w.contains("β_Lf"),
            "{u} {want} {w}"
        );
        let unknown = Group {
            packings: Some(vec![None, None, None]),
            ..g
        };
        assert!(
            check_group(&unknown, &[1.0], None)
                .not_safe
                .iter()
                .any(|w| w.contains("6.2.2.5"))
        );
        assert_eq!(sia263::packing_factor(0.016 / 3.0, 0.016), 1.0);
        assert_eq!(sia263::long_joint(0.240, 0.016), 1.0);
        assert_eq!(sia263::long_joint(2.0, 0.016), 0.75);
    }

    /// The reductions count beside a pull too (2026-12-24; before, the whole
    /// shear resistance), by hand: the bolt of the test above, β_Lf β_p =
    /// 0.98125 × 0.91139 = 0.89430, its shear resistance 46.325 × 0.89430 =
    /// 41.428 kN; 30 kN with a pull of 40 kN (77: 69.487 kN): √((30/41.428)²
    /// + (40/69.487)²) = 0.9251 (before, 0.8665).
    #[test]
    fn a_long_joint_counts_beside_a_pull() {
        let bt = BoltTension {
            capacity: None,
            tees: Vec::new(),
            plates: Vec::new(),
            unknown: Vec::new(),
        };
        let reduce = (0.98125 * 144.0 / 158.0, "× β".to_owned());
        let c = tension_checks(&m16(), &bt, 40e3, 30e3, &reduce);
        let both = c
            .checks
            .iter()
            .find(|x| x.what.starts_with("bolt shear and tension"))
            .unwrap();
        assert!((both.demand - 0.9251).abs() < 1e-4, "{both:?}");
        assert!(both.what.contains("F_v,Rd × β"), "{}", both.what);
    }

    /// The next hole along the force nearer than e_1 + d_0/2: e_1 = p_1 −
    /// d_0/2 (Table 16).
    #[test]
    fn a_hole_ahead_shortens_e1() {
        let l = Load {
            force: 40e3,
            ends: vec![None],
            sides: vec![None],
            ahead: vec![Some(0.045)],
        };
        let g = Group {
            plies: vec![leg(true)],
            bolts: vec![m16()],
            loads: vec![vec![l]],
            packings: None,
        };
        let r = check_group(&g, &[1.0], None);
        let (u, w) = r.usages[0].clone().unwrap();
        // Bearing: e_1 = 45 − 9 = 36 mm, k 1.7, 88.74 kN; shear 46.32 kN
        // governs (86.4 %).
        let area = std::f64::consts::PI * 0.016f64.powi(2) / 4.0;
        assert!(
            (u - 40e3 / (0.6 * 800e6 * 0.6 * area / 1.25)).abs() < 1e-9,
            "{u}"
        );
        assert!(w.contains("bolt shear"), "{w}");
    }
}
