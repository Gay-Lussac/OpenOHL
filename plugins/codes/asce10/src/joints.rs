// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Gusset plates and the welds between them by ASCE 10-97: OpenOHL's core
//! plate checks (`ohl_structures_fe::plates`, before 2026-11-18) for the
//! ASCE 10-97 method, moved unchanged. The geometry (the bolt group in
//! the plate, the distances to the plate's edge, the seam) and the forces
//! come from OpenOHL; the theory page (`docs/theory/joint-plates.md`)
//! explains every step and marks every assumption conservative or not.
//!
//! - **A member's bolts in a plate** ([`bolted`]): bearing 1.5 F_u d t
//!   (4.4; F_u the lower of the plate's and the bolt's), block shear by
//!   Eq. 3.10-1 (P = 0.60 A_v F_u plus A_t F_y; the standard states it for
//!   angles bolted by one leg — the same formula applied to the plate's
//!   block round the bolt group, said), the net section F_y A_n in tension
//!   (3.10.1; holes taken as punched, 1.6 mm larger), the end and edge
//!   distances (4.5.1, 4.5.3 with the bolt's force).
//! - **A weld between two plates** ([`weld`]): ASCE 10-97 gives no weld
//!   resistance (5.2.5 leaves welding procedures to AWS D1.1): not
//!   checked, said.
//! - A plate in compression: the standard gives no rule for a gusset
//!   plate's buckling — "plate buckling not checked", said.

pub use ohl_lattice_common::joints::{
    BUCKLING_NOT_CHECKED, BoltGroup, Checked, Extra, PLATE_K, PlateCheck, PlateSteel, WeldInput,
    WeldKind, moment_factor, whitmore_width,
};
use ohl_lattice_common::joints::{
    GIVE_OUTLINE, GIVE_ULTIMATE, NO_EDGE, NO_SIDE_EDGE, NO_ULTIMATE, PlateCode, end_of,
    plate_distances,
};

/// A punched hole is taken this much larger in the net section and block
/// shear (ASCE 10-97 3.10.1, 3.10.2: 1/16 in.), m.
const PUNCHED: f64 = 0.0016;

/// A standard hole is this much larger than its bolt (ASCE 10-97 4.1), m.
const STANDARD_HOLE: f64 = 0.0016;

/// What is said of a weld.
pub const WELD_NOT_CHECKED: &str = "ASCE 10-97 gives no weld resistance (5.2.5 leaves welding \
                                    procedures to AWS D1.1): weld not checked";

/// ASCE 10-97's own part of the plate checks.
const CODE: PlateCode = PlateCode {
    name: "ASCE 10-97",
    other: "SIA 263",
    bolts: asce10_bolted,
    strut,
};

/// The checks of a plate where a member bolts onto it: its bolt group `g`
/// in plate `s`, the member's axial force `n` at the joint (N, tension
/// positive).
pub fn bolted(g: &BoltGroup, s: &PlateSteel, n: f64) -> Checked {
    ohl_lattice_common::joints::bolted(&CODE, g, s, n)
}

/// [`bolted`] with what else acts on the plate (`x`: a frame member's end
/// shear and moments at its bolts) and its free length in compression
/// (`free`, m): [`ohl_lattice_common::joints::bolted_with`].
pub fn bolted_with(g: &BoltGroup, s: &PlateSteel, n: f64, x: &Extra, free: Option<f64>) -> Checked {
    ohl_lattice_common::joints::bolted_with(&CODE, g, s, n, x, free)
}

/// A strut's resistance by ASCE 10-97's column curve (3.6: F_a = [1 − ½
/// (KL/r / C_c)²] F_y up to C_c = π √(2E/F_y), π² E / (KL/r)² beyond).
fn strut(fy: f64, kl_r: f64, [b, t]: [f64; 2]) -> (f64, String) {
    let fa = crate::asce10::column_stress(fy, crate::asce10::E_STEEL, kl_r);
    (
        fa * b * t,
        format!("KL/r {kl_r:.0}, F_a {:.0} N/mm² (ASCE 10-97 3.6)", fa / 1e6),
    )
}

/// What is said of a bearing by 4.4 whose bolts' own ultimate strength is
/// not known (2026-12-26, the members' words; before, only a note).
pub(crate) const NO_BOLT_ULTIMATE: &str = "bearing by the bolts' own f_u not checked (not given): \
     taken by the steel alone, a bolt of a lower f_u bears less; give the bolts' ultimate strength";

