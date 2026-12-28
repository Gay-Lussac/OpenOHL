// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The equipment fixed to a structure (`[[equipment]]` of its type,
//! [`ohl_structures::equipment`]) in the internal clearances (2026-12-28):
//! they measure to the members and the shapes on the strings, not to the
//! boxes of the equipment. Said with the result, in one note for the line
//! ([`left_out`]).

use std::collections::BTreeMap;

use ohl_line::Line;
use ohl_structures::StructureType;

use crate::internal::first_ten;

/// The names of the pieces of `t`, in its order.
pub fn names(t: &StructureType) -> Vec<String> {
    (t.equipment.iter().enumerate())
        .map(|(k, e)| e.name(k))
        .collect()
}

/// NOT ON THE SAFE SIDE: the equipment on the structures of `line` that are
/// `checked`, by structure type; none where no such structure has any.
/// `line`: each structure under the id its type is read by
/// (`ohl_loads::route_types::reading_types`); `names_of`: the pieces of the
/// type with that id ([`names`]).
///
/// Expected cost: `names_of` once per structure type.
pub fn left_out(
    line: &Line,
    checked: impl Fn(&str) -> bool,
    names_of: impl Fn(&str) -> Vec<String>,
) -> Option<String> {
    // By type: its pieces, the structures.
    let mut of: BTreeMap<&str, (Vec<String>, Vec<String>)> = BTreeMap::new();
    for s in line.structures.iter().filter(|s| checked(&s.id)) {
        let Some(id) = s.structure_type.as_deref() else {
            continue;
        };
        let (pieces, on) = of.entry(id).or_insert_with(|| (names_of(id), Vec::new()));
        if !pieces.is_empty() {
            on.push(s.id.clone());
        }
    }
    of.retain(|_, (_, on)| !on.is_empty());
    if of.is_empty() {
        return None;
    }
    let count: usize = of.values().map(|(_, on)| on.len()).sum();
    let types = (of.into_iter())
        .map(|(id, (pieces, on))| {
            let (pieces, on) = (first_ten(pieces, ", "), first_ten(on, ", "));
            format!("type {id} ({pieces}) on {on}")
        })
        .collect();
    Some(format!(
        "NOT ON THE SAFE SIDE: the equipment fixed to {count} structure(s) is not measured to: \
         {}. Left out: its boxes; the distances are to the structure's members and the shapes on \
         its strings only. Why it can be unsafe: a wire, a jumper or a live part of a string can \
         be nearer to a box than to any member, so the real distance can be smaller than shown. \
         To make it safe: measure from the wire to each box in OHL-Design's 3D view, in the \
         weather cases that swing it there, and keep the rule's distance there too",
        first_ten(types, "; ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The example line, its structures' types by id.
    fn line(types: &[(&str, &str)]) -> Line {
        let ex = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/synthetic-line/synthetic-line-typed.ohl.json");
        let mut line = Line::load(&ex).unwrap();
        for s in &mut line.structures {
            s.structure_type = (types.iter())
                .find(|(id, _)| *id == s.id)
                .map(|(_, t)| (*t).to_owned());
        }
        line
    }

    fn pieces(id: &str) -> Vec<String> {
        match id {
            "a" => vec!["Antenna".into(), "equipment 2".into()],
            "b" => vec!["Switch".into()],
            _ => Vec::new(),
        }
    }

    /// One note, by type, of the structures checked that have equipment.
    #[test]
    fn said_once_by_type() {
        let l = line(&[("T1", "a"), ("T2", "b"), ("T3", "plain"), ("T4", "a")]);
        let note = left_out(&l, |_| true, pieces).unwrap();
        assert!(
            note.starts_with(
                "NOT ON THE SAFE SIDE: the equipment fixed to 3 structure(s) is not measured to: \
                 type a (Antenna, equipment 2) on T1, T4; type b (Switch) on T2. Left out: "
            ),
            "{note}"
        );
        assert!(!note.contains("T3") && ohl_document::is_warning(&note));
        for part in ["Why it can be unsafe: ", "To make it safe: "] {
            assert!(note.contains(part), "{note}");
        }
        // Only those checked.
        let note = left_out(&l, |id| id == "T2", pieces).unwrap();
        assert!(note.contains("to 1 structure(s) is not measured to: type b (Switch) on T2. "));
        // Nothing where there is none, or none is checked.
        assert_eq!(left_out(&l, |id| id == "T3", pieces), None);
        assert_eq!(left_out(&l, |_| false, pieces), None);
        assert_eq!(left_out(&l, |_| true, |_| Vec::new()), None);
    }

    /// A long line does not fill the note: ten named, the others counted.
    #[test]
    fn many_structures_are_counted() {
        let mut l = line(&[("T1", "b")]);
        let first = l.structures[0].clone();
        l.structures = (1..=25)
            .map(|k| {
                let mut s = first.clone();
                s.id = format!("P{k}");
                s
            })
            .collect();
        let note = left_out(&l, |_| true, pieces).unwrap();
        assert!(
            note.contains("fixed to 25 structure(s)")
                && note.contains("on P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, … and 15 more. Left"),
            "{note}"
        );
    }
}
