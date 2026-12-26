// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A member's usage by SIA 263:2013 under its forces in one load case:
//! OpenOHL's core check (`ohl_structures_fe::check`, before 2026-11-18)
//! for the SIA 263 method, moved with the code unchanged — what governs
//! in the same words, the same marks (`[assumed: …]`, `[not on the safe
//! side: …]`, `[joints: …]`, `[redundant force: …]`), so that a
//! structure's results are the same as before the move. What the core
//! says about a member whatever method checks it (kept active, an
//! unbraced crossing, eccentric ends) is still added by OpenOHL.
//!
//! - **Frames**: linear interaction N/N_c + M_y/M_y,c + M_z/M_z,c with the
//!   largest moments along the member, except single angles and lattice
//!   members (a class given) checked for their axial force only unless
//!   `[analysis] single_angle_moments`; SIA 263's stability check
//!   (formulas 50, 62, 63) for frames, eccentric angles and class 4.
//! - **Cables**: tension only. **Tension-only members**: their compression
//!   (never above their buckling load: the solve caps it) against the
//!   member's or section's given compression, else area × yield.
//! - **Redundant members** (`[analysis] redundant_force`): also for the
//!   share of the compression in the member they brace.

use crate::lengths::Worked;
use crate::model::{Analysis, Member, MemberForces, MemberKind, Supported};
use crate::params::gamma_m1;
use crate::sia263::{self, Moments};
pub use ohl_lattice_common::check::{
    ANGLE_MOMENTS_SAID, ASSUMED, BOWED, JOINTS, LIMIT_EXCEEDED, MemberUsage, NO_YIELD,
    NO_YIELD_COMPRESSION, NOT_SAFE, REDUNDANT_FORCE, SLACK_NO_COMPRESSION, axial_member,
    euler_load, is_single_angle, limit_mark, moments_along, shifted, usage_order,
};
use ohl_lattice_common::check::{
    axial_alone, axial_and_bending, bending_left_out, bending_without_resistance, bent,
    elastic_compression, marks, moment_resistances, no_second_moment, no_yield_compression,
    not_safe_mark, slack, tension_only_compression,
};

/// The member's usage in one case: its own forces `f`, and — a redundant
/// member with the check on — its nominal force (`supported`: the member
/// it braces, else why not found). `worked`: its buckling lengths worked
/// out from its bracing in this case (none: its own, or assumed).
#[allow(clippy::too_many_arguments)]
pub fn member_usage(
    analysis: &Analysis,
    m: &Member,
    f: &MemberForces,
    partner_axial: Option<f64>,
    kept_active: bool,
    strength: f64,
    supported: Option<Result<Supported, String>>,
    worked: Option<&Worked>,
) -> MemberUsage {
    ohl_lattice_common::check::member_usage(analysis, m, f, &supported, |f| {
        usage_of(analysis, m, f, partner_axial, kept_active, strength, worked)
    })
}

/// Whether a crossing partner with the axial force `partner` holds a member
/// with the axial force `own` out of the plane (N, tension positive):
/// Table 13's 0.5 L is "valable seulement dans le cas de barres comprimées
/// et tendues identiques" (its note 2), so the partner's tension is at
/// least the member's compression (2026-12-24; before, any tension).
pub fn partner_holds(partner: f64, own: f64) -> bool {
    partner > 0.0 && partner >= -own
}

