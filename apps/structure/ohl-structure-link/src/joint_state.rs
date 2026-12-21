// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Where a joint stands**: one rule for every place that says it
//! (2026-12-21) — Lay out joints' list and its result, Review the joints
//! left, Joints to detail. A joint is never whole in one place and
//! unfinished in another. Read from the file alone; nothing is worked out.
//!
//! - **Whole** ([`JointState::Whole`]): no hand detail asked for there (the
//!   layout record keeps no reason) and every member end there has its
//!   joint detail ([`StructureType::ends_without_joint_details`]: a
//!   `[[connection]]`, or running on as one part), whoever gave it — a run
//!   or a person. It says nothing of whether the joint holds: the
//!   calculation does.
//! - **Foot** ([`JointState::Foot`]): at a support, every end detailed but
//!   the ends standing on the foundation (ends the others there bolt onto,
//!   or the one end left where no member is named as bolted onto): its base — a
//!   stub or a base plate — is given by hand; the layout never makes it.
//!   Counted apart, never whole. A `[[connection]]` given for that end
//!   makes the joint whole (the foundation itself is not covered by the
//!   program: [`crate::not_covered`]).
//! - **Left** ([`JointState::Left`]): the layout record asks for a hand
//!   detail there (its words), or a run laid the joint out and ends there
//!   still have no detail.
//! - **Nothing to lay out** ([`JointState::Nothing`]): a run is recorded,
//!   it wrote nothing there and gave no reason (O44 L34, decision 28 of
//!   2026-11-29: counted apart).
//! - **Not yet** ([`JointState::NotYet`]): no run is recorded, ends there
//!   without a detail.
//!
//! The joints counted: where two members or more meet, and any other the
//! layout record names.

use std::collections::{BTreeMap, BTreeSet};

use ohl_structures::{LibraryItem, StructureType};

use crate::layout_run::{LayoutRecord, LayoutRun};

/// The words of a foot.
pub const FOOT_WORDS: &str = "foot: base detail by hand (stub or base plate)";

/// The words of a joint a run laid out with ends still without a detail.
pub const ENDS_BARE_WORDS: &str = "member ends without a joint detail";

/// Where one joint stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JointState {
    /// Every member end detailed, no hand detail asked for.
    Whole,
    /// Whole but for the end on the foundation: its base by hand.
    Foot,
    /// A hand detail asked for: the record's words, or
    /// [`ENDS_BARE_WORDS`] and the members (a run laid it out, ends there
    /// without a detail: "member ends without a joint detail: M5, M6").
    Left(String),
    /// A run is recorded; it laid out nothing there and gave no reason.
    Nothing,
    /// No run recorded, ends without a detail.
    NotYet,
}

impl JointState {
    /// Short words, as the lists say them.
    pub fn words(&self) -> &'static str {
        match self {
            JointState::Whole => "whole",
            JointState::Foot => FOOT_WORDS,
            JointState::Left(_) => "needs a hand detail",
            JointState::Nothing => "nothing to lay out",
            JointState::NotYet => "not detailed yet",
        }
    }
}

/// Where every joint of `t` stands (with its own layout record), in the
/// file's order.
pub fn joint_states(t: &StructureType) -> Vec<(String, JointState)> {
    joint_states_with(t, &LayoutRecord::of(t))
}