fn asce10_bolted(g: &BoltGroup, s: &PlateSteel, n: f64, out: &mut Checked) {
    let t = s.thickness;
    let force = n.abs();
    let d = g.diameter;
    let hole = g.hole.unwrap_or_else(|| {
        out.notes
            .push("standard hole, the bolt + 1.6 mm (ASCE 10-97 4.1)".into());
        d + STANDARD_HOLE
    });
    let dh = hole + PUNCHED;
    let nb = f64::from(g.count);
    // Bearing (4.4): 1.5 F_u of the connected part or of the bolt.
    let fu_b = match (s.fu, g.bolt_ultimate) {
        (Some(p), Some(b)) => Some(p.min(b)),
        (Some(p), None) => {
            out.not_safe.push(NO_BOLT_ULTIMATE.into());
            Some(p)
        }
        (None, _) => None,
    };
    match fu_b {
        Some(fu) => out.checks.push(PlateCheck {
            what: "bearing on the plate (ASCE 10-97 4.4)".into(),
            demand: force,
            resistance: nb * 1.5 * fu * d * t,
            distance: false,
        }),
        None => out.left_out("bearing on the plate", NO_ULTIMATE, GIVE_ULTIMATE),
    }
    let e = end_of(g, n);
    // Block shear (Eq. 3.10-1, applied to the plate's block).
    match (s.fu, s.fy, e) {
        (Some(fu), Some(fy), Some(e)) => {
            let k = f64::from(g.per_line.max(1));
            match (g.per_line > 1, g.pitch) {
                (true, None) => {
                    out.left_out("block shear of the plate", "no pitch", "give the pitch")
                }
                (_, p) => {
                    let p = p.unwrap_or(0.0);
                    let av = 2.0 * t * (e + (k - 1.0) * p - (k - 0.5) * dh).max(0.0);
                    let at = t * (g.span - f64::from(g.lines.max(1) - 1) * dh).max(0.0);
                    out.checks.push(PlateCheck {
                        what: "block shear of the plate (ASCE 10-97 Eq. 3.10-1, stated for \
                               angles: applied to the plate's block round the bolts)"
                            .into(),
                        demand: force,
                        resistance: 0.60 * av * fu + at * fy,
                        distance: false,
                    });
                    // Torn out towards the plate's side edge (2026-11-08):
                    // one shear plane along the line farthest from it, the
                    // tension plane from that line to the side edge across
                    // the others — the angle's own block of Eq. 3.10-1.
                    match g.edge {
                        Some(edge) => {
                            let lines = f64::from(g.lines.max(1));
                            let av1 = t * (e + (k - 1.0) * p - (k - 0.5) * dh).max(0.0);
                            let at1 = t * (edge + g.span - (lines - 0.5) * dh).max(0.0);
                            out.checks.push(PlateCheck {
                                what: "block shear of the plate towards its side edge (ASCE \
                                       10-97 Eq. 3.10-1)"
                                    .into(),
                                demand: force,
                                resistance: 0.60 * av1 * fu + at1 * fy,
                                distance: false,
                            });
                        }
                        None => out.left_out(
                            "block shear of the plate towards its side edge",
                            NO_SIDE_EDGE,
                            GIVE_OUTLINE,
                        ),
                    }
                }
            }
        }
        (_, _, None) => out.left_out("block shear of the plate", NO_EDGE, GIVE_OUTLINE),
        _ => out.left_out(
            "block shear of the plate",
            "no yield or ultimate strength",
            "give the plate's steel",
        ),
    }
    // Net section (3.10.1), tension.
    if n > 0.0 {
        match s.fy {
            Some(fy) => out.checks.push(PlateCheck {
                what: format!(
                    "net section of the plate (ASCE 10-97 3.10.1; width {})",
                    g.width_words
                ),
                demand: force,
                resistance: fy * t * (g.width - f64::from(g.lines.max(1)) * dh).max(0.0),
                distance: false,
            }),
            None => out.left_out(
                "net section of the plate",
                "no yield strength",
                "give the yield strength",
            ),
        }
    }
    // End and edge distances (4.5.1, 4.5.3; the plate's edge sheared or
    // flame-cut: the larger edge distance). Without its ultimate strength
    // by the part of them that needs none.
    let [end_min, _, edge_min] =
        crate::asce10::bolt_minimums(d, t, s.fu.unwrap_or(0.0), Some(force / nb), false, true);
    plate_distances(
        e,
        g.edge,
        [end_min, edge_min],
        [
            "ASCE 10-97 4.5.1",
            "ASCE 10-97 4.5.3, Eq. 4.5-7: sheared edge",
        ],
        out,
    );
    if s.fu.is_none() {
        out.not_safe.extend(distances_by_size_alone(
            "the plate",
            force,
            [e.is_some(), g.edge.is_some(), false],
        ));
    }
}

