// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! One bolt through two light member ends and the flange between them
//! (O44 L34, 2026-11-29; the owner's answer 2 of 2026-11-28: *"one bolt
//! through two redundants and the host"*; built, in active development,
//! not approved yet).
//!
//! Two member ends at a joint, each with one bolt, lying on the two faces
//! of one flange of the member both bolt onto, their bolts at the same
//! place: **one bolt through three plies** — the first end's leg, the
//! flange, the second end's leg. Each end's connection names the other
//! (`shares_bolt`, structure file version 33,
//! [`ohl_structures::connections::TypeConnection::shares_bolt`]); the
//! automatic joint layout writes it ([`crate::LayoutSettings::shared_bolt`]),
//! a user may give it by hand.
//!
//! What the joint details make of it ([`detail_shared`]):
//!
//! - **One bolt drawn and counted**: the end on the flange's outer face
//!   (else the first by id) draws it — its head on that end's leg, its nut
//!   beyond the other end's leg, its grip through the three plies; the
//!   other end keeps its bolt's place (its layout, its edge distances, its
//!   checks) but draws and counts none ([`crate::Arrival::bolts_with_axes`]).
//! - **Each end keeps its own check**: its own force, its one shear plane
//!   (its own face of the flange: the bolt is sheared at each face by the
//!   force of the end lying there, not by both), its own bearing and
//!   distances. The flange between them carries both forces at the one
//!   hole: the joint checks' group of the bolts onto that member sums the
//!   forces of bolts that are one physical bolt, case by case
//!   (`joint_groups`, the bearing groups) — its bearing under the two
//!   forces' resultant.
//! - **The clash check** takes the bolt as bolted through both ends.
//! - **A mark that no longer holds is void, and said**: the other end not
//!   naming this one, either end without exactly one bolt, the two not
//!   bolting onto the same member, their bolts' axes not opposite, the
//!   bolts apart by more than [`SHARED_SLACK`] across their axis, or of
//!   different sizes — then both ends are drawn, counted and checked each
//!   with its own bolt (two bolts in one place: the clash check shows it).

use ohl_structures::StructureType;

use crate::joints::Arrival;

/// A member end's one bolt shared with another end of the joint (the
/// joint details; `shares_bolt`).
#[derive(Debug, Clone, PartialEq)]
pub struct SharedBolt {
    /// The member whose end at this joint shares the bolt.
    pub with: String,
    /// This end's bolt is the one drawn and counted (its grip through the
    /// three plies); false: the other end's is, this end draws none.
    pub draws: bool,
}

/// How far apart, across their axis, the two ends' bolts may lie as
/// written and still be one bolt, m: a millimetre (the layout writes them
/// to a tenth; less than any hole's clearance). **The program's value**,
/// not a standard's.
pub const SHARED_SLACK: f64 = 0.001;

/// Said in the notes of an end whose `shares_bolt` does not hold.
pub const SHARED_VOID: &str = "not taken as one bolt";

/// The ends of `joint` whose connections give `shares_bolt` paired
/// (`arrivals`: the joint's, their bolts placed and their grips worked
/// out): each pair that holds gets [`Arrival::shares`] and the three
/// plies' grip; one that does not hold is said in both ends' notes and
/// left as two bolts.
pub(crate) fn detail_shared(t: &StructureType, joint: &str, arrivals: &mut [Arrival]) {
    for c in t.connections.iter().filter(|c| c.joint == joint) {
        let Some(o) = c.shares_bolt.as_deref() else {
            continue;
        };
        let (Some(i), Some(k)) = (
            arrivals.iter().position(|a| a.member == c.member),
            arrivals.iter().position(|a| a.member == o),
        ) else {
            if let Some(a) = arrivals.iter_mut().find(|a| a.member == c.member) {
                a.notes.push(format!(
                    "{}: shares_bolt = {o} {SHARED_VOID}: {o} has no end at this joint",
                    c.member
                ));
            }
            continue;
        };
        if arrivals[i].shares.is_some() {
            continue;
        }
        let names_back = t
            .connection(o, joint)
            .and_then(|x| x.shares_bolt.as_deref())
            == Some(c.member.as_str());
        match pair(&arrivals[i], &arrivals[k], names_back) {
            Ok(first_draws) => {
                let (ti, tk) = (arrivals[i].grip[0], arrivals[k].grip[0]);
                arrivals[i].grip[1] += tk;
                arrivals[k].grip[1] += ti;
                arrivals[i].shares = Some(SharedBolt {
                    with: o.to_owned(),
                    draws: first_draws,
                });
                arrivals[k].shares = Some(SharedBolt {
                    with: c.member.clone(),
                    draws: !first_draws,
                });
            }
            Err(why) => {
                // (Said once per end; the other end's own connection says
                // it again from its side only where this one is void too.)
                let text = format!(
                    "{}: shares_bolt = {o} {SHARED_VOID}: {why} — drawn, counted and checked as \
                     two bolts",
                    c.member
                );
                if !arrivals[i].notes.contains(&text) {
                    arrivals[i].notes.push(text);
                }
            }
        }
    }
}

