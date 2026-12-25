// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the SIA 263 check took from OpenOHL's ASCE 10-97 code in the core
//! (`ohl_structures_fe::asce10` before 2026-11-18), copied unchanged: the
//! capacities' record, the bolts at a member's end, and torsional and
//! torsional-flexural buckling by elastic theory.

use crate::model::{Bolts, EndDesign, MemberDesign};
pub use ohl_lattice_common::capacity::{
    proved_planes, torsional_flexural_radius, torsional_radius, torsional_slenderness,
    unheld_lengths,
};

/// The capacities of one member and what they rest on.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Capacity {
    /// Compression capacity, N, and what governs it in words.
    pub compression: Option<(f64, String)>,
    /// Tension capacity, N, and what governs it in words.
    pub tension: Option<(f64, String)>,
    /// The slenderness (the largest λ_K).
    pub kl_r: Option<f64>,
    /// What the compression capacity assumed for missing data, in words.
    pub compression_assumed: Vec<String>,
    /// What the tension capacity assumed for missing data, in words.
    pub tension_assumed: Vec<String>,
    /// Slenderness above the class's limit, in words.
    pub limit: Option<String>,
    /// Why the code gives no compression resistance (the check refuses
    /// the member then; none: it gives one).
    pub refused: Option<String>,
    /// For a member with connections: per end, its conditions and where
    /// each comes from, in words; empty without.
    pub joints: Vec<String>,
}

/// The bolts at one end: what the end's connection gives over the
/// member's (a diameter, hole, shear capacity of the member's only for
/// bolts of the same diameter); with the library's shear capacity with
/// the threads out of the shear plane and whether the threads are in it.
pub fn end_bolts(
    d: &MemberDesign,
    end: Option<&EndDesign>,
    notes: &mut Vec<String>,
) -> Option<(Bolts, Option<f64>, Option<bool>)> {
    let layout = end.and_then(|e| e.holes);
    let member = d.bolts.map(|mut b| {
        if layout.is_some() {
            b.holes = layout;
        }
        (b, None, None)
    });
    let Some(e) = end else {
        return member;
    };
    if e.continuous {
        notes.push("continuous through the joint: no connection to check".into());
        return None;
    }
    let Some(own) = e.bolts else {
        if let Some(k) = &e.kind
            && k != "bolted"
        {
            notes.push(format!("{k}: no bolts, the connection not checked"));
            return None;
        }
        return member;
    };
    let Some(diameter) = own.diameter else {
        notes.push("bolt diameter unknown: the member's bolts".into());
        return member;
    };
    let same = d.bolts.filter(|b| (b.diameter - diameter).abs() < 1e-9);
    let b = Bolts {
        diameter,
        hole: own.hole.or(same.and_then(|b| b.hole)),
        count: own.count,
        shear_planes: {
            let worked = e.planes.as_ref();
            if let (Some(g), Some((w, why))) = (own.shear_planes, worked)
                && g != *w
            {
                notes.push(format!("shear planes: {g} given ({w} worked out: {why})"));
            }
            // A splice's covers, and two planes the plies prove (two
            // plates, a plate in a built-up member's gap: O49 stage 1b,
            // 2026-11-27, OpenOHL's `member_ends::proved_planes`), count
            // over the member's design data (they are the end's own); a
            // lap's one plane only where nothing else says (as before: the
            // member's, else 1). The member's differing: said.
            let proved = worked.filter(|w| proved_planes(e.onto.as_ref(), w.0));
            if let (None, Some((w, why)), Some(m)) = (own.shear_planes, proved, d.bolts)
                && m.shear_planes != *w
            {
                notes.push(format!(
                    "shear planes: {} in the member's design data, {w} worked out ({why}): the \
                     worked out taken",
                    m.shear_planes
                ));
            }
            own.shear_planes
                .or(proved.map(|w| w.0))
                .or(d.bolts.map(|b| b.shear_planes))
                .or(worked.map(|w| w.0))
                .unwrap_or(1)
        },
        shear_capacity: own.shear_capacity.or(same.and_then(|b| b.shear_capacity)),
        ultimate: own.ultimate.or(d.bolts.and_then(|b| b.ultimate)),
        holes: layout.or(d.bolts.and_then(|b| b.holes)),
        grade: own.grade.or(same.and_then(|b| b.grade)),
    };
    Some((b, own.shear_capacity_shank, own.threads_in_shear))
}