/// Usage of member `m` under forces `f` (its own, or a piece's).
fn usage_of(
    analysis: &Analysis,
    m: &Member,
    f: &MemberForces,
    partner_axial: Option<f64>,
    kept_active: bool,
    strength: f64,
    worked: Option<&Worked>,
) -> MemberUsage {
    let s = &m.section;
    if let Some(u) = slack(analysis, m, f) {
        return u;
    }
    let n = f.axial;
    let kn = |x: f64| x / 1000.0;
    let partner = partner_axial.map(|p| partner_holds(p, n));
    // The design method's capacities (none: the simple check).
    let mut stability = None;
    let asce = match s.yield_strength {
        None => None,
        Some(_) => {
            let (c, st) = sia263::capacity_worked(m, partner, worked);
            stability = st;
            Some(c)
        }
    };
    let mut assumed: &[String] = &[];
    let mut joints: &[String] = &[];
    let mut extra = String::new();
    if s.yield_strength.is_none() {
        extra = format!(" ({NO_YIELD})");
    }
    // Axial: (ratio, words).
    let axial: Option<(f64, String)> = if n >= 0.0 {
        match (
            m.capacity_tension,
            asce.as_ref().and_then(|c| c.tension.as_ref()),
        ) {
            (Some(cap), _) => Some((
                n / (strength * cap),
                format!("tension {:.1} kN of {:.1} kN (given)", kn(n), kn(cap)),
            )),
            (None, Some((cap, what))) if m.kind != MemberKind::Cable => {
                assumed = asce.as_ref().map_or(&[][..], |c| &c.tension_assumed[..]);
                joints = asce.as_ref().map_or(&[][..], |c| &c.joints[..]);
                // The bolts' distances below the least of Table 16 are a
                // limit in tension too (2026-12-21).
                let at_ends: Vec<&str> = asce
                    .iter()
                    .filter_map(|c| c.limit.as_deref())
                    .flat_map(|l| l.split("; "))
                    .filter(|l| l.contains("Table 16"))
                    .collect();
                if !at_ends.is_empty() {
                    extra = limit_mark(&at_ends.join("; "));
                }
                Some((
                    n / (strength * cap),
                    format!("tension {:.1} kN of {:.1} kN ({what})", kn(n), kn(*cap)),
                ))
            }
            _ => s
                .tension
                .or(s.yield_strength.map(|y| y * s.area))
                .map(|cap| {
                    (
                        n / (strength * cap),
                        format!("tension {:.1} kN of {:.1} kN", kn(n), kn(cap)),
                    )
                }),
        }
    } else if m.kind == MemberKind::Cable {
        Some((0.0, "slack".into()))
    } else if m.kind == MemberKind::Tension && !kept_active {
        match tension_only_compression(m, f, strength) {
            Ok(axial) => Some(axial),
            Err(none) => return none,
        }
    } else if let Some(cap) = m.capacity_compression {
        Some((
            -n / (strength * cap),
            format!("compression {:.1} kN of {:.1} kN (given)", kn(-n), kn(cap)),
        ))
    } else if let Some(why) = asce.as_ref().and_then(|c| c.refused.as_ref()) {
        // No resistance by the code: refused, never another rule's
        // (2026-12-21; before, elastic buckling without a word).
        Some((
            f64::INFINITY,
            format!(
                "compression {:.1} kN: refused — {why}, no resistance to compare with; give a \
                 thicker wall, or the member's allowable compression",
                kn(-n)
            ),
        ))
    } else if let Some(c) = &asce
        && let Some((cap, what)) = &c.compression
    {
        assumed = &c.compression_assumed;
        joints = &c.joints;
        if let Some(l) = &c.limit {
            extra = limit_mark(l);
        }
        Some((
            -n / (strength * cap),
            format!(
                "compression {:.1} kN of {:.1} kN ({what})",
                kn(-n),
                kn(*cap)
            ),
        ))
    } else {
        elastic_compression(m, n, strength)
    };
    let (mut suffix, mut not_safe_notes) = marks(extra, joints, assumed);
    // Any member checked for its axial force alone: its bending between
    // its joints from the loads along it (its own weight, member wind,
    // ice), said when it would add.
    let caps = moment_resistances(s, gamma_m1());
    not_safe_notes.extend(bending_left_out(analysis, m, f, strength, caps));
    not_safe_notes.extend(no_yield_compression(m, n));
    if m.kind == MemberKind::Truss || m.kind == MemberKind::Frame || kept_active {
        not_safe_notes.extend(no_second_moment(m, n));
    }
    // A cable against A·f_y: no rule of the code for it (2026-12-21).
    if m.kind == MemberKind::Cable && n > 0.0 && m.capacity_tension.is_none() && s.tension.is_none()
    {
        not_safe_notes.push(
            "a cable against its area times its yield strength, its breaking strength not checked \
             (no rule for cables here): give its allowable tension"
                .to_owned(),
        );
    }
    not_safe_notes.extend(uncovered_clauses(analysis, m, f, strength));
    suffix.push_str(&not_safe_mark(&not_safe_notes));
    // SIA 263: compression with the bending of an eccentric connection,
    // class 4 and frames by the stability check (formulas 50, 62, 63) and
    // the section's (44, 54, 60), the larger of it and the axial one (the
    // connection's). A resistance given on the member takes the place of
    // the code's in it (2026-12-24; before, the plain sum below).
    if let Some(st) = &stability {
        let given = if n < 0.0 {
            m.capacity_compression
        } else {
            m.capacity_tension
        };
        if bent(analysis, m, f) || (n < 0.0 && given.is_none() && (st.eccentric || st.class == 4)) {
            let moments = if bent(analysis, m, f) {
                sia263::frame_moments(st, f)
            } else {
                Moments::default()
            };
            let (u, words) = match given {
                Some(cap) => st.with_given(n < 0.0, cap).usage(n, moments, strength),
                None => st.usage(n, moments, strength),
            };
            let (u, mut words) = match &axial {
                // (The larger; one that is not a number is the worst, never
                // the other one in its place: 2026-12-26.)
                Some((ua, wa)) if *ua >= u || ua.is_nan() => (*ua, wa.clone()),
                _ => (u, words),
            };
            words.push_str(&suffix);
            return MemberUsage {
                usage: Some(u),
                governs: words,
            };
        }
    }
    let axial = axial.map(|(u, mut words)| {
        words.push_str(&suffix);
        (u, words)
    });
    if !bent(analysis, m, f) {
        return axial_alone(axial);
    }
    // Left: no yield strength, no second moments, or a round tube of class
    // 4. The largest moments along it, not only at its ends, against f_y W /
    // γ_M1 (2026-12-24; before, without γ_M1).
    axial_and_bending(axial, f, strength, caps)
}

