// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A joint's bolt groups under the members' forces together by ASCE 10-97
//! (stage 4.5 of the joint details, 2026-11-19; built, in active
//! development, not approved yet): OpenOHL sends each physical bolt with
//! the force it carries in every case (the vector sum of every member end's
//! and plate's share, the group's moment shared out elastically) and its
//! distances to the checked plies' edges along and square to that force;
//! here each bolt is checked by the standard's rules (theory page
//! `docs/theory/joint-groups.md`):
//!
//! - bolt shear (4.3.2) on the planes sent;
//! - bearing on each ply (4.4): 1.5 F_u d t, F_u the lower of the ply's
//!   and the bolt's;
//! - the end distance in each ply in the force's direction (4.5.1, with
//!   the bolt's own force), the spacing to the next hole along it (4.5.2),
//!   the edge distance square to it (4.5.3: an angle's rolled toe, a
//!   plate's sheared edge).
//!
//! Where a ply's distances are not known (where its steel stops not
//! given), the end distance is not checked — said NOT ON THE SAFE SIDE
//! (the standard's bearing takes no distance).
//!
//! **The bolts in tension** (2026-11-19, `joint-check-groups-tension`):
//! OpenOHL sends each bolt's pull per case and the flanges it bends; here
//! the prying force (4.3.3 asks for "any tensile stress resulting from
//! prying action" and gives no method: the T-stub model of Struik and de
//! Back, [`groups::prying`], on the safe side), the bolt's tension (4.3.3: F_t =
//! 0.6 F_u, its case (b) — the proof-load stress is not in the data), its
//! shear and tension together (4.3.4, Eq. 4.3-2) and each flange's bending
//! (the model's mechanism).

use crate::joints::{Checked, PlateCheck, distances_by_size_alone};
use ohl_lattice_common::groups::{
    self, Distance, NO_TENSION_CAPACITY, PryingCode, bolt_in_shear, bolt_tension, ply_distance,
    shear_with_tension,
};
pub use ohl_lattice_common::groups::{
    Bolt, BoltTension, Group, GroupResult, GroupTension, Load, Ply, Tee,
};
use ohl_lattice_common::joints::{GIVE_ULTIMATE, NO_ULTIMATE, note_once};
use ohl_lattice_common::mm;

/// What ASCE 10-97 says of packings in a group's bolts' grips (O49 stage
/// 1c, 2026-11-27): nothing — no rule for packings or fillers was found in
/// ASCE 10-97 (4.3.2, 4.4, C4.3.2 read) nor in ASCE/SEI 48-19 (6.2.2,
/// C6.2.2); its bolt shear is not reduced. A packing thicker than a third
/// of the bolt's diameter bends the bolt across it and lowers its shear
/// resistance (other codes reduce it from there): said NOT ON THE SAFE
/// SIDE, with what makes it safe. Returns (notes, not safe).
pub fn packing_words(g: &Group) -> (Vec<String>, Vec<String>) {
    let mut notes = Vec::new();
    let mut not_safe = Vec::new();
    let Some(p) = &g.packings else {
        return (notes, not_safe);
    };
    let mut thick: Option<(f64, f64)> = None;
    let mut unknown = false;
    let mut any = false;
    for (k, b) in g.bolts.iter().enumerate() {
        match p.get(k).copied().flatten() {
            Some(tp) if tp > 0.0 => {
                any = true;
                if tp > b.diameter / 3.0 && thick.is_none_or(|x| tp > x.0) {
                    thick = Some((tp, b.diameter));
                }
            }
            Some(_) => {}
            None => unknown = true,
        }
    }
    if any {
        notes.push(
            "packings in the bolts' grips: ASCE 10-97 gives no reduction for them (none found), \
             the bolt shear not reduced"
                .into(),
        );
    }
    if let Some((tp, d)) = thick {
        not_safe.push(format!(
            "a packing {:.0} mm thick in a bolt's grip, above a third of its {:.0} mm diameter: \
             the bolt bends across it and resists less shear, which ASCE 10-97 does not cover \
             (no rule found) — keep the packing at d/3 or less, or check the bolt by hand",
            mm(tp),
            mm(d)
        ));
    }
    if unknown {
        not_safe.push(
            "the packings in a bolt's grip not known: a thick packing lowers the bolt's shear \
             resistance — give the packings"
                .into(),
        );
    }
    (notes, not_safe)
}

