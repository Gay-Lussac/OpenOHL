// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! O44 L34, question 44 (decided 2026-12-04): **built-up members and the
//! gusset between their angles**.
//!
//! A member of two angles back to back holds a gusset in the gap between
//! its angles: a plate between the angles of a member running on through
//! the joint (L15), or the plate its own end is bolted onto, one angle on
//! each face — the end **astride** the gusset. The gusset takes the
//! detailing practice's thickness as every other plate does; a section's
//! gap is often not a gusset's thickness (on imported sections it is
//! fitted to the section's properties), so **at the joint** the two angles
//! are taken as far apart as the gusset is thick, whatever the section's
//! gap — said in the notes, with the proposal to give the section its real
//! gap. The section's properties and the analysis are not touched.
//!
//! Two views do it, the same in the plan and in the joint details:
//!
//! - [`spread`]: the member's profile with its two angles moved apart
//!   about the middle of their gap;
//! - [`single_view`]: an end astride a gusset read as **one of its
//!   angles** — the one whose legs run along the section's own axes — so
//!   that everything a single angle's end has (its seat on the plate, its
//!   bolts on its gauge line, its cut, its distances) is worked out for
//!   that angle; the other angle is its mirror image on the plate's other
//!   face, the bolts pass through both. Such an end never bolts directly
//!   onto a member (one angle of two alone would carry it): onto a plate
//!   only ([`is_astride`]).

use crate::joints::{Angle, Arrival, JointDetail, Profile};
use ohl_structures::connections::{TypeConnection, TypePlate};

/// The section's axis (0: y, 1: z) the backs of two angles back to back
/// face along, and the gap between the backs, m; none: another section.
pub(crate) fn backs(q: &Profile) -> Option<(usize, f64)> {
    if q.parts.len() != 2 {
        return None;
    }
    let [a, b] = q.part_angles.as_slice() else {
        return None;
    };
    let across = (0..2).find(|&i| a.towards[i] != b.towards[i])?;
    if a.towards[1 - across] != b.towards[1 - across] {
        return None;
    }
    let gap = (a.heel[across] - b.heel[across]) * a.towards[across];
    (gap > -1e-9).then_some((across, gap.max(0.0)))
}

/// `q` (two angles back to back) with its angles `t` apart, each moved
/// by half the difference away from the middle of their gap; `q` itself
/// where it is another section or its gap is `t` already.
pub(crate) fn spread(q: &Profile, t: f64) -> Profile {
    let Some((across, gap)) = backs(q) else {
        return q.clone();
    };
    if (t - gap).abs() < 1e-9 {
        return q.clone();
    }
    let half = (t - gap) / 2.0;
    let mid = (q.part_angles[0].heel[across] + q.part_angles[1].heel[across]) / 2.0;
    let mut out = q.clone();
    for (k, g) in out.part_angles.iter_mut().enumerate() {
        let by = g.towards[across] * half;
        g.heel[across] += by;
        for p in &mut out.parts[k] {
            p[across] += by;
        }
    }
    // The outer edge: each side of the gap's middle with its angle.
    let side = q.part_angles[0].towards[across];
    for p in &mut out.outline {
        let s = if (p[across] - mid) * side > 0.0 {
            side
        } else {
            -side
        };
        p[across] += s * half;
    }
    out
}

/// `q` (two angles back to back) read as the one of its angles whose legs
/// run along the section's own axes from its heel — [`Profile::angle`]
/// given, the parts kept — and whether that angle's leg at the gap (the
/// one bolted to a gusset) lies along the section's y. None: another
/// section, or neither angle lies so.
pub(crate) fn single_view(q: &Profile) -> Option<(Profile, bool)> {
    let (across, _) = backs(q)?;
    let k = q.part_angles.iter().position(|g| g.towards == [1.0, 1.0])?;
    let g = q.part_angles[k];
    let ext = |i: usize| {
        let (lo, hi) = q.parts[k]
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p[i]), hi.max(p[i]))
            });
        hi - lo
    };
    let mut out = q.clone();
    out.angle = Some(Angle {
        heel: g.heel,
        b: ext(0),
        h: ext(1),
        t: g.t,
        r: g.r,
    });
    // The backs face along `across`: the leg at the gap lies along the
    // other axis.
    Some((out, across == 1))
}

/// Whether `q` is an end astride a gusset as [`single_view`] reads it.
pub(crate) fn is_astride(q: &Profile) -> bool {
    q.angle.is_some() && q.part_angles.len() == 2
}

/// Whether `a`'s end is one astride a gusset ([`is_astride`]).
pub(crate) fn astride_end(a: &Arrival) -> bool {
    a.profile.as_ref().is_some_and(is_astride)
}

/// What is said of a member whose two angles are taken `t` apart at a
/// joint for the gusset `plate` between them, its section giving `gap`.
pub(crate) fn spread_note(plate: &str, t: f64, gap: f64) -> String {
    format!(
        "its two angles are taken {} apart at this joint, astride the gusset {plate} \
         ({} thick: the detailing practice's plate, or the gap it lies in where that is wider), \
         though its section gives a gap of {} — proposed: \
         give the section its real gap (the section's properties and the analysis are not touched)",
        crate::joint_layout::mm_text(t),
        crate::joint_layout::mm_text(t),
        crate::joint_layout::mm_text(gap),
    )
}

