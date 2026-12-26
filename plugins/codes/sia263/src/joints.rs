// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Gusset plates and the welds between them by SIA 263:2013: OpenOHL's
//! core plate checks (`ohl_structures_fe::plates`, before 2026-11-18) for
//! the SIA 263 method, moved unchanged. The geometry (the bolt group in
//! the plate, the distances to the plate's edge, the seam) and the forces
//! come from OpenOHL; the theory page (`docs/theory/joint-plates.md`)
//! explains every step.
//!
//! - **A member's bolts in a plate** ([`bolted`]): bearing (76) with its
//!   e_1 (p_1 − d_0/2 when the pitch is short, Table 16), the net shear
//!   (82) and block shear (83) of 6.2.4.3, the gross section (38) and in
//!   tension the net section (39) (5.1.2.1), the end and edge distances
//!   of Table 17.
//! - **A weld between two plates** ([`weld`], [`weld_with`]): 6.3.2 for a
//!   fillet weld — (87) on its throat a, (88) on its contact width s —
//!   under the force per unit length at its most loaded end: the force it
//!   carries spread evenly and, since 2026-11-18, the moments of that force
//!   about it, elastic ([`line_force`]; 6.3.1.7, 6.3.2.1); a full penetration weld
//!   is as strong as the weaker plate (6.3.3.4) and not checked (6.3.1.8).
//!   With its **sides** ([`weld_sides`], 2026-11-25, roadmap O44 J7b): one
//!   fillet bent about its seam by its throat bent across (its root opened;
//!   6.3.6.5 asks to avoid it, said), two fillets taking that moment as a
//!   couple across the plate; sides not known, the worse of the two.
//! - A plate in compression: SIA 263 gives no rule for a gusset plate's
//!   buckling — "plate buckling not checked", said.

use crate::params::{filler_ultimate, gamma_m1, gamma_m2};
use crate::sia263;
pub use ohl_lattice_common::joints::{
    BUCKLING_NOT_CHECKED, BoltGroup, Checked, Extra, PLATE_K, PlateCheck, PlateSteel, WeldInput,
    WeldKind, moment_factor, whitmore_width,
};
use ohl_lattice_common::joints::{
    GIVE_OUTLINE, GIVE_ULTIMATE, NO_EDGE, NO_SIDE_EDGE, NO_ULTIMATE, PlateCode, end_of,
    plate_distances,
};
use ohl_lattice_common::{mm, undefined};