/// Ends `a` and `b` share one bolt as drawn: whether `a` draws it (the
/// end on the flange's outer face, else the first by id); else why not.
fn pair(a: &Arrival, b: &Arrival, names_back: bool) -> Result<bool, String> {
    if !names_back {
        return Err(format!(
            "{}'s end here does not name {} the same way",
            b.member, a.member
        ));
    }
    for e in [a, b] {
        if e.bolt_points.len() != 1 || !e.other_points.is_empty() {
            return Err(format!(
                "{} has {} bolts placed here, not one",
                e.member,
                e.bolt_points.len() + e.other_points.len()
            ));
        }
    }
    let (Some(ha), Some(hb)) = (a.onto.value.as_deref(), b.onto.value.as_deref()) else {
        return Err("what they bolt onto is not known".to_owned());
    };
    if ha != hb {
        return Err(format!(
            "they bolt onto different parts ({ha} and {hb})"
        ));
    }
    let (Some(da), Some(db)) = (a.bolts.value.as_ref(), b.bolts.value.as_ref()) else {
        return Err("their bolts are not known".to_owned());
    };
    if (da.diameter - db.diameter).abs() > 1e-6 {
        return Err(format!(
            "their bolts differ (M{:.0} and M{:.0})",
            da.diameter * 1000.0,
            db.diameter * 1000.0
        ));
    }
    if let (Some(ga), Some(gb)) = (&da.grade, &db.grade)
        && !ga.eq_ignore_ascii_case(gb)
    {
        return Err(format!("their bolts' grades differ ({ga} and {gb})"));
    }
    let unit = |v: [f64; 3]| {
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-12);
        [v[0] / n, v[1] / n, v[2] / n]
    };
    let dot = |p: [f64; 3], q: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let (na, nb) = (unit(a.bolt_axis), unit(b.bolt_axis));
    if dot(na, nb) > -0.98 {
        return Err(
            "they do not lie on the two faces of one flange (their bolts' axes are not opposite)"
                .to_owned(),
        );
    }
    let (pa, pb) = (a.bolt_points[0], b.bolt_points[0]);
    let d = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
    let along = dot(d, na);
    let across = [
        d[0] - along * na[0],
        d[1] - along * na[1],
        d[2] - along * na[2],
    ];
    let off = dot(across, across).sqrt();
    if off > SHARED_SLACK {
        return Err(format!(
            "their bolts lie {:.1} mm apart across their axis (at most {:.0} mm)",
            off * 1000.0,
            SHARED_SLACK * 1000.0
        ));
    }
    // The flange between them: the two faces what the bolts clamp apart
    // (each end's bolt is placed on its own face of it).
    let flange = a.grip[1];
    if (along.abs() - flange).abs() > SHARED_SLACK + 0.5 * flange {
        return Err(format!(
            "their faces lie {:.1} mm apart, the flange between them is {:.1} mm thick",
            along.abs() * 1000.0,
            flange * 1000.0
        ));
    }
    let outside = |e: &Arrival| e.sits.value == Some(crate::Face::Outside);
    Ok(match (outside(a), outside(b)) {
        (true, false) => true,
        (false, true) => false,
        _ => a.member <= b.member,
    })
}

/// Where the one bolt end `a` of joint `j` shares lies as drawn, where the
/// other end of the pair draws it (its place on that end's face of the
/// flange); none: `a` draws its own bolts.
pub(crate) fn drawn_at(j: &crate::joints::JointDetail, a: &Arrival) -> Option<[f64; 3]> {
    let s = a.shares.as_ref().filter(|s| !s.draws)?;
    j.arrivals
        .iter()
        .find(|b| b.member == s.with)
        .and_then(|b| b.bolt_points.first().copied())
}