/// [`joint_states`] with the layout record `rec`.
pub fn joint_states_with(t: &StructureType, rec: &LayoutRecord) -> Vec<(String, JointState)> {
    let run = rec.settings.is_some() || !rec.joints.is_empty() || !rec.hand.is_empty();
    let mut bare: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (m, j) in t.ends_without_joint_details() {
        bare.entry(j).or_default().insert(m);
    }
    let mut meet: BTreeMap<&str, usize> = BTreeMap::new();
    for m in &t.members {
        for n in &m.nodes {
            *meet.entry(n.as_str()).or_default() += 1;
        }
    }
    // (The members the others at each joint bolt onto: directly, or
    // through a plate lying on one — a plate naming none lies on the
    // joint's leg, worked out, so it names none here.)
    let plate_on: BTreeMap<&str, Option<&str>> = t
        .plates
        .iter()
        .map(|p| {
            let on =
                p.on.as_deref()
                    .or(p.leg_bolts.as_ref().map(|b| b.member.as_str()));
            (p.id.as_str(), on)
        })
        .collect();
    let mut hosts: BTreeSet<(&str, &str)> = BTreeSet::new();
    for c in &t.connections {
        let host = match c.onto.as_deref() {
            Some(o) => match plate_on.get(o) {
                Some(on) => *on,
                None => Some(o),
            },
            None => None,
        };
        if let Some(h) = host {
            hosts.insert((c.joint.as_str(), h));
        }
    }
    t.nodes
        .iter()
        .filter(|n| {
            meet.get(n.id.as_str()).is_some_and(|k| *k >= 2)
                || rec.joints.contains(&n.id)
                || rec.hand.contains_key(&n.id)
        })
        .map(|n| {
            let id = n.id.as_str();
            let state = if let Some(why) = rec.hand.get(id) {
                JointState::Left(why.clone())
            } else if let Some(ends) = bare.get(id) {
                // (On the foundation: each end the others there bolt onto,
                // or the one end left where no member is named as bolted
                // onto.)
                let onto_here = hosts.iter().any(|(j, _)| *j == id);
                let foot = n.support.is_some()
                    && (ends.iter().all(|m| hosts.contains(&(id, *m)))
                        || (ends.len() == 1 && !onto_here));
                if foot {
                    JointState::Foot
                } else if rec.joints.contains(id) {
                    let ends: Vec<&str> = ends.iter().copied().collect();
                    JointState::Left(format!("{ENDS_BARE_WORDS}: {}", ends.join(", ")))
                } else if run {
                    JointState::Nothing
                } else {
                    JointState::NotYet
                }
            } else {
                JointState::Whole
            };
            (n.id.clone(), state)
        })
        .collect()
}

/// The joints a layout run asked for, counted by where they stand in the
/// file it gives ([`LayoutRun::text`]), each once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RunJoints {
    /// Whole ([`JointState::Whole`]).
    pub whole: usize,
    /// Feet: whole but for their base ([`JointState::Foot`]).
    pub feet: usize,
    /// Laid out in part: written, some ends left for a person.
    pub part: usize,
    /// Of those in part, laid out whole by the run's own count but with
    /// member ends there without a joint detail (pieces in line through
    /// the joint not confirmed one part, say).
    pub bare: usize,
    /// Left as they are: not written though the layout had ends there.
    pub left: usize,
    /// With nothing to lay out (counted apart).
    pub nothing: usize,
}

impl RunJoints {
    /// The counts of run `run` (its file parsed once; a file that does
    /// not read: the run's own outcomes, feet not told apart).
    pub fn of_run(run: &LayoutRun) -> Self {
        let states: BTreeMap<String, JointState> =
            StructureType::parse(std::path::Path::new("structure.ohls"), &run.text)
                .map(|t| joint_states(&t).into_iter().collect())
                .unwrap_or_default();
        let left: BTreeSet<String> = crate::left_reasons::joints_left_of_run(run)
            .into_iter()
            .map(|j| j.joint)
            .collect();
        let mut out = Self::default();
        for o in &run.joints {
            let state = states.get(&o.joint);
            match state {
                Some(JointState::Whole) => out.whole += 1,
                None if o.whole() => out.whole += 1,
                Some(JointState::Foot) => out.feet += 1,
                _ if o.written => {
                    out.part += 1;
                    out.bare += usize::from(o.whole());
                }
                _ if left.contains(&o.joint) => out.left += 1,
                _ => out.nothing += 1,
            }
        }
        out
    }

    /// The joints the layout can lay out (all but those with nothing to
    /// lay out).
    pub fn all(&self) -> usize {
        self.whole + self.feet + self.part + self.left
    }

    /// Laid out by the run: whole, feet and in part.
    pub fn written(&self) -> usize {
        self.whole + self.feet + self.part
    }
}

/// "4 feet wait for their base detail (stub or base plate, by hand)", or
/// nothing without feet.
pub fn feet_words(feet: usize) -> Option<String> {
    match feet {
        0 => None,
        1 => Some("1 foot waits for its base detail (stub or base plate, by hand)".into()),
        n => Some(format!(
            "{n} feet wait for their base detail (stub or base plate, by hand)"
        )),
    }
}
