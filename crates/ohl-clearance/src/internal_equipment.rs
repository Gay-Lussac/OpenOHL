// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The equipment fixed to a structure (`[[equipment]]` of its type,
//! [`ohl_structures::equipment`]) in the internal clearances (2026-12-28).
//!
//! [`place`] puts each piece beside the members of its structure's body, as
//! OHL-Structure and the 3D view draw it: its box about its middle, square to
//! the structure's axes, turned with the structure and raised with its
//! extension; and a rod from its middle to its joint, or to the pole's axis,
//! where its middle is not there. The check measures to them as to a member:
//! to the box's surface, to the rod's centre line.
//!
//! What is not known is said ([`place`]'s notes): whether a piece is live
//! (each is taken as earthed), the size of what holds it, the size of a piece
//! without one (measured to its middle), the place of a piece at a joint that
//! is not one of its type's own (not measured to: NOT CHECKED).

use std::collections::{BTreeMap, HashMap};

use ohl_line::Line;
use ohl_structures::equipment::{box_edges, box_ends, box_faces};
use ohl_structures::structures::to_global;
use ohl_structures::{StructureLibrary, StructureType};

use crate::internal::{BodyMember, StructureBody, first_ten};

/// The name of piece `k` (from 0) of `t` in the results: `equipment Antenna`,
/// without a name of its own `equipment 2`.
fn name(t: &StructureType, k: usize) -> String {
    let e = &t.equipment[k];
    match e.label.as_deref().is_some_and(|l| !l.trim().is_empty()) {
        true => format!("equipment {}", e.name(k)),
        false => e.name(k),
    }
}

/// The equipment of a structure type, in its own axes.
#[derive(Default)]
struct OfType {
    /// The boxes and rods.
    parts: Vec<BodyMember>,
    /// The names of the pieces measured to, of those of them without a size,
    /// and of those whose place is not known.
    placed: Vec<String>,
    sizeless: Vec<String>,
    lost: Vec<String>,
}

impl OfType {
    fn of(t: &StructureType) -> Self {
        let mut out = Self::default();
        for (k, e) in t.equipment.iter().enumerate() {
            let id = Some(name(t, k));
            let Some(at) = t.equipment_place(e) else {
                out.lost.push(e.name(k));
                continue;
            };
            out.placed.push(e.name(k));
            let joint = e.joint.as_deref().and_then(|j| t.joint_place(j));
            let axis = t.pole.is_some().then_some([0.0, 0.0, at[2]]);
            let held = joint.or(axis).filter(|p| *p != at);
            if let Some(size) = e.box_size() {
                let ends = box_ends(at, size);
                out.parts.push(BodyMember {
                    id: id.clone(),
                    line: box_edges(&ends).to_vec(),
                    solid: (box_faces(&ends).into_iter())
                        .flat_map(|(_, q)| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]])
                        .collect(),
                });
            } else {
                out.sizeless.push(e.name(k));
            }
            // (Without a size its middle at least, a line of one point.)
            if held.is_some() || e.box_size().is_none() {
                out.parts.push(BodyMember {
                    id,
                    line: held.into_iter().chain([at]).collect(),
                    solid: Vec::new(),
                });
            }
        }
        out
    }
}