/// SIA 263's own part of the plate checks.
const CODE: PlateCode = PlateCode {
    name: "SIA 263",
    other: "ASCE 10-97",
    bolts: sia263_bolted,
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

/// SIA 263's modulus of elasticity of steel, 210 kN/mm² (3.2.2.1).
const E_STEEL: f64 = 210e9;

/// A strut's resistance by SIA 263's buckling (4.5.1: N_K,Rd = χ_K f_y A /
/// γ_M1, λ̄_K = λ / (π √(E/f_y)); curve c, the curve of Figure 7 for solid
/// sections, "sections pleines").
fn strut(fy: f64, lambda: f64, [b, t]: [f64; 2]) -> (f64, String) {
    let lambda_bar = lambda / (std::f64::consts::PI * (E_STEEL / fy).sqrt());
    let chi = sia263::chi(lambda_bar, sia263::Curve::C.alpha());
    (
        chi * fy * b * t / gamma_m1(),
        format!("λ̄_K {lambda_bar:.2}, χ_K {chi:.3} (SIA 263 4.5.1, curve c)"),
    )
}

fn sia263_bolted(g: &BoltGroup, s: &PlateSteel, n: f64, out: &mut Checked) {
    let t = s.thickness;
    let force = n.abs();
    let d = g.diameter;
    let d0 = match g.hole.or_else(|| sia263::standard_hole(d)) {
        Some(h) => {
            if g.hole.is_none() {
                out.notes.push("standard hole (SIA 263 Table 17)".into());
            }
            h
        }
        None => {
            out.notes.push("hole: the bolt + 3 mm".into());
            d + 0.003
        }
    };
    let nb = f64::from(g.count);
    let k = f64::from(g.per_line.max(1));
    let e = end_of(g, n);
    // Bearing (76), Table 16.
    match (s.fu, e) {
        (Some(fu), Some(e1)) => {
            let mut e = e1;
            if g.per_line > 1 {
                match g.pitch {
                    Some(p) if p < e1 + d0 / 2.0 => e = p - d0 / 2.0,
                    Some(_) => {}
                    // An inner bolt bears less where p_1 − d_0/2 < e_1:
                    // possible from Table 17's least pitch up.
                    None if sia263::bolt_minimums(d).is_none_or(|m| m[1] < e1 + d0 / 2.0) => out
                        .left_out(
                            "the inner bolts' bearing on the plate",
                            "no pitch: taken by e_1 alone",
                            "give the pitch",
                        ),
                    None => out
                        .notes
                        .push("pitch not known: bearing by e_1 alone".into()),
                }
            }
            let one = (0.85 * e / d0).min(2.4) * fu * d * t / gamma_m2();
            out.checks.push(PlateCheck {
                what: "bearing on the plate (SIA 263 Table 16, (76))".into(),
                demand: force,
                resistance: nb * one.max(0.0),
                distance: false,
            });
            let p2 = if g.lines > 1 {
                Some(g.span / f64::from(g.lines - 1))
            } else {
                None
            };
            if g.edge.is_some_and(|e2| e2 < d0) || p2.is_some_and(|p2| p2 < 2.0 * d0) {
                out.not_safe.push(format!(
                    "(76) asks e_2 ≥ d_0 and p_2 ≥ 2 d_0 ({:.0} mm): not met in the plate — its \
                     bearing can be less than taken; set the bolts wider",
                    mm(d0)
                ));
            }
        }
        (None, _) => out.left_out("bearing on the plate", NO_ULTIMATE, GIVE_ULTIMATE),
        (_, None) => out.left_out("bearing on the plate", NO_EDGE, GIVE_OUTLINE),
    }
    // 6.2.4.3: net shear (82) and block shear (83), the block round the
    // bolt group torn out towards the edge in the force's direction.
    match (s.fu, s.fy, e, g.per_line > 1 && g.pitch.is_none()) {
        (_, _, _, true) => out.left_out(
            "net and block shear of the plate",
            "no pitch",
            "give the pitch",
        ),
        (Some(fu), Some(fy), Some(e), false) => {
            let p = g.pitch.unwrap_or(0.0);
            let av_net = 2.0 * t * (e + (k - 1.0) * p - (k - 0.5) * d0).max(0.0);
            let av = 2.0 * t * (e + (k - 1.0) * p);
            let at = t * (g.span - f64::from(g.lines.max(1) - 1) * d0).max(0.0);
            out.checks.push(PlateCheck {
                what: "net shear of the plate (SIA 263 6.2.4.3, (82))".into(),
                demand: force,
                resistance: 0.9 * fu / (gamma_m2() * 3f64.sqrt()) * av_net,
                distance: false,
            });
            out.checks.push(PlateCheck {
                what: "block shear of the plate (SIA 263 6.2.4.3, (83))".into(),
                demand: force,
                resistance: (0.9 * fu * at + fy / 3f64.sqrt() * av) / gamma_m2(),
                distance: false,
            });
            // Torn out towards the plate's side edge: one shear plane,
            // the tension plane to the side edge.
            match g.edge {
                Some(edge) => {
                    let lines = f64::from(g.lines.max(1));
                    let av1 = t * (e + (k - 1.0) * p);
                    let at1 = t * (edge + g.span - (lines - 0.5) * d0).max(0.0);
                    out.checks.push(PlateCheck {
                        what: "block shear of the plate towards its side edge (SIA 263 6.2.4.3, \
                               (83))"
                            .into(),
                        demand: force,
                        resistance: (0.9 * fu * at1 + fy / 3f64.sqrt() * av1) / gamma_m2(),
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
        (_, _, None, false) => {
            out.left_out("net and block shear of the plate", NO_EDGE, GIVE_OUTLINE)
        }
        _ => out.left_out(
            "net and block shear of the plate",
            "no yield or ultimate strength",
            "give the plate's steel",
        ),
    }
    // 5.1.2.1: the gross section (38); in tension the net section (39).
    let a = t * g.width;
    match s.fy {
        Some(fy) => out.checks.push(PlateCheck {
            what: format!(
                "gross section of the plate (SIA 263 5.1.2.1, (38); width {})",
                g.width_words
            ),
            demand: force,
            resistance: fy * a / gamma_m1(),
            distance: false,
        }),
        None => out.left_out(
            "gross section of the plate",
            "no yield strength",
            "give the yield strength",
        ),
    }
    if n > 0.0 {
        match s.fu {
            Some(fu) => out.checks.push(PlateCheck {
                what: format!(
                    "net section of the plate (SIA 263 5.1.2.1, (39); width {})",
                    g.width_words
                ),
                demand: force,
                resistance: 0.9 * fu * t * (g.width - f64::from(g.lines.max(1)) * d0).max(0.0)
                    / gamma_m2(),
                distance: false,
            }),
            None => out.left_out("net section of the plate", NO_ULTIMATE, GIVE_ULTIMATE),
        }
    }
    // End and edge distances (Table 17).
    match sia263::bolt_minimums(d) {
        Some([e1_min, _, e2_min]) => plate_distances(
            e,
            g.edge,
            [e1_min, e2_min],
            ["SIA 263 Table 17, e_1", "SIA 263 Table 17, e_2"],
            out,
        ),
        None => out.left_out(
            "end and edge distances in the plate",
            &format!("SIA 263 Table 17 has no M{:.0}", mm(d)),
            "check them by hand",
        ),
    }
}

/// A fillet's second section (SIA 263 6.3.2.2), in words.
const CONTACT: &str = "the fillet's contact with the plates, (88),";

/// The fillet's contact width s from its throat `a` (SIA 263 6.3.2.6,
/// Figure 34: the triangle inscribed in the weld's section, taken
/// isosceles) between plates at `angle` degrees: s = a / cos(θ/2) with θ
/// the smaller of the angle and its supplement (the smaller s, on the
/// safe side), m.
pub fn contact_width(a: f64, angle: f64) -> f64 {
    let theta = angle.clamp(0.0, 180.0).min(180.0 - angle.clamp(0.0, 180.0));
    a / (theta.to_radians() / 2.0).cos()
}

/// The checks of a weld carrying `force` (N: the resultant it carries)
/// and no moment.
pub fn weld(w: &WeldInput, force: f64) -> Checked {
    weld_with(w, force, &Extra::default())
}

/// The force per unit length a weld of length `l` (m) and throat or
/// contact width `width` (m) takes at its most loaded end, N/m: its force
/// `force` spread evenly (F / L) plus, elastically, the moment of that
/// force about the weld's middle bending it along its length (6 M / L²,
/// the line's section modulus L² / 6) and the moment about the seam's own
/// line taken by the section `width` wide bent across (6 T / (L w)) —
/// the sizes added (on the safe side: their directions may differ). SIA
/// 263 6.3.1.7 admits a simplified distribution of the stresses; 6.3.2.1
/// checks the resultant per unit length (Figure 33).
pub fn line_force(force: f64, x: &Extra, l: f64, width: f64) -> f64 {
    if l <= 0.0 {
        return f64::INFINITY;
    }
    let mut q = force.abs() / l + 6.0 * x.in_plane / (l * l);
    if x.out_of_plane > 0.0 {
        q += if width > 0.0 {
            6.0 * x.out_of_plane / (l * width)
        } else {
            f64::INFINITY
        };
    }
    q
}

/// Why a fillet has no resistance to compare with: without a length its
/// force per unit length is infinite and its resistance 0 (their product
/// is not a number, and showed 0 % until 2026-12-26); a value that is not
/// a number. None: it can be checked.
fn weld_undefined(w: &WeldInput, force: f64, x: &Extra) -> Option<Checked> {
    let mut out = Checked::default();
    if let Some(what) = undefined::of_weld(w, force, x) {
        out.not_a_number("the weld", what);
    } else if w.length <= 0.0 {
        out.left_out(
            "the weld",
            "it has no length: its two plates meet in one point",
            "give its length, or move the plates so that they meet along a line",
        );
    } else {
        return None;
    }
    Some(out)
}

/// The checks of a weld carrying `force` (N: the resultant it carries)
/// with the moments of that force about it (`x`, 2026-11-18): (87) and
/// (88) on the force per unit length at its most loaded end
/// ([`line_force`]), as an equivalent force (that force per unit length
/// times the weld's length) against the resistance of the whole length.
/// Their sizes count, whatever their signs (2026-12-26); a weld without a
/// length, or with a value that is not a number, is not checked, said.
pub fn weld_with(w: &WeldInput, force: f64, x: &Extra) -> Checked {
    let (force, x) = (force.abs(), &x.sizes());
    let mut out = Checked::default();
    if w.kind == WeldKind::FullPenetration {
        out.notes.push(
            "full penetration weld: as strong as the weaker plate (SIA 263 6.3.3.4), not \
             checked (6.3.1.8)"
                .into(),
        );
        return out;
    }
    let Some(a) = w.size else {
        out.notes
            .push("no weld size given: weld not checked".into());
        return out;
    };
    if let Some(out) = weld_undefined(w, force, x) {
        return out;
    }
    if !w.length_given {
        out.notes.push(format!(
            "length {:.0} mm: the seam's, one side (not given)",
            mm(w.length)
        ));
    }
    let l = w.length;
    let moments = x.in_plane > 0.0 || x.out_of_plane > 0.0;
    out.notes.push(if moments {
        "the force per unit length at the weld's most loaded end: its force spread evenly, \
         its moments about the weld's middle and about the seam taken elastically (SIA 263 \
         6.3.1.7, 6.3.2.1)"
            .into()
    } else {
        "the force spread evenly along the weld (SIA 263 6.3.1.7)".into()
    });
    if x.out_of_plane > 0.0 {
        out.not_safe.push(format!(
            "the weld bent about its seam ({:.2} kN m): taken by its throat bent across, \
             elastic — a fillet weld on one side only, bent so, should be avoided (SIA 263 \
             6.3.6.5)",
            x.out_of_plane / 1000.0
        ));
    }
    // The equivalent force: the force per unit length at the most loaded
    // end over the whole length (without moments: the force itself).
    let words = |w: f64| {
        if moments {
            format!(
                "; {:.1} kN/m at its most loaded end: F/L {:.1}, 6M/L² {:.1}, 6T/(L·{:.1} mm) \
                 {:.1}",
                line_force(force, x, l, w) / 1000.0,
                force.abs() / l / 1000.0,
                6.0 * x.in_plane / (l * l) / 1000.0,
                mm(w),
                6.0 * x.out_of_plane / (l * w) / 1000.0
            )
        } else {
            String::new()
        }
    };
    let demand = |w: f64| {
        if moments {
            line_force(force, x, l, w) * l
        } else {
            force
        }
    };
    out.checks.push(PlateCheck {
        what: format!(
            "fillet weld a {} mm × {:.0} mm, throat (SIA 263 6.3.2.2, (87), f_uE {:.0} \
             N/mm²{})",
            size(a),
            mm(l),
            filler_ultimate() / 1e6,
            words(a)
        ),
        demand: demand(a),
        resistance: a * l * 0.6 * filler_ultimate() / gamma_m2(),
        distance: false,
    });
    let s = contact_width(a, w.angle);
    match w.fy {
        Some(fy) => out.checks.push(PlateCheck {
            what: format!(
                "fillet weld s {:.1} mm, contact (SIA 263 6.3.2.2, (88){})",
                mm(s),
                words(s)
            ),
            demand: demand(s),
            resistance: s * l * 0.8 * fy / gamma_m2(),
            distance: false,
        }),
        None => out.left_out(
            CONTACT,
            "no yield strength of the plates",
            "give the yield strength",
        ),
    }
    detailing(w, a, l, &mut out);
    out
}

/// The force per unit length at the most loaded end of each of **two
/// fillets** of length `l` (m, each), one on each side of a plate, the
/// fillets `e` apart (m): the force spread evenly over both (F / 2l), the
/// moment of the force about the welds' middle bending them along their
/// length taken by both lines elastically (6 M / (2 l²): each line's
/// section modulus l² / 6), and the moment about the seam's own line taken
/// as a couple of the two fillets across the plate (T / (e l)) — the sizes
/// added (on the safe side: their directions may differ). `e` the thinner
/// plate's thickness: the fillets' throats lie outside the plate's faces,
/// so the lever arm between them is at least that (on the safe side; the
/// plate's edge bearing on the other plate not counted). SIA 263 6.3.1.7
/// admits a simplified distribution of the stresses; 6.3.2.1 checks the
/// resultant per unit length whatever its direction (Figure 33).
pub fn pair_force(force: f64, x: &Extra, l: f64, e: f64) -> f64 {
    if l <= 0.0 {
        return f64::INFINITY;
    }
    let mut q = force.abs() / (2.0 * l) + 3.0 * x.in_plane / (l * l);
    if x.out_of_plane > 0.0 {
        q += if e > 0.0 {
            x.out_of_plane / (e * l)
        } else {
            f64::INFINITY
        };
    }
    q
}

/// The checks of a weld with its **sides** (2026-11-25, roadmap O44 J7b,
/// the decision of 2026-11-19): `sides` 1 — one fillet on one side
/// of the plate, as [`weld_with`] takes every weld (its throat bent across
/// by the moment about the seam, its root opened: an engineering model,
/// elastic, no plastic reserve, on the safe side; SIA 263 6.3.6.5 asks to
/// avoid such a fillet, said); 2 — a fillet on each side, the length given
/// both together (each half of it; not given, each the seam's), the moment
/// about the seam a couple across the plate ([`pair_force`]); none (not
/// known) — both, each check said for which, the larger governing (on the
/// safe side: a file without its sides checked no weaker than before).
/// (87) and (88) on the force per unit length at the most loaded end, as an
/// equivalent force (that force per unit length times the welded length)
/// against the resistance of the whole welded length.
pub fn weld_sides(w: &WeldInput, sides: Option<u32>, force: f64, x: &Extra) -> Checked {
    let mut out = Checked::default();
    if !matches!(sides, None | Some(1 | 2)) {
        out.notes.push(format!(
            "sides {}: neither one fillet nor two — weld not checked",
            sides.unwrap_or_default()
        ));
        return out;
    }
    // A full penetration weld, or one without a size: as every weld.
    let (WeldKind::Fillet, Some(a)) = (w.kind, w.size) else {
        return weld_with(w, force, x);
    };
    let (force, x) = (force.abs(), &x.sizes());
    if let Some(out) = weld_undefined(w, force, x) {
        return out;
    }
    let s = contact_width(a, w.angle);
    let moments = x.in_plane > 0.0 || x.out_of_plane > 0.0;
    let fw = 0.6 * filler_ultimate() / gamma_m2();
    let fs = w.fy.map(|fy| 0.8 * fy / gamma_m2());
    let both = sides.is_none();
    let label = |n: u32| match (both, n) {
        (false, _) => String::new(),
        (true, 1) => "one fillet: ".to_owned(),
        (true, _) => "two fillets: ".to_owned(),
    };
    if both {
        out.notes.push(
            "sides not given: the worse of one fillet on one side of the plate and one on each \
             side (on the safe side; give them)"
                .into(),
        );
    }
    if !moments {
        out.notes
            .push("the force spread evenly along the weld (SIA 263 6.3.1.7)".into());
    } else {
        out.notes.push(
            "the force per unit length at the weld's most loaded end: its force spread evenly, \
             its moments about the weld's middle and about the seam taken elastically (SIA 263 \
             6.3.1.7, 6.3.2.1)"
                .into(),
        );
    }
    // One fillet.
    if matches!(sides, None | Some(1)) {
        let l = w.length;
        if !w.length_given {
            out.notes.push(format!(
                "length {:.0} mm: the seam's, one side (not given)",
                mm(l)
            ));
        }
        if x.out_of_plane > 0.0 {
            out.notes.push(format!(
                "{}the weld bent about its seam ({:.2} kN m) opens the fillet's root: taken by \
                 its throat (resp. contact width) bent across, elastic, no plastic reserve (an \
                 engineering model, not a rule of SIA 263; on the safe side) — a fillet on one \
                 side only bent so should be avoided (SIA 263 6.3.6.5): weld both sides",
                if both { "if one fillet: " } else { "" },
                x.out_of_plane / 1000.0
            ));
        }
        let words = |wd: f64| {
            if moments {
                format!(
                    "; {:.1} kN/m at its most loaded end: F/L {:.1}, 6M/L² {:.1}, 6T/(L·{:.1} mm) \
                     {:.1}",
                    line_force(force, x, l, wd) / 1000.0,
                    force.abs() / l / 1000.0,
                    6.0 * x.in_plane / (l * l) / 1000.0,
                    mm(wd),
                    6.0 * x.out_of_plane / (l * wd) / 1000.0
                )
            } else {
                String::new()
            }
        };
        out.checks.push(PlateCheck {
            what: format!(
                "{}fillet weld a {} mm × {:.0} mm, one side, throat (SIA 263 6.3.2.2, (87), \
                 f_uE {:.0} N/mm²{})",
                label(1),
                size(a),
                mm(l),
                filler_ultimate() / 1e6,
                words(a)
            ),
            demand: line_force(force, x, l, a) * l,
            resistance: a * l * fw,
            distance: false,
        });
        if let Some(fs) = fs {
            out.checks.push(PlateCheck {
                what: format!(
                    "{}fillet weld s {:.1} mm, one side, contact (SIA 263 6.3.2.2, (88){})",
                    label(1),
                    mm(s),
                    words(s)
                ),
                demand: line_force(force, x, l, s) * l,
                resistance: s * l * fs,
                distance: false,
            });
        }
        detailing(w, a, l, &mut out);
    }
    // Two fillets, one on each side.
    if matches!(sides, None | Some(2)) {
        let l = if w.length_given {
            w.length / 2.0
        } else {
            w.length
        };
        let e = w.thickness[0].min(w.thickness[1]);
        out.notes.push(if w.length_given {
            format!(
                "{}length {:.0} mm both fillets together: each {:.0} mm",
                label(2),
                mm(w.length),
                mm(l)
            )
        } else {
            format!(
                "{}each fillet the seam's length, {:.0} mm (not given)",
                label(2),
                mm(l)
            )
        });
        if x.out_of_plane > 0.0 {
            out.notes.push(format!(
                "{}the weld bent about its seam ({:.2} kN m) taken by the two fillets as a \
                 couple across the thinner plate's thickness, {:.0} mm (the fillets lie outside \
                 its faces, so their lever arm is at least that; the plate's edge bearing on the \
                 other not counted: on the safe side)",
                label(2),
                x.out_of_plane / 1000.0,
                mm(e)
            ));
        }
        let q = pair_force(force, x, l, e);
        let words = if moments {
            format!(
                "; {:.1} kN/m on each at its most loaded end: F/2L {:.1}, 6M/(2L²) {:.1}, \
                 T/(t·L) {:.1}",
                q / 1000.0,
                force.abs() / (2.0 * l) / 1000.0,
                3.0 * x.in_plane / (l * l) / 1000.0,
                if e > 0.0 {
                    x.out_of_plane / (e * l) / 1000.0
                } else {
                    f64::INFINITY
                }
            )
        } else {
            String::new()
        };
        out.checks.push(PlateCheck {
            what: format!(
                "{}fillet welds 2 × a {} mm × {:.0} mm, both sides, throat (SIA 263 6.3.2.2, \
                 (87), f_uE {:.0} N/mm²{words})",
                label(2),
                size(a),
                mm(l),
                filler_ultimate() / 1e6
            ),
            demand: q * 2.0 * l,
            resistance: a * 2.0 * l * fw,
            distance: false,
        });
        if let Some(fs) = fs {
            out.checks.push(PlateCheck {
                what: format!(
                    "{}fillet welds 2 × s {:.1} mm, both sides, contact (SIA 263 6.3.2.2, \
                     (88){words})",
                    label(2),
                    mm(s)
                ),
                demand: q * 2.0 * l,
                resistance: s * 2.0 * l * fs,
                distance: false,
            });
        }
        detailing(w, a, l, &mut out);
    }
    if fs.is_none() {
        out.left_out(
            CONTACT,
            "no yield strength of the plates",
            "give the yield strength",
        );
    }
    let mut seen = std::collections::HashSet::new();
    out.notes.retain(|n| seen.insert(n.clone()));
    out
}

/// What SIA 263 6.3.1.3 and 6.3.6.2 to 6.3.6.4 ask of a fillet of throat
/// `a` and length `l` (each fillet's, m), said where not kept.
fn detailing(w: &WeldInput, a: f64, l: f64, out: &mut Checked) {
    let t_min = w.thickness[0].min(w.thickness[1]);
    let t_max = w.thickness[0].max(w.thickness[1]);
    if l < 0.040 {
        out.notes.push(format!(
            "length {:.0} mm below 40 mm (SIA 263 6.3.6.2)",
            mm(l)
        ));
    }
    if a > 0.7 * t_min + 1e-9 {
        out.notes.push(format!(
            "a {} mm above 0.7 × the thinner plate, {:.1} mm (SIA 263 6.3.6.3)",
            size(a),
            mm(0.7 * t_min)
        ));
    }
    if t_min < 0.004 {
        out.notes
            .push("a plate thinner than 4 mm: SIA 263 6.3 does not apply (6.3.1.3)".into());
    }
    // 6.3.6.4: the recommended least a for one pass, by the thicker plate.
    let a_min = if t_max >= 0.026 {
        Some(0.006)
    } else if t_max >= 0.018 {
        Some(0.005)
    } else if t_max >= 0.013 {
        Some(0.004)
    } else {
        None
    };
    if let Some(m) = a_min
        && a < m - 1e-9
    {
        out.notes.push(format!(
            "a {} mm below the {:.0} mm recommended for a {:.0} mm plate (SIA 263 6.3.6.4)",
            size(a),
            mm(m),
            mm(t_max)
        ));
    }
}

/// A weld's size in mm as it was given (3.5 is not 4).
fn size(a: f64) -> f64 {
    (a * 1e6).round() / 1e3
}