/// The clauses that apply to member `m` under its forces `f` but are not
/// covered (2026-11-08): each named, for the member's `[not on the safe
/// side: …]`; a resistance given on the member (`capacity_compression`)
/// covers the compression clauses.
///
/// - a compressed built-up member (two angles, a star or cross of angles,
///   two channels): its battens and connectors (SIA 263 5.5), each part
///   buckling between them;
/// - a frame: its shear and torsion (SIA 263 5.1.4, 5.1.7), when the
///   shear reaches 1 % of A·f_y/√3 (the torsion given with it).
fn uncovered_clauses(
    analysis: &Analysis,
    m: &Member,
    f: &MemberForces,
    strength: f64,
) -> Vec<String> {
    use ohl_sections::Shape;
    let s = &m.section;
    if m.kind == MemberKind::Cable {
        return Vec::new();
    }
    let shape = s.profile.as_ref().map(|p| &p.shape);
    let compressed = f.axial < 0.0 && m.capacity_compression.is_none();
    let mut out = Vec::new();
    if compressed
        && matches!(
            shape,
            Some(
                Shape::DoubleAngle { .. }
                    | Shape::StarAngle { .. }
                    | Shape::CrossAngle { .. }
                    | Shape::DoubleChannel { .. }
            )
        )
    {
        out.push(
            "battens and connectors of the built-up member not checked (SIA 263 5.5)".to_owned(),
        );
    }
    if !bent(analysis, m, f) {
        return out;
    }
    // Its bending: what has no resistance to compare with, and what the
    // stability check leaves out (2026-12-24; before, not said).
    let moments = moments_along(f);
    let caps = moment_resistances(s, gamma_m1());
    out.extend(bending_without_resistance(f, caps));
    let major = usize::from(s.iy < s.iz);
    let share = caps[major].map_or(0.0, |c| moments[major] / (strength * c));
    if share >= ANGLE_MOMENTS_SAID {
        match shape {
            None => out.push(
                "lateral-torsional buckling not checked (no library profile: its shape not \
                 known; SIA 263 4.5.2)"
                    .to_owned(),
            ),
            Some(
                Shape::DoubleAngle { .. }
                | Shape::StarAngle { .. }
                | Shape::CrossAngle { .. }
                | Shape::DoubleChannel { .. }
                | Shape::General { .. },
            ) => out.push(
                "lateral-torsional buckling not checked (no rule for this profile; SIA 263 4.5.2)"
                    .to_owned(),
            ),
            Some(Shape::CircularHollow { .. })
                if s.yield_strength
                    .is_some_and(|fy| sia263::class_of(s, fy).is_none()) =>
            {
                out.push(
                    "bending of a round tube of class 4: no resistance by SIA 263, compared with \
                     its elastic one"
                        .to_owned(),
                );
            }
            Some(_) => {}
        }
    }
    let fy = s.yield_strength;
    let e = &f.end_forces;
    let shear = e[1].hypot(e[2]).max(e[7].hypot(e[8]));
    let torsion = e[3].abs().max(e[9].abs());
    if let Some(fy) = fy {
        let cap = s.area * fy / 3f64.sqrt();
        if cap > 0.0 && shear / (strength * cap) >= ANGLE_MOMENTS_SAID {
            out.push(format!(
                "shear {:.1} kN and torsion {:.2} kN m not checked (SIA 263 5.1.4, 5.1.7)",
                shear / 1000.0,
                torsion / 1000.0,
            ));
        }
    }
    out
}