/// Puts the equipment of the structures of `line` beside the members of their
/// bodies `bodies` ([`crate::internal::structure_bodies`]), and says what is
/// not known of it. `line`: each structure under the id its type in `types`
/// is read by (`ohl_loads::route_types::reading_types`). Without equipment
/// nothing changes and nothing is said.
///
/// Expected cost: each structure type read once; a few points turned per
/// structure with equipment.
pub fn place(bodies: &mut [StructureBody], line: &Line, types: &StructureLibrary) -> Vec<String> {
    let empty = |m: &BodyMember| m.line.is_empty() && m.solid.is_empty();
    let mut of: BTreeMap<&str, (OfType, Vec<String>)> = BTreeMap::new();
    let mut by_id: HashMap<String, &mut StructureBody> = (bodies.iter_mut())
        // (A body without a member is not checked, which is said.)
        .filter(|b| !b.members.iter().all(empty))
        .map(|b| (b.structure.clone(), b))
        .collect();
    for s in &line.structures {
        let (Some(id), Some(body)) = (s.structure_type.as_deref(), by_id.get_mut(&s.id)) else {
            continue;
        };
        let Some(t) = types.get(id) else {
            continue;
        };
        let (pieces, on) = of.entry(id).or_insert_with(|| (OfType::of(t), Vec::new()));
        if t.equipment.is_empty() {
            continue;
        }
        on.push(s.id.clone());
        let feet = ohl_line::links::feet(s);
        // (The body of a structure on an extension its type does not have is
        // none.)
        let lift = (t.lift(s.extension.as_deref())).unwrap_or(-t.foot_level());
        let put = |p: &[f64; 3]| to_global(feet, s.orientation_deg, [p[0], p[1], p[2] + lift]);
        body.equipment = (pieces.parts.iter())
            .map(|m| BodyMember {
                id: m.id.clone(),
                line: m.line.iter().map(put).collect(),
                solid: m.solid.iter().map(|t| t.each_ref().map(put)).collect(),
            })
            .collect();
    }
    notes(&of)
}

/// The types with pieces `pieces` gives: how many structures, and "type X
/// (Antenna) on T1, T2; …". None: no such type.
fn on_types(
    of: &BTreeMap<&str, (OfType, Vec<String>)>,
    pieces: impl Fn(&OfType) -> &Vec<String>,
) -> Option<(usize, String)> {
    let some: Vec<_> = (of.iter())
        .filter(|(_, (t, on))| !pieces(t).is_empty() && !on.is_empty())
        .collect();
    let count = some.iter().map(|(_, (_, on))| on.len()).sum();
    let list = (some.iter())
        .map(|(id, (t, on))| {
            let (names, on) = (pieces(t).clone(), on.clone());
            format!(
                "type {id} ({}) on {}",
                first_ten(names, ", "),
                first_ten(on, ", ")
            )
        })
        .collect();
    (!some.is_empty()).then(|| (count, first_ten(list, "; ")))
}

fn notes(of: &BTreeMap<&str, (OfType, Vec<String>)>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some((count, types)) = on_types(of, |t| &t.lost) {
        out.push(format!(
            "{}: equipment on {count} structure(s) whose place is not known: {types}. It is fixed \
             to a joint that is not one of its structure type's own (one of a separate model, of \
             an extension, or none), so no distance to it is measured: a wire too near to it \
             would not be found. To make it safe: type its middle in OHL-Structure (Loads › \
             Equipment…), then run again",
            crate::not_checked::MARK
        ));
    }
    if let Some((count, types)) = on_types(of, |t| &t.placed) {
        out.push(format!(
            "NOT ON THE SAFE SIDE: the equipment on {count} structure(s) is measured to as \
             earthed solids, as the members are: {types}. Left out: whether a piece is live, \
             which its structure type does not say, and the size of what holds it, taken as a \
             thin rod to its joint or the pole's axis. Why it can be unsafe: a live piece can be \
             too near to the structure or to another wire without being found, and a bracket is \
             nearer to a wire than its centre line. To make it safe: check the distances of a \
             live piece by hand, and keep half the bracket's width more where a row is to the \
             centre line of a piece"
        ));
    }
    if let Some((count, types)) = on_types(of, |t| &t.sizeless) {
        out.push(format!(
            "NOT ON THE SAFE SIDE: equipment without a size on {count} structure(s): {types}. It \
             has no surface to measure to: the distances are to its middle and to the rod that \
             holds it. Left out: its size. Why it can be unsafe: its surface is nearer than its \
             middle, so the real distance can be smaller than shown. To make it safe: give its \
             size in OHL-Structure (Loads › Equipment…), then run again"
        ));
    }
    out
}

#[cfg(test)]
mod tests;