/// The tension checks of bolt `b` pulled by `t` (N) with its shear force
/// `v` (N) by ASCE 10-97: the prying force from its flanges ([`groups::prying`]),
/// its tension (4.3.3) and its shear and tension together (4.3.4).
pub fn tension_checks(b: &Bolt, bt: &BoltTension, t: f64, v: f64) -> Checked {
    let mut out = Checked::default();
    let d = b.diameter;
    // The hole: given, else a standard hole (4.1: 1/16 in. larger).
    let d0 = b.hole.unwrap_or(d + 0.0016);
    let code = PryingCode {
        gamma: 1.0,
        limit: "f_y / 4".into(),
    };
    let pull = groups::pull(b, bt, t, d0, &code, &mut out);
    let gross = std::f64::consts::PI * d * d / 4.0;
    // 4.3.3: F_t on the stress area A_s.
    let (rt, words) = match (bt.capacity, b.ultimate) {
        (Some(c), _) => (
            0.6 * c,
            "F_t A_s = 0.6 × the bolt's given tension capacity (its F_u A_s), 4.3.3 (b)".to_owned(),
        ),
        (None, Some(fu)) => (
            0.6 * fu * 0.6 * gross,
            "F_t = 0.6 F_u, 4.3.3 (b), on A_s taken as 0.6 of the gross area (Eq. 4.3-1 gives \
             more for a coarse thread: on the safe side)"
                .to_owned(),
        ),
        (None, None) => {
            out.not_safe.push(NO_TENSION_CAPACITY.into());
            return out;
        }
    };
    note_once(
        &mut out.notes,
        "bolts in tension: F_t = 0.6 F_u (ASCE 10-97 4.3.3 (b)); the ASTM proof-load stress of \
         4.3.3 (a) is not in the data (C4.3.3: 0.6 F_u a conservative estimate)"
            .into(),
    );
    out.checks.push(bolt_tension(
        t,
        &pull,
        rt,
        &format!("ASCE 10-97 4.3.3: {words}"),
    ));
    if let Some(rv) = crate::asce10::bolt_shear(
        d,
        b.planes.max(1),
        b.shear_capacity,
        b.shank,
        b.threads_in,
        b.ultimate,
    ) && rv > 0.0
        && v > 0.0
    {
        out.checks.push(shear_with_tension(
            v,
            rv,
            &pull,
            rt,
            "ASCE 10-97 4.3.4, Eq. 4.3-2: (f_t/F_t)² + (f_v/F_v)² ≤ 1, its square root shown",
        ));
    }
    out
}

