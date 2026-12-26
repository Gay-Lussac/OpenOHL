// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A member's usage by ASCE 10-97 under its forces in one load case:
//! OpenOHL's core check (`ohl_structures_fe::check`, before 2026-11-18)
//! for the ASCE 10-97 method, moved with the code unchanged — what governs
//! in the same words, the same marks (`[assumed: …]`, `[not on the safe
//! side: …]`, `[joints: …]`, `[redundant force: …]`), so that a
//! structure's results are the same as before the move. What the core
//! says about a member whatever method checks it (kept active, an
//! unbraced crossing, eccentric ends) is still added by OpenOHL.
//!
//! - **Frames**: linear interaction N/N_c + M_y/M_y,c + M_z/M_z,c with the
//!   largest moments along the member, except single angles and lattice
//!   members (a class given) checked for their axial force only unless
//!   `[analysis] single_angle_moments`.
//! - **No yield strength**: the simple check (Euler buckling, gross
//!   yield), said (`no yield strength: simple check`).
//! - **Cables**: tension only. **Tension-only members**: their compression
//!   (never above their buckling load: the solve caps it) against the
//!   member's or section's given compression, else area × yield.
//! - **Redundant members** (`[analysis] redundant_force`): also for the
//!   share of the compression in the member they brace.

use crate::asce10;
use crate::lengths::Worked;
use crate::model::{Analysis, Member, MemberForces, MemberKind, Supported};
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

/// The share of a guy's breaking strength its design tension may reach
/// (ASCE 10-97 3.10.5).
pub const GUY_SHARE: f64 = 0.65;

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

/// Whether a crossing partner of axial force `partner` holds a member of
/// axial force `own` (tension positive) out of its plane: in tension of
/// at least [`crate::lengths::CROSSING_TENSION`] of the member's
/// compression (ASCE 10-97 Appendix B, Example 7); a member not in
/// compression: any tension.
pub fn partner_holds(partner: f64, own: f64) -> bool {
    partner > 0.0 && partner >= crate::lengths::CROSSING_TENSION * (-own).max(0.0)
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
    let asce = s
        .yield_strength
        .map(|_| asce10::capacity_worked(m, partner, worked));
    let mut assumed: &[String] = &[];
    let mut joints: &[String] = &[];
    let mut extra = String::new();
    // The bending of bolts beyond the leg's centre line taken: what it
    // leaves out, said (2026-11-25).
    let mut beyond_said: Option<String> = None;
    if s.yield_strength.is_none() {
        extra = format!(" ({NO_YIELD})");
    }
    // A guy (3.10.5, 2026-12-21): at most 0.65 of its breaking strength,
    // the material's ultimate strength on its area; not given, said.
    let mut guy_note: Option<String> = None;
    if m.kind == MemberKind::Cable && n > 0.0 && s.ultimate.is_none() {
        guy_note = Some(
            "a guy's limit of 0.65 of its breaking strength (ASCE 10-97 3.10.5) not checked: \
             give its material's ultimate strength"
                .to_owned(),
        );
    }
    // Axial: (ratio, words).
    let axial: Option<(f64, String)> = if m.kind == MemberKind::Cable
        && n >= 0.0
        && let Some(fu) = s.ultimate
        && let limit = GUY_SHARE * fu * s.area
        && m.capacity_tension
            .or(s.tension)
            .or(s.yield_strength.map(|y| y * s.area))
            .is_none_or(|cap| limit < cap)
    {
        Some((
            n / (strength * limit),
            format!(
                "tension {:.1} kN of {:.1} kN (0.65 of its breaking strength, ASCE 10-97 3.10.5)",
                kn(n),
                kn(limit)
            ),
        ))
    } else if n >= 0.0 {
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
    } else if let Some(c) = &asce
        && let Some((cap, what)) = &c.compression
    {
        assumed = &c.compression_assumed;
        joints = &c.joints;
        if let Some(l) = &c.limit {
            extra = limit_mark(l);
        }
        let axial = -n / (strength * cap);
        // The bolts' centroid beyond the connected leg's centre line
        // (C3.7.4's due consideration, 2026-11-25): the extra bending
        // added, amplified (Eq. 3.12-1's form, C_m 1).
        match c.beyond_centre.as_ref().filter(|_| n < 0.0) {
            Some(b) => {
                let bend = b.usage(-n, strength);
                beyond_said = Some(
                    "lateral-torsional buckling of the angle under the bending of its bolts \
                     beyond the leg's centre line not checked (ASCE 10-97 3.14.8, a \
                     rule for equal legs, not built), so a long angle's bending capacity can be lower than F_y·W"
                        .to_owned(),
                );
                Some((
                    axial + bend,
                    format!(
                        "compression {:.1} kN of {:.1} kN ({what}) + {:.0} % the bending of its \
                         bolts' centroid beyond the connected leg's centre line {} (C3.7.4: \
                         P·Δe about the principal axes, × 1/(1 − P/P_e), P_e {:.1} kN; Eq. \
                         3.12-1, C_m 1)",
                        kn(-n),
                        kn(*cap),
                        bend * 100.0,
                        b.at,
                        kn(b.euler)
                    ),
                ))
            }
            None => Some((
                axial,
                format!(
                    "compression {:.1} kN of {:.1} kN ({what})",
                    kn(-n),
                    kn(*cap)
                ),
            )),
        }
    } else {
        elastic_compression(m, n, strength)
    };
    let (mut suffix, mut not_safe_notes) = marks(extra, joints, assumed);
    // A single angle's end moments, left out of its check (ASCE 10-97's
    // curves take the connection's eccentricity), said when they would
    // add to its usage. Likewise any member checked for its axial force
    // alone: its bending between its joints from the loads along it (its
    // own weight, member wind, ice), said when it would add.
    let caps = moment_resistances(s, 1.0);
    not_safe_notes.extend(bending_left_out(analysis, m, f, strength, caps));
    if bent(analysis, m, f) {
        not_safe_notes.extend(bending_without_resistance(f, caps));
    }
    not_safe_notes.extend(no_yield_compression(m, n));
    if m.kind == MemberKind::Truss || m.kind == MemberKind::Frame || kept_active {
        not_safe_notes.extend(no_second_moment(m, n));
    }
    not_safe_notes.extend(guy_note);
    not_safe_notes.extend(uncovered_clauses(analysis, m, f, strength));
    not_safe_notes.extend(beyond_said);
    suffix.push_str(&not_safe_mark(&not_safe_notes));
    let axial = axial.map(|(u, mut words)| {
        words.push_str(&suffix);
        (u, words)
    });
    if !bent(analysis, m, f) {
        return axial_alone(axial);
    }
    // The largest moments along it, not only at its ends.
    axial_and_bending(axial, f, strength, caps)
}