/// What is said of the distances of a part without an ultimate strength,
/// its bolt carrying `force`: `there`, which of its end, edge and spacing
/// distances the bolts have (none: nothing left out). ASCE 10-97 4.5.1's
/// end distance is the largest of three: Eq. 4.5-1's 1.2 P/(F_u t) needs
/// the strength, Eqs. 4.5-2 and 4.5-3's 1.3 d and t + d/2 do not; 4.5.3's
/// edge distance is a share of it; 4.5.2's spacing (Eq. 4.5-5) is a
/// strength's alone, with 0.6 d for the next hole.
pub(crate) fn distances_by_size_alone(part: &str, force: f64, there: [bool; 3]) -> Option<String> {
    let [end, edge, spacing] = there;
    let sized = match (end, edge) {
        (true, true) => "end and edge distances",
        (true, false) => "end distance",
        (false, true) => "edge distance",
        (false, false) => "",
    };
    if force <= 0.0 || (sized.is_empty() && !spacing) {
        return None;
    }
    let mut left = Vec::new();
    if !sized.is_empty() {
        left.push(format!(
            "its {sized} compared with the bolt's size and the thickness alone (Eqs. 4.5-2, \
             4.5-3), not with the force"
        ));
    }
    if spacing {
        left.push("the spacing of its bolts not checked (Eq. 4.5-5)".to_owned());
    }
    Some(format!(
        "{part} without an ultimate strength: {} — 1.2 P/(F_u t) of ASCE 10-97 4.5 can ask for \
         more and the bolt tear out; give the ultimate strength",
        left.join(", ")
    ))
}

/// The checks of a weld: none — ASCE 10-97 gives no weld resistance
/// (said).
pub fn weld(w: &WeldInput, force: f64) -> Checked {
    weld_with(w, force, &Extra::default())
}

/// The checks of a weld with the moments of its force about it: none —
/// ASCE 10-97 gives no weld resistance, with or without them (said;
/// 2026-11-18: no rule in ASCE 10-97 for a weld's moment either).
pub fn weld_with(_w: &WeldInput, _force: f64, _x: &Extra) -> Checked {
    Checked {
        checks: Vec::new(),
        notes: vec![WELD_NOT_CHECKED.into()],
        not_safe: Vec::new(),
    }
}

