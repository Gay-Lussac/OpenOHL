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

/// Where a joint stands, as the list's kinds in their order — the one rule
/// of [`ohl_structure_link::joint_state`], with the joints given in part by
/// hand told apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stands {
    /// Nothing laid out or given there.
    NotYet,
    /// Laid out in part or left: a person details it.
    ByHand,
    /// A foot: whole but for its base, given by hand.
    Foot,
    /// Connections or plates given by hand at some ends, no layout.
    Given,
    /// A run is recorded and had nothing to lay out there.
    Nothing,
    /// Whole: every member end detailed, none asked for by hand.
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
            "foot: base detail by hand",
            "every member end detailed but the leg's on the foundation: its base (a stub or a \
             base plate) is given by hand, the layout does not make it. Not whole until a \
             connection is given for that end",
            true,
        ),
        kind(
            "given by hand in part",
            "connections or plates given there by hand at some ends, no layout: a run keeps them \
             and works round them, unless Replace values given by hand is ticked",
            false,
        ),
        kind(
            "nothing to lay out",
            "a run was applied and found nothing to lay out there (every member runs on, or none \
             bolts there), or no run was asked for it; counted apart",
            false,
        ),
        kind(
            "whole",
            "every member end has its joint detail and none is asked for by hand (it says nothing \
             of whether the joint holds: the calculation does); a run lays it out again",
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
    use ohl_structure_link::joint_state::{JointState, joint_states_with};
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
    joint_states_with(t, rec)
        .into_iter()
        .map(|(id, state)| {
            let here = members.get(id.as_str()).unwrap_or(&none);
            let (stands, why) = match state {
                JointState::Whole => (Stands::Whole, String::new()),
                JointState::Foot => (Stands::Foot, String::new()),
                JointState::Left(w) => (Stands::ByHand, w),
                _ if given.contains(id.as_str()) => (Stands::Given, String::new()),
                JointState::Nothing => (Stands::Nothing, String::new()),
                JointState::NotYet => (Stands::NotYet, String::new()),
            };
            let groups: BTreeSet<&str> = here.iter().filter_map(|m| m.1).collect();
            let mut search = groups.into_iter().collect::<Vec<_>>().join(" ");
            for m in here {
                search.push(' ');
                search.push_str(m.0);
            }
            TickRow {
                key: id,
                note: format!("{} members", here.len()),
                kind: stands as usize,
                why,
                search: search.to_lowercase(),
                own: false,
            }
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

/// **A joint detailed by hand as the pattern** for the joints of its kind
/// not whole yet (2026-12-21: offered first, never used by itself; the
/// layout is then asked only for the rest).
#[derive(Debug, Clone, PartialEq)]
pub struct Pattern {
    /// The joint detailed by hand (whole, not by a run).
    pub from: String,
    /// The members arriving there by class ("2 leg, 4 bracing").
    pub what: String,
    /// The joints of its kind not whole yet, the feet apart.
    pub joints: Vec<String>,
}

/// Whether a joint of `t` is whole and detailed by hand, not by a run
/// (the kinds are worked out only then).
pub fn any_by_hand(t: &StructureType) -> bool {
    use ohl_structure_link::joint_state::{JointState, joint_states_with};
    let rec = LayoutRecord::of(t);
    joint_states_with(t, &rec)
        .iter()
        .any(|(j, s)| *s == JointState::Whole && !rec.joints.contains(j))
}

/// The patterns of `t` from its kinds `kinds` ([`crate::joint_kinds_panel`]'s,
/// [`ohl_structure_link::joint_kinds_near::kind_rows`]): per kind with a
/// joint whole by hand and joints not whole, that joint (the first in the
/// file's order) and those joints.
pub fn patterns(
    t: &StructureType,
    kinds: &[ohl_structure_link::joint_kinds_near::KindRow],
) -> Vec<Pattern> {
    let rec = LayoutRecord::of(t);
    kinds
        .iter()
        .filter_map(|k| {
            let from = k.detailed.iter().find(|j| !rec.joints.contains(*j))?;
            let joints: Vec<String> = k.to_do().into_iter().map(str::to_owned).collect();
            (!joints.is_empty()).then(|| Pattern {
                from: from.clone(),
                what: k.what.clone(),
                joints,
            })
        })
        .collect()
}