/// The clauses of ASCE 10-97 that apply to member `m` under its forces
/// `f` but are not covered by the program (2026-11-08): each named, for
/// the member's `[not on the safe side: …]`; a resistance given on the
/// member (`capacity_compression`) covers the compression clauses.
///
/// - a compressed tube, channel or I section: its elements' effective
///   widths (3.9.3) are not applied;
/// - a compressed built-up member (two angles, a star or cross of angles,
///   two channels): its stitch bolts (3.11), each part buckling between
///   them;
/// - a frame checked with its moments: compression with bending by the
///   linear sum, without the amplification and C_m (3.12, 3.13); an I
///   section, channel or two channels bent about its major axis:
///   lateral-torsional buckling (3.14);
/// - a frame: its shear and torsion (3.15), when the shear reaches 1 % of
///   A·f_y/√3 (the torsion given with it).
///
/// Each only above 1 % of the member's capacity where a share can be
/// worked out (the moments, the shear), as the moments' notes.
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
                Shape::Channel { .. }
                    | Shape::ISection { .. }
                    | Shape::RectangularHollow { .. }
                    | Shape::CircularHollow { .. }
                    | Shape::PolygonalHollow { .. }
                    | Shape::DoubleChannel { .. }
            )
        )
    {
        out.push("effective widths of its elements not applied (ASCE 10-97 3.9.3)".to_owned());
    }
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
        out.push("stitch bolts of the built-up member not checked (ASCE 10-97 3.11)".to_owned());
    }
    let frame =
        shifted(m, f) || (m.is_frame() && !(axial_member(m) && !analysis.single_angle_moments));
    if !frame {
        return out;
    }
    let fy = s.yield_strength;
    let [my, mz] = moments_along(f);
    let cap_y = s.moment_y.or(s.wy.zip(fy).map(|(w, y)| w * y));
    let cap_z = s.moment_z.or(s.wz.zip(fy).map(|(w, y)| w * y));
    let share = |mo: f64, cap: Option<f64>| cap.map_or(0.0, |c| mo / (strength * c));
    if f.axial < 0.0 && share(my, cap_y) + share(mz, cap_z) >= ANGLE_MOMENTS_SAID {
        out.push(
            "compression with bending by the linear sum, without the amplification and C_m \
             (ASCE 10-97 3.12, 3.13)"
                .to_owned(),
        );
    }
    // An open section bent about an axis it can buckle sideways from
    // (2026-12-24: angles, their built-ups, sections of given values too,
    // and about z where that is the major axis; before, not said).
    let major = if s.iy >= s.iz {
        share(my, cap_y)
    } else {
        share(mz, cap_z)
    };
    match shape {
        Some(Shape::ISection { .. } | Shape::Channel { .. } | Shape::DoubleChannel { .. })
            if major >= ANGLE_MOMENTS_SAID =>
        {
            out.push("lateral-torsional buckling not checked (ASCE 10-97 3.14)".to_owned());
        }
        Some(Shape::EqualAngle { .. } | Shape::UnequalAngle { .. })
            if share(my, cap_y) + share(mz, cap_z) >= ANGLE_MOMENTS_SAID =>
        {
            out.push(
                "lateral-torsional buckling not checked (ASCE 10-97 3.14; 3.14.8 for equal legs)"
                    .to_owned(),
            );
        }
        Some(Shape::DoubleAngle { .. } | Shape::StarAngle { .. } | Shape::CrossAngle { .. })
            if major >= ANGLE_MOMENTS_SAID =>
        {
            out.push("lateral-torsional buckling not checked (ASCE 10-97 3.14)".to_owned());
        }
        None | Some(Shape::General { .. }) if major >= ANGLE_MOMENTS_SAID => out.push(
            "lateral-torsional buckling not checked (the section's shape not known; ASCE 10-97 \
             3.14)"
                .to_owned(),
        ),
        _ => {}
    }
    let e = &f.end_forces;
    let shear = e[1].hypot(e[2]).max(e[7].hypot(e[8]));
    let torsion = e[3].abs().max(e[9].abs());
    if let Some(fy) = fy {
        let cap = s.area * fy / 3f64.sqrt();
        if cap > 0.0 && shear / (strength * cap) >= ANGLE_MOMENTS_SAID {
            out.push(format!(
                "shear {:.1} kN and torsion {:.2} kN m not checked (ASCE 10-97 3.15)",
                shear / 1000.0,
                torsion / 1000.0,
            ));
        }
    }
    out
}