/// The checks of bolt `b` bearing on `plies` under load `l`.
pub fn bolt_checks(b: &Bolt, plies: &[Ply], l: &Load) -> Checked {
    let mut out = Checked::default();
    let d = b.diameter;
    let f = l.force;
    let shear = crate::asce10::bolt_shear(
        d,
        b.planes.max(1),
        b.shear_capacity,
        b.shank,
        b.threads_in,
        b.ultimate,
    );
    bolt_in_shear(
        b,
        f,
        shear.map(|cap| (cap, "ASCE 10-97 4.3.2".into())),
        &mut out,
    );
    for (i, p) in plies.iter().enumerate() {
        let t = p.thickness;
        match (p.fu, b.ultimate) {
            (None, _) => out.left_out(
                &format!("bearing on {}", p.part),
                NO_ULTIMATE,
                GIVE_ULTIMATE,
            ),
            (Some(fu_p), fb) => {
                if fb.is_none() {
                    note_once(
                        &mut out.notes,
                        format!("bearing on {}: its F_u (the bolt's not given)", p.part),
                    );
                }
                out.checks.push(PlateCheck {
                    what: format!("bearing on {} (ASCE 10-97 4.4)", p.part),
                    demand: f,
                    resistance: 1.5 * fb.map_or(fu_p, |fb| fu_p.min(fb)) * d * t,
                    distance: false,
                });
            }
        }
        // Without its ultimate strength by the part of the distances that
        // needs none (4.5.1, 4.5.3).
        let [end_min, space_min, edge_min] = crate::asce10::bolt_minimums(
            d,
            t,
            p.fu.unwrap_or(0.0),
            Some(f),
            p.redundant,
            !p.member,
        );
        if p.fu.is_none() {
            let there = |x: &[Option<f64>]| x.get(i).copied().flatten().is_some();
            // A redundant member's end and edge distances need no strength
            // (Eqs. 4.5-3, 4.5-4).
            let by_force = !p.redundant;
            out.not_safe.extend(distances_by_size_alone(
                &p.part,
                f,
                [
                    by_force && p.known && there(&l.ends),
                    by_force && there(&l.sides),
                    there(&l.ahead),
                ],
            ));
        }
        if let Some(e) = l.ends.get(i).copied().flatten() {
            if p.known {
                out.checks.push(ply_distance(
                    Distance::End,
                    &p.part,
                    e,
                    end_min,
                    "ASCE 10-97 4.5.1",
                ));
            } else {
                out.not_safe.push(format!(
                    "end distance in {} not checked (where its steel stops at the joint is not \
                     given)",
                    p.part
                ));
            }
        }
        if let Some(a) = l.ahead.get(i).copied().flatten()
            && p.fu.is_some()
        {
            out.checks.push(ply_distance(
                Distance::Spacing,
                &p.part,
                a,
                space_min,
                "ASCE 10-97 4.5.2",
            ));
        }
        if let Some(s) = l.sides.get(i).copied().flatten() {
            let clause = if p.member {
                "ASCE 10-97 4.5.3, Eq. 4.5-6: rolled edge"
            } else {
                "ASCE 10-97 4.5.3, Eq. 4.5-7: sheared edge"
            };
            out.checks
                .push(ply_distance(Distance::Edge, &p.part, s, edge_min, clause));
        }
    }
    out
}

