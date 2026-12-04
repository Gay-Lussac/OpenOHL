// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! One row of holding bolts through two plates and the flange between
//! them (O44 L34, 2026-12-04; the decision of that day on open question
//! 49, form (a): *one row of holding bolts through plate, flange and
//! plate where the two plates lie on the two faces of one flange*; built,
//! in active development, not approved yet).
//!
//! Two plates of a joint, each with bolts of its own onto the same member
//! (`[plate.leg_bolts]`), one on the outer and one on the inner face of
//! the same flange, their bolts at the same places: **one row of bolts
//! through three plies** — the inner plate, the flange, the outer plate.
//! No mark in the file says so: the two plates' own bolts are given at
//! the same places (the automatic joint layout writes them so,
//! [`crate::LayoutSettings::hold_shared`]; a user may give them by hand),
//! and the joint details find the pair (`detail_shared_holds`).
//!
//! What the joint details make of it:
//!
//! - **One row drawn and counted**: the plate on the flange's outer face
//!   draws it — the bolts' heads beyond the inner plate, their nuts beyond
//!   the outer one, their grip through the three plies; the inner plate
//!   keeps its bolts' places (its outline round them, its edge distances,
//!   its checks) but draws and counts none
//!   ([`crate::Arrival::bolts_with_axes`]).
//! - **Each plate keeps its own check**: its holding bolts with its own
//!   members' forces and one shear plane — its own face of the flange: a
//!   bolt through the three plies is sheared at each face by the force of
//!   the plate lying there, not by both. The flange between them carries
//!   both plates' forces at the one hole: the joint checks' group of the
//!   bolts onto that member sums what bolts in one hole carry, case by
//!   case (`joint_groups`, the bearing groups) — its bearing under the
//!   two forces' resultant.
//! - **The clash check** takes each bolt as bolted through both plates.
//! - **What is not such a pair stays two rows**: bolts onto different
//!   members, of different sizes, a different number of them, one of them
//!   more than [`crate::shared_bolt::SHARED_SLACK`] from every bolt of the
//!   other across their axis, or both plates on the same face — each
//!   plate then draws, counts and checks its own bolts (two bolts in one
//!   place: the clash check shows it).

use ohl_core::geometry::vec3::{dot, norm, scale, sub};

use crate::joints::{Arrival, JointDetail, PlateDetail};
use crate::shared_bolt::{SHARED_SLACK, SharedBolt};

/// Whether plate `p`, with its own bolts `l` onto a member, lies on the
/// inner face of that member's flange (beyond the flange from the bolts'
/// places on its outer face, towards their heads); none: no outline.
fn inner(p: &PlateDetail, l: &Arrival) -> Option<bool> {
    let (q, at) = (p.outline.first()?, l.bolt_points.first()?);
    Some(dot(sub(*q, *at), l.bolt_axis) > l.grip[0] / 2.0)
}

/// Whether plates `a` and `b` share their holding bolts (module docs):
/// `Some(true)` where `a` is the one on the outer face (it draws them).
fn pair(a: &PlateDetail, b: &PlateDetail) -> Option<bool> {
    let (la, lb) = (a.leg_bolts.as_deref()?, b.leg_bolts.as_deref()?);
    if la.shares.is_some() || lb.shares.is_some() || la.member != lb.member {
        return None;
    }
    let (da, db) = (la.bolts.value.as_ref()?, lb.bolts.value.as_ref()?);
    if (da.diameter - db.diameter).abs() > 1e-6
        || la.bolt_points.is_empty()
        || la.bolt_points.len() != lb.bolt_points.len()
        || dot(la.bolt_axis, lb.bolt_axis).abs() < 0.99
    {
        return None;
    }
    let same = |q: &[f64; 3]| {
        lb.bolt_points.iter().any(|x| {
            let v = sub(*q, *x);
            norm(sub(v, scale(la.bolt_axis, dot(v, la.bolt_axis)))) <= SHARED_SLACK
        })
    };
    if !la.bolt_points.iter().all(same) {
        return None;
    }
    match (inner(a, la)?, inner(b, lb)?) {
        (false, true) => Some(true),
        (true, false) => Some(false),
        _ => None,
    }
}

/// The plates of a joint whose own bolts are one row through both and the
/// flange between them (module docs): each pair gets
/// [`Arrival::shares`] on its bolts onto the member (`with`: the other
/// plate), the outer plate's bolts their grip through the three plies.
pub(crate) fn detail_shared_holds(plates: &mut [PlateDetail]) {
    for i in 0..plates.len() {
        for k in i + 1..plates.len() {
            let Some(first_outer) = pair(&plates[i], &plates[k]) else {
                continue;
            };
            let (o, n) = if first_outer { (i, k) } else { (k, i) };
            let (t_inner, id_o, id_n) = (
                plates[n].thickness,
                plates[o].id.clone(),
                plates[n].id.clone(),
            );
            if let Some(l) = plates[o].leg_bolts.as_deref_mut() {
                l.grip[0] += t_inner;
                l.shares = Some(SharedBolt {
                    with: id_n,
                    draws: true,
                    stacked: false,
                });
            }
            if let Some(l) = plates[n].leg_bolts.as_deref_mut() {
                l.shares = Some(SharedBolt {
                    with: id_o,
                    draws: false,
                    stacked: false,
                });
            }
        }
    }
}

/// The plate whose own bolts plate `plate`'s are too (the other plate of
/// the pair on the flange's other face); none: its bolts are its own.
pub(crate) fn partner<'a>(plates: &'a [PlateDetail], plate: &str) -> Option<&'a str> {
    plates
        .iter()
        .find(|p| p.id == plate)?
        .leg_bolts
        .as_deref()?
        .shares
        .as_ref()
        .map(|s| s.with.as_str())
}

/// Where the bolt at `q` of the holding bolts `l` (a plate's own bolts
/// onto a member, shared with another plate of joint `j`) lies as the
/// plate that draws the row has it; none: `l` draws its own, or is not
/// shared.
pub(crate) fn drawn_at(j: &JointDetail, l: &Arrival, q: [f64; 3]) -> Option<[f64; 3]> {
    let s = l.shares.as_ref().filter(|s| !s.draws && !s.stacked)?;
    let other = j
        .plates
        .iter()
        .find(|p| p.id == s.with)?
        .leg_bolts
        .as_deref()?;
    other.bolt_points.iter().copied().find(|x| {
        let v = sub(q, *x);
        norm(sub(v, scale(l.bolt_axis, dot(v, l.bolt_axis)))) <= SHARED_SLACK
    })
}