/// The checks of a weld with its sides (2026-11-25, roadmap O44 J7b, the
/// interface's `joint-check-welds`): none — ASCE 10-97 gives no weld
/// resistance for one fillet or two (5.2.5; said, as [`weld_with`]).
pub fn weld_sides(w: &WeldInput, _sides: Option<u32>, force: f64, x: &Extra) -> Checked {
    weld_with(w, force, x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group() -> BoltGroup {
        BoltGroup {
            count: 4,
            diameter: 0.016,
            hole: Some(0.018),
            bolt_ultimate: Some(800e6),
            lines: 2,
            per_line: 2,
            pitch: Some(0.050),
            span: 0.060,
            end: [Some(0.040), Some(0.200)],
            edge: Some(0.030),
            width: 0.120,
            width_words: "the bolts' 60 mm + 2 × 30 mm".into(),
        }
    }

    const STEEL: PlateSteel = PlateSteel {
        thickness: 0.010,
        fy: Some(355e6),
        fu: Some(510e6),
    };

    fn find<'a>(c: &'a Checked, what: &str) -> &'a PlateCheck {
        c.checks
            .iter()
            .find(|x| x.what.contains(what))
            .unwrap_or_else(|| panic!("no {what} in {c:?}"))
    }

    /// ASCE 10-97 by hand (invented data): four M16 (hole 18 mm, punched
    /// 19.6 mm) in two lines 60 mm apart, two a line 50 mm apart, 40 mm
    /// to the plate's edge, 10 mm S355 (f_u 510 MPa), bolts f_u 800 MPa:
    /// bearing 4 × 1.5 × 510 × 16 × 10 = 489.6 kN; block shear A_v = 2 × 10
    /// × (40 + 50 − 1.5 × 19.6) = 1212 mm², A_t = 10 × (60 − 19.6) = 404
    /// mm²: 0.6 × 1212 × 510 + 404 × 355 = 514.3 kN; net section 355 × 10 ×
    /// (120 − 2 × 19.6) = 286.84 kN.
    #[test]
    fn asce10_plate_by_hand() {
        let c = bolted(&group(), &STEEL, 200e3);
        let b = find(&c, "bearing");
        assert!((b.resistance - 489.6e3).abs() < 1.0, "{b:?}");
        let s = find(&c, "block shear");
        let want = 0.6 * 1212e-6 * 510e6 + 404e-6 * 355e6;
        assert!((s.resistance - want).abs() < 1.0, "{s:?} {want}");
        // Towards the side edge (30 mm): A_v = 10 × (40 + 50 − 1.5 × 19.6)
        // = 606 mm² (one plane), A_t = 10 × (30 + 60 − 1.5 × 19.6) = 606
        // mm²: 0.6 × 606 × 510 + 606 × 355 = 400.6 kN.
        let side = find(&c, "towards its side edge");
        let want = 0.6 * 606e-6 * 510e6 + 606e-6 * 355e6;
        assert!((side.resistance - want).abs() < 1.0, "{side:?} {want}");
        let n = find(&c, "net section");
        assert!((n.resistance - 286.84e3).abs() < 1.0, "{n:?}");
        // The net section governs at 200 kN: 0.697.
        let (u, g) = c.governing(1.0).unwrap();
        assert!(g.what.contains("net section") && (u - 200.0 / 286.84).abs() < 1e-6);
        // In compression: no net section, buckling said; the end distance
        // the far one (200 mm).
        let c = bolted(&group(), &STEEL, -200e3);
        assert!(!c.checks.iter().any(|x| x.what.contains("net section")));
        assert!(
            c.not_safe
                .iter()
                .any(|n| n.contains("plate buckling not checked"))
        );
        assert!(find(&c, "end distance in the plate 200 mm").usage(1.0) < 1.0);
        // The end distance by Eq. 4.5-1 at 200 kN: P = 50 kN a bolt, 1.2 ×
        // 50e3 / (510e6 × 0.010) = 11.8 mm < 1.3 d = 20.8 mm.
        let c = bolted(&group(), &STEEL, 200e3);
        let e = find(&c, "end distance");
        assert!((e.demand - 0.0208).abs() < 1e-9 && (e.usage(1.0) - 0.52).abs() < 1e-9);
    }

    /// A gusset plate in compression as a strut (2026-11-18; an
    /// assumption: no rule in ASCE 10-97), by hand: the same plate, 200 kN
    /// compression, free length 150 mm. Whitmore's width 60 + 2 × 50 ×
    /// tan 30° = 117.7 mm (below the sections' 120 mm), r = 10/√12 =
    /// 2.887 mm, KL/r = 2 × 150 / 2.887 = 103.9; C_c = π √(2 × 200 000 /
    /// 355) = 105.5, F_a = (1 − ½ (103.9/105.5)²) × 355 = 182.6 N/mm²: 182.6
    /// × 117.7 × 10 = 215.0 kN. Without its free length, or one bolt: not
    /// checked, said not on the safe side; in tension nothing more.
    #[test]
    fn a_plate_in_compression_as_a_strut() {
        let free = Some(0.150);
        let c = bolted_with(&group(), &STEEL, -200e3, &Extra::default(), free);
        let b = 0.060 + 2.0 * 0.050 * 30f64.to_radians().tan();
        assert!((whitmore_width(&group()).unwrap() - b).abs() < 1e-12);
        let kl_r = 2.0 * 0.150 / (0.010 / 12f64.sqrt());
        let cc = std::f64::consts::PI * (2.0 * 200e9 / 355e6f64).sqrt();
        let fa = (1.0 - 0.5 * (kl_r / cc).powi(2)) * 355e6;
        let k = find(&c, "plate buckling as a strut");
        assert!((k.resistance - fa * b * 0.010).abs() < 1e-6, "{k:?}");
        assert!((k.resistance - 215.0e3).abs() < 0.2e3, "{k:?}");
        assert!((k.demand - 200e3).abs() < 1e-9);
        assert!(!c.not_safe.iter().any(|n| n == BUCKLING_NOT_CHECKED));
        assert!(c.not_safe.is_empty());
        let c = bolted_with(&group(), &STEEL, -200e3, &Extra::default(), None);
        assert!(
            c.not_safe
                .iter()
                .any(|n| n.contains("free length not known"))
        );
        let one = BoltGroup {
            count: 1,
            lines: 1,
            per_line: 1,
            pitch: None,
            span: 0.0,
            ..group()
        };
        let c = bolted_with(&one, &STEEL, -20e3, &Extra::default(), free);
        assert!(c.not_safe.iter().any(|n| n.contains("no Whitmore width")));
        let c = bolted_with(&group(), &STEEL, 200e3, &Extra::default(), free);
        assert!(!c.checks.iter().any(|x| x.what.contains("strut")));
    }

    /// A frame member's end shear and moment in the plate (2026-11-18), by
    /// hand: the same plate, 100 kN tension, 10 kN shear in its plane,
    /// 1 kN m about its normal. The four bolts on a grid ±25 mm along and
    /// ±30 mm across: Σ r² = 4 × 1 525 = 6 100 mm², r_max = 39.05 mm, k = 4
    /// × 39.05 / 6 100 = 25.61 /m — bearing under 100 + 10 + 25.61 =
    /// 135.61 kN (of 489.6 kN); the other checks under 100 + 10 + 6 × 1 /
    /// 0.120 = 160 kN, in tension (net section 160 of 286.84 kN) and in
    /// compression too (the moment puts an edge in each: the strut 160 of
    /// 215.0 kN governs). A force square to the plate: bolts in tension
    /// not checked, said.
    #[test]
    fn a_frame_members_shear_and_moment_in_the_plate() {
        let g = group();
        let k = moment_factor(&g);
        let r = (0.025f64.powi(2) + 0.030f64.powi(2)).sqrt();
        assert!((k - 4.0 * r / (4.0 * r * r)).abs() < 1e-9, "{k}");
        let x = Extra {
            shear: 10e3,
            in_plane: 1e3,
            ..Extra::default()
        };
        let c = bolted_with(&g, &STEEL, 100e3, &x, Some(0.150));
        let b = find(&c, "bearing");
        assert!((b.demand - (110e3 + 1e3 * k)).abs() < 1e-6, "{b:?}");
        assert!((b.demand - 135.61e3).abs() < 0.01e3, "{b:?}");
        assert!((b.resistance - 489.6e3).abs() < 1.0);
        let net = find(&c, "net section");
        assert!((net.demand - 160e3).abs() < 1e-6, "{net:?}");
        let strut = find(&c, "as a strut");
        assert!((strut.demand - 160e3).abs() < 1e-6, "{strut:?}");
        let (u, gov) = c.governing(1.0).unwrap();
        assert!(gov.what.contains("as a strut"), "{gov:?}");
        assert!((u - 160.0 / 215.0).abs() < 0.002, "{u}");
        assert!(c.not_safe.is_empty(), "{c:?}");
        // Without: the axial force alone (the check of before).
        let plain = bolted_with(&g, &STEEL, 100e3, &Extra::default(), Some(0.150));
        assert_eq!(plain, bolted(&g, &STEEL, 100e3));
        assert!(u > plain.governing(1.0).unwrap().0);
        let pull = Extra {
            normal: 2e3,
            ..Extra::default()
        };
        let c = bolted_with(&g, &STEEL, 100e3, &pull, Some(0.150));
        assert!(
            c.not_safe
                .iter()
                .any(|n| n.contains("bolts in tension not checked"))
        );
        // Below 1 % of |N| + V: not said.
        let tiny = Extra {
            normal: 0.5e3,
            ..Extra::default()
        };
        let c = bolted_with(&g, &STEEL, 100e3, &tiny, Some(0.150));
        assert!(c.not_safe.is_empty(), "{c:?}");
        // One bolt cannot take a moment.
        let one = BoltGroup {
            count: 1,
            lines: 1,
            per_line: 1,
            pitch: None,
            span: 0.0,
            ..group()
        };
        assert!(moment_factor(&one).is_infinite());
        // One bolt is a pin: its bearing under |N| + V, the moment said.
        let c = bolted_with(&one, &STEEL, 10e3, &x, Some(0.150));
        assert!((find(&c, "bearing").demand - 20e3).abs() < 1e-6, "{c:?}");
        assert!(
            c.not_safe
                .iter()
                .any(|n| n.contains("one bolt cannot carry"))
        );
    }

    /// A weld with its sides (2026-11-25, `joint-check-welds`): ASCE 10-97
    /// gives no weld rule for one fillet or two — not checked, said, as
    /// every weld.
    #[test]
    fn a_welds_sides_are_not_checked_by_asce10() {
        let w = WeldInput {
            kind: WeldKind::Fillet,
            size: Some(0.005),
            length: 0.2,
            length_given: true,
            angle: 90.0,
            fy: Some(355e6),
            thickness: [0.01, 0.01],
        };
        let x = Extra {
            out_of_plane: 100.0,
            ..Extra::default()
        };
        for sides in [None, Some(1), Some(2)] {
            let c = weld_sides(&w, sides, 50e3, &x);
            assert!(c.checks.is_empty() && c.governing(1.0).is_none());
            assert_eq!(c.notes, vec![WELD_NOT_CHECKED.to_owned()]);
        }
    }
}
