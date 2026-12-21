// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The joints of Lay out joints** ([`crate::layout_window`]): the list to
//! tick them in ([`crate::tick_rows`]), each joint with where it stands —
//! read from the structure file and its layout record, nothing worked out.

use std::collections::{BTreeMap, BTreeSet};

use ohl_structure_link::LayoutRecord;
use ohl_structures::StructureType;

use crate::tick_rows::{Kind, TickRow};

/// Where a joint stands, as the list's kinds in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stands {
    /// Nothing laid out there.
    NotYet,
    /// Laid out in part or left: a person details it.
    ByHand,
    /// Its connections or plates given by hand, no layout.
    Given,
    /// Laid out whole.
    Whole,
}

/// The kinds of the list, in [`Stands`]' order.
pub fn kinds() -> Vec<Kind> {
    let kind = |name: &str, hover: &str, warn| Kind {
        name: name.into(),
        hover: hover.into(),
        warn,
    };
    vec![
        kind(
            "not laid out yet",
            "no run was applied there and nothing is given by hand",
            false,
        ),
        kind(
            "needs a hand detail",
            "a run left it, or a part of it, with a reason (Design › Review the joints left… goes \
             through them); a run tries it again",
            true,
        ),
        kind(
            "given by hand",
            "connections or plates given there by hand, no layout: a run keeps them and works \
             round them, unless Replace values given by hand is ticked",
            false,
        ),
        kind(
            "laid out whole",
            "every member end of it placed by a run; a run lays it out again",
            false,
        ),
    ]
}

/// A row per joint two members or more meet at (and any the layout record
/// names), in the file's order.
pub fn rows(t: &StructureType) -> Vec<TickRow> {
    rows_of(t, &LayoutRecord::of(t))
}

/// [`rows`] with the layout record `rec`.
pub fn rows_of(t: &StructureType, rec: &LayoutRecord) -> Vec<TickRow> {
    // (Each joint's members: id and group.)
    let mut members: BTreeMap<&str, Vec<(&str, Option<&str>)>> = BTreeMap::new();
    for m in &t.members {
        for n in &m.nodes {
            members
                .entry(n.as_str())
                .or_default()
                .push((&m.id, m.group.as_deref()));
        }
    }
    let given: BTreeSet<&str> = t
        .connections
        .iter()
        .map(|c| c.joint.as_str())
        .chain(t.plates.iter().map(|p| p.joint.as_str()))
        .collect();
    let none = Vec::new();
    t.nodes
        .iter()
        .filter_map(|n| {
            let id = n.id.as_str();
            let here = members.get(id).unwrap_or(&none);
            let hand = rec.hand.get(id);
            let laid = rec.joints.contains(id);
            if here.len() < 2 && hand.is_none() && !laid {
                return None;
            }
            let stands = if hand.is_some() {
                Stands::ByHand
            } else if laid {
                Stands::Whole
            } else if given.contains(id) {
                Stands::Given
            } else {
                Stands::NotYet
            };
            let groups: BTreeSet<&str> = here.iter().filter_map(|m| m.1).collect();
            let mut search = groups.into_iter().collect::<Vec<_>>().join(" ");
            for m in here {
                search.push(' ');
                search.push_str(m.0);
            }
            Some(TickRow {
                key: n.id.clone(),
                note: format!("{} members", here.len()),
                kind: stands as usize,
                why: hand.cloned().unwrap_or_default(),
                search: search.to_lowercase(),
                own: false,
            })
        })
        .collect()
}

/// The joints like those of `ticked` and mirroring them: the same member
/// sections, classes and angles (within 1°), or symmetric to one of them.
pub fn like_them(
    t: &StructureType,
    details: Option<&ohl_structure_link::JointDetails>,
    ticked: &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for j in ticked {
        out.extend(ohl_structure_edit::symmetry::partners(t, j));
        if let Some(d) = details {
            out.extend(
                ohl_structure_link::similar_joints(d, j)
                    .into_iter()
                    .map(|s| s.joint),
            );
        }
    }
    out
}