/// The joint as the plan takes it (O44 L34, question 44,
/// [`crate::joint_layout::LayoutSettings::gusset_practice`]):
///
/// - every member of two angles back to back **running on** through the
///   joint whose gap is thinner than the gusset the practice gives its
///   legs (`thickness`: the practice's plate thickness for a leg's
///   thickness, none: no listed thickness) with its angles that far apart
///   ([`spread`]) — a plate between its angles (L15) is then that thick;
/// - every member of two angles back to back **ending** at the joint
///   that lies across the gap of a built-up member running on — two
///   angles back to back as above, or two angles in a star, whose gap is
///   the gusset's thickness already —, its own backs in the planes of
///   that member's backs (`crate::joints::host_flange_between`), read as
///   one of its angles ([`single_view`]) — unless another end names it as
///   what it bolts onto (that end is seated on it as it is).
///
/// None: nothing changes (no such member).
pub(crate) fn planner_view(
    j: &JointDetail,
    thickness: impl Fn(f64) -> Option<f64>,
) -> Option<JointDetail> {
    let mut out: Option<JointDetail> = None;
    for (k, a) in j.arrivals.iter().enumerate() {
        let Some(q) = a.profile.as_ref().filter(|q| q.angle.is_none()) else {
            continue;
        };
        let Some((_, gap)) = backs(q) else {
            continue;
        };
        if a.continuous.is_none() {
            continue;
        }
        let t = thickness(q.part_angles[0].t).map_or(gap, |t| t.max(gap));
        if t > gap + 1e-9 {
            out.get_or_insert_with(|| j.clone()).arrivals[k].profile = Some(spread(q, t));
        }
    }
    let hosts: Vec<Arrival> = out
        .as_ref()
        .unwrap_or(j)
        .arrivals
        .iter()
        .filter(|h| {
            // (Two angles back to back, or a star: any built-up member
            // with a gap between its angles' backs —
            // `host_flange_between` finds it.)
            h.continuous.is_some()
                && h.profile
                    .as_ref()
                    .is_some_and(|q| q.angle.is_none() && q.parts.len() >= 2)
        })
        .cloned()
        .collect();
    if hosts.is_empty() {
        return out;
    }
    for (k, a) in j.arrivals.iter().enumerate() {
        let Some(q) = a.profile.as_ref().filter(|q| q.angle.is_none()) else {
            continue;
        };
        if a.continuous.is_some()
            || j.arrivals
                .iter()
                .any(|b| b.onto.value.as_deref() == Some(a.member.as_str()))
        {
            continue;
        }
        let Some((v, leg_y)) = single_view(q) else {
            continue;
        };
        let mut b = a.clone();
        b.profile = Some(v);
        b.leg_y = leg_y;
        if hosts
            .iter()
            .any(|h| crate::joints::host_flange_between(&b, h).is_some())
        {
            out.get_or_insert_with(|| j.clone()).arrivals[k] = b;
        }
    }
    out
}

/// The joint's members as the file's plates ask (the joint details; O44
/// L34, question 44): a member of two angles back to back with a plate
/// `between` its angles, or whose own end is bolted `onto` a plate, with
/// its angles as far apart as the plate is thick where its section's gap
/// is thinner ([`spread`], said in its notes: [`spread_note`]); the end
/// bolted onto a plate read as one of its angles astride it
/// ([`single_view`]). `connection`: the member's connection at the joint.
pub(crate) fn as_written<'a>(
    arrivals: &mut [Arrival],
    plates: &[&TypePlate],
    connection: impl Fn(&str) -> Option<&'a TypeConnection>,
) {
    if plates.is_empty() {
        return;
    }
    for a in arrivals {
        let Some(q) = a.profile.as_ref().filter(|q| q.angle.is_none()) else {
            continue;
        };
        let Some((_, gap)) = backs(q) else {
            continue;
        };
        let onto = connection(&a.member)
            .and_then(|c| c.onto.as_deref())
            .and_then(|o| plates.iter().find(|p| p.id == o));
        // (A plate between lies `on` one piece of a member running on:
        // the piece it runs on into, or that runs on into it, alike.)
        let one_part = |m: &str| {
            m == a.member
                || is_continuous(connection(&a.member), m)
                || is_continuous(connection(m), &a.member)
        };
        let held = plates
            .iter()
            .filter(|p| p.between && p.on.as_deref().is_some_and(one_part))
            .chain(onto)
            .max_by(|x, y| x.thickness.si().total_cmp(&y.thickness.si()));
        let Some(plate) = held else {
            continue;
        };
        let t = plate.thickness.si();
        let mut p = if t > gap + 1e-4 {
            a.notes.push(spread_note(&plate.id, t, gap));
            spread(q, t)
        } else {
            q.clone()
        };
        if onto.is_some()
            && let Some((v, _)) = single_view(&p)
        {
            p = v;
        }
        a.profile = Some(p);
    }
}

/// Whether connection `c` says its member runs on into `m` as one part.
fn is_continuous(c: Option<&TypeConnection>, m: &str) -> bool {
    c.is_some_and(|c| {
        c.kind == Some(ohl_structures::connections::ConnectionKind::Continuous)
            && c.onto.as_deref() == Some(m)
    })
}