/// Every bolt of `g` checked in every case (`strengths`: each case's
/// strength factor), in tension too where `tension` gives its pull: per
/// case the most loaded bolt's usage and check.
pub fn check_group(g: &Group, strengths: &[f64], tension: Option<&GroupTension>) -> GroupResult {
    let (notes, not_safe) = packing_words(g);
    let said = GroupResult {
        notes,
        not_safe,
        ..GroupResult::default()
    };
    groups::check_group(
        g,
        strengths,
        tension,
        said,
        |_, b, l| bolt_checks(b, &g.plies, l),
        |_, b, bt, t, v| tension_checks(b, bt, t, v),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Packings (O49 stage 1c): ASCE 10-97 has no rule — a 10 mm packing
    /// under an M16 (above 16/3 = 5.3 mm) said not on the safe side, a 4
    /// mm one only noted; the bolt shear not reduced either way.
    #[test]
    fn a_packing_is_said_not_reduced() {
        let g = |tp: f64| Group {
            plies: vec![leg()],
            bolts: vec![m16(&["G1b"])],
            loads: vec![vec![Load {
                force: 20e3,
                ends: vec![None],
                sides: vec![None],
                ahead: vec![None],
            }]],
            packings: Some(vec![Some(tp)]),
        };
        let thick = check_group(&g(0.010), &[1.0], None);
        let thin = check_group(&g(0.004), &[1.0], None);
        assert!(
            thick.not_safe.iter().any(|w| w.contains("10 mm")),
            "{thick:?}"
        );
        assert!(thin.not_safe.is_empty() && thin.notes.iter().any(|w| w.contains("none found")));
        assert_eq!(thick.usages, thin.usages);
    }

    fn leg() -> Ply {
        Ply {
            part: "L1".into(),
            member: true,
            thickness: 0.008,
            fy: Some(355e6),
            fu: Some(510e6),
            redundant: false,
            known: true,
        }
    }

    fn m16(carries: &[&str]) -> Bolt {
        Bolt {
            diameter: 0.016,
            hole: Some(0.0175),
            ultimate: Some(800e6),
            shear_capacity: None,
            shank: None,
            threads_in: None,
            grade: "8.8".into(),
            planes: 1,
            carries: carries.iter().map(|s| (*s).to_owned()).collect(),
            at: [0.0, 0.0],
        }
    }

    /// One bolt shared by a diagonal and a redundant on the leg (invented,
    /// by hand): 60 kN together. Bolt shear 0.62 × 800 × 0.6 × π 16²/4 =
    /// 59.84 kN (one plane: 100.3 %); bearing on the 8 mm leg 1.5 × 510 ×
    /// 16 × 8 = 97.92 kN (61.3 %); end distance 1.2 × 60 000 / (510 × 8) =
    /// 17.6 mm ≥ 1.3 d = 20.8 mm → 20.8 mm needed, 30 there; edge 0.85 ×
    /// 20.8 = 17.7 mm, 25 there.
    #[test]
    fn a_shared_bolt_on_the_leg() {
        let b = m16(&["D1", "R1"]);
        let l = Load {
            force: 60e3,
            ends: vec![Some(0.030)],
            sides: vec![Some(0.025)],
            ahead: vec![None],
        };
        let c = bolt_checks(&b, &[leg()], &l);
        let shear = c
            .checks
            .iter()
            .find(|x| x.what.starts_with("bolt shear"))
            .unwrap();
        let cap = 0.62 * 800e6 * 0.6 * std::f64::consts::PI * 0.016f64.powi(2) / 4.0;
        assert!((shear.resistance - cap).abs() < 1e-6);
        let bearing = c
            .checks
            .iter()
            .find(|x| x.what.starts_with("bearing"))
            .unwrap();
        assert!((bearing.resistance - 97_920.0).abs() < 1e-6);
        let end = c.checks.iter().find(|x| x.what.starts_with("end")).unwrap();
        assert!((end.demand - 0.0208).abs() < 1e-12 && end.resistance == 0.030);
        let (u, g) = c.governing(1.0).unwrap();
        assert!(g.what.starts_with("bolt shear") && (u - 60e3 / cap).abs() < 1e-12);
        assert!(c.not_safe.is_empty());
    }

    /// A bolt pulled through an angle's flange (invented, by hand): an M16
    /// (F_u 800 MPa, no tension capacity given) pulled by 20 kN through a
    /// 60 × 6 mm leg (S355), the bolt 30 mm from the heel, w 32 mm, hole
    /// 17.5 mm. a = 30, b = 24 mm; a ≤ 1.25 b = 30: a′ = 38, b′ = 16 mm; Q
    /// = 20 × 16 / (2 × 38) = 4.211 kN, B = 24.211 kN. F_t A_s = 0.6 × 800
    /// × 0.6 × π 16²/4 = 57.906 kN: 41.8 %. The flange: δ = 1 − 17.5/32 =
    /// 0.453; (1 + δ) w t² f_y / 4 = 1.453 × 32 × 36 × 355 / 4 = 148.6 N m
    /// against T b′ = 320 N m: 215 %. With a shear of 30 kN (one plane,
    /// 59.84 kN): √(0.418² + 0.501²) = 0.653.
    #[test]
    fn a_bolt_in_tension_with_prying() {
        let b = m16(&["D1"]);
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
        let c = tension_checks(&b, &bt, 20e3, 30e3);
        let pull = c
            .checks
            .iter()
            .find(|x| x.what.starts_with("bolt tension"))
            .unwrap();
        let q = 20e3 * 0.016 / (2.0 * 0.038);
        assert!((pull.demand - (20e3 + q)).abs() < 1e-6, "{}", pull.demand);
        let rt = 0.6 * 800e6 * 0.6 * std::f64::consts::PI * 0.016f64.powi(2) / 4.0;
        assert!((pull.resistance - rt).abs() < 1e-6);
        assert!(
            (pull.usage(1.0) - 0.418).abs() < 1e-3,
            "{}",
            pull.usage(1.0)
        );
        let flange = c
            .checks
            .iter()
            .find(|x| x.what.starts_with("bending of L1"))
            .unwrap();
        let delta = 1.0 - 0.0175 / 0.032;
        let mp = (1.0 + delta) * 0.032 * 0.006f64.powi(2) * 355e6 / 4.0;
        assert!((flange.demand - 320.0).abs() < 1e-9 && (flange.resistance - mp).abs() < 1e-9);
        assert!(
            (flange.usage(1.0) - 2.15).abs() < 0.01,
            "{}",
            flange.usage(1.0)
        );
        let both = c
            .checks
            .iter()
            .find(|x| x.what.starts_with("bolt shear and tension"))
            .unwrap();
        let rv = 0.62 * 800e6 * 0.6 * std::f64::consts::PI * 0.016f64.powi(2) / 4.0;
        let want = (((20e3 + q) / rt).powi(2) + (30e3 / rv).powi(2)).sqrt();
        assert!((both.demand - want).abs() < 1e-12, "{} {want}", both.demand);
        assert!((want - 0.653).abs() < 1e-3, "{want}");
        assert!(c.not_safe.is_empty(), "{:?}", c.not_safe);
        // A plate whose bending is not known: said.
        let bt = BoltTension {
            unknown: vec!["plate G1".into()],
            ..bt
        };
        let c = tension_checks(&b, &bt, 20e3, 30e3);
        assert!(c.not_safe.iter().any(|w| w.contains("plate G1")));
    }

    /// A plate's prying without a web (2026-11-19; invented, by hand): the
    /// same M16 pulled by 20 kN through a 10 mm plate (S355), the bolt 40
    /// mm from the plate's edge where it bears and 60 mm from the farthest
    /// bolt pulling it, w 50 mm, hole 17.5 mm: a = 40 ≤ 1.25 b = 75, a′ =
    /// 48, b′ = 52 mm; Q = 20 × 52 / 48 = 21.667 kN (twice a flange's with
    /// α = δ = 1), B = 41.667 kN: 72.0 % of 57.906 kN. The plate: δ = 1 −
    /// 17.5/50 = 0.65; δ w t² f_y / 4 = 0.65 × 50 × 100 × 355 / 4 = 288.4
    /// N m against T b′ = 1040 N m: 360.6 %. The plate's prying governs
    /// over a flange's smaller one; no "not worked out" said.
    #[test]
    fn a_plates_prying_without_a_web() {
        let b = m16(&["D1"]);
        let plate = Tee {
            part: "G1".into(),
            thickness: 0.010,
            fy: Some(355e6),
            edge: 0.040,
            web: 0.060,
            width: 0.050,
        };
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
            plates: vec![plate],
            unknown: Vec::new(),
        };
        let c = tension_checks(&b, &bt, 20e3, 0.0);
        let pull = c
            .checks
            .iter()
            .find(|x| x.what.starts_with("bolt tension"))
            .unwrap();
        let q: f64 = 20e3 * 0.052 / 0.048;
        assert!((q - 21_666.67).abs() < 0.01, "{q}");
        assert!((pull.demand - (20e3 + q)).abs() < 1e-6, "{}", pull.demand);
        assert!(pull.what.contains("plate G1 (no web"), "{}", pull.what);
        assert!(
            (pull.usage(1.0) - 0.7196).abs() < 1e-3,
            "{}",
            pull.usage(1.0)
        );
        let bend = c
            .checks
            .iter()
            .find(|x| x.what.starts_with("bending of plate G1"))
            .unwrap();
        let r = 0.65 * 0.050 * 0.010f64.powi(2) * 355e6 / 4.0;
        assert!((bend.demand - 1040.0).abs() < 1e-9 && (bend.resistance - r).abs() < 1e-9);
        assert!(
            (bend.usage(1.0) - 3.606).abs() < 1e-3,
            "{}",
            bend.usage(1.0)
        );
        assert!(c.not_safe.is_empty(), "{:?}", c.not_safe);
    }

    /// Where the leg's end is not known the end distance is not checked,
    /// said; the group takes its most loaded bolt per case.
    #[test]
    fn the_most_loaded_bolt_governs() {
        let g = Group {
            plies: vec![Ply {
                known: false,
                ..leg()
            }],
            bolts: vec![m16(&["D1"]), m16(&["D1", "R1"])],
            loads: vec![vec![
                Load {
                    force: 20e3,
                    ends: vec![Some(0.03)],
                    sides: vec![None],
                    ahead: vec![None],
                },
                Load {
                    force: 40e3,
                    ends: vec![None],
                    sides: vec![None],
                    ahead: vec![Some(0.05)],
                },
            ]],
            packings: None,
        };
        let r = check_group(&g, &[1.0], None);
        let (u, w) = r.usages[0].clone().unwrap();
        assert!(w.starts_with("bolt 2 of 2 (carries D1, R1"), "{w}");
        assert!(u > 0.6 && u < 0.7, "{u}");
        assert!(
            r.not_safe
                .iter()
                .any(|x| x.contains("end distance in L1 not checked"))
        );
    }
}
