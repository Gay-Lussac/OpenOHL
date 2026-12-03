// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A plan's level ends named onto a horizontal a few degrees out of its
//! plane, weighed member-wide** (O44 L34, decisions 29 and 30; built, in
//! active development, not approved yet).
//!
//! [`crate::LayoutSettings::level_near`] names such an end onto the level
//! flange and lets its member's other ends decide the member's roll. The
//! run weighs a name joint by joint, but the roll decided anew moves the
//! member's ends at its other joints (measured on eight private towers: as
//! many joints worse as better). Here the names are weighed **over every
//! joint the member reaches, as a sum** — decision 30's guard
//! ([`crate::weighed_turns::helps_sum`]: more member ends laid out in all,
//! no joint that was whole lost, the joints counted honestly) — before the
//! run:
//!
//! 1. the tower laid out without the rule (the base) and with it;
//! 2. each member the rule would name kept only where its joints pass the
//!    guard against the base and no joint elsewhere is laid out worse
//!    where a member the layout turned otherwise meets them
//!    ([`crate::weighed_turns::knock_on_sum`]);
//! 3. the others never named so
//!    ([`crate::LayoutSettings::level_near_not`]) and the tower laid out
//!    again, until the members kept agree
//!    ([`crate::weighed_turns::WEIGH_ROUNDS`] at most; none kept where
//!    they never agree, or where a joint that was whole is lost elsewhere
//!    that no member accounts for).
//!
//! The run is then made with the members kept only. Each weighing is two
//! or more whole layouts (without the far-out welded plates' and the
//! flange turns' own weighing), said in the run's notes. Deterministic.

use std::collections::{BTreeMap, BTreeSet};

use ohl_structures::{LibraryItem, StructureType};

use crate::joint_layout::LayoutSettings;
use crate::layout_run::{RunAsk, lay_out_plain};
use crate::weighed_turns::{
    Counts, WEIGH_ROUNDS, helps_sum, honest_counts, knock_on_sum, rolls_in,
};

/// The settings the run on `text` is made with after the member-wide
/// weighing of [`LayoutSettings::level_near`]'s names (the members refused
/// in [`LayoutSettings::level_near_not`], the weighing itself off) and the
/// run's note on it. None: nothing to weigh (the rule off, its weighing
/// off, or no end it would name).
pub(crate) fn settle(
    text: &str,
    ask: &RunAsk<'_>,
) -> Result<Option<(LayoutSettings, String)>, String> {
    let s = ask.settings;
    if !(s.level_near > s.flat_off && s.level_near_weighed) {
        return Ok(None);
    }
    let t = StructureType::parse(std::path::Path::new("structure.ohls"), text)
        .map_err(|e| e.message)?;
    let targets: BTreeSet<String> = ask
        .joints
        .clone()
        .unwrap_or_else(|| t.nodes.iter().map(|n| n.id.clone()).collect());
    // The members the rule would name (as the file draws them).
    let details = crate::joints::joint_details(text, ask.library, ask.bolts)?;
    let mut cands: BTreeSet<String> = BTreeSet::new();
    for j in details.joints.iter().filter(|j| targets.contains(&j.id)) {
        for (m, host, by_plane) in crate::joint_layout::named_hosts(
            j,
            s.plane_hosts,
            s.level_plates,
            (s.level_near, &s.level_near_not, s.level_side),
            s.end_in_line,
        ) {
            if by_plane && crate::joint_layout::axis_out_of(j, &m, &host) > crate::joints::FLAT_OFF
            {
                cands.insert(m);
            }
        }
    }
    if cands.is_empty() {
        return Ok(None);
    }
    let cands: Vec<String> = cands.into_iter().collect();
    let nodes_of: BTreeMap<&str, &[String; 2]> = t
        .members
        .iter()
        .map(|m| (m.id.as_str(), &m.nodes))
        .collect();
    let mut at_joint: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for m in &t.members {
        for n in &m.nodes {
            at_joint.entry(n.as_str()).or_default().push(m.id.as_str());
        }
    }
    let reach: Vec<Vec<String>> = cands
        .iter()
        .map(|m| {
            nodes_of
                .get(m.as_str())
                .map_or_else(Vec::new, |n| n.to_vec())
        })
        .collect();
    let with = |near: f64, not: &BTreeSet<String>| LayoutSettings {
        level_near: near,
        level_near_weighed: false,
        level_near_not: not.clone(),
        ..s.clone()
    };
    let lay = |settings: &LayoutSettings| {
        lay_out_plain(
            text,
            &RunAsk {
                settings,
                ..ask.clone()
            },
        )
    };
    let base = lay(&with(0.0, &s.level_near_not))?;
    let mut seconds = base.seconds;
    let mut layouts = 1usize;
    let (b, rolls_b) = (honest_counts(&base, ask)?, rolls_in(&base.text)?);
    let at = |by: &BTreeMap<String, Counts>, k: usize| -> Vec<Counts> {
        reach[k]
            .iter()
            .map(|j| by.get(j).copied().unwrap_or_default())
            .collect()
    };
    let all: BTreeSet<usize> = (0..cands.len()).collect();
    let mut tried = all.clone();
    let mut kept: BTreeSet<usize> = BTreeSet::new();
    let mut why = "";
    for round in 0..=WEIGH_ROUNDS {
        if tried.is_empty() {
            break;
        }
        let not: BTreeSet<String> = s
            .level_near_not
            .iter()
            .cloned()
            .chain(all.difference(&tried).map(|&k| cands[k].clone()))
            .collect();
        let r = lay(&with(s.level_near, &not))?;
        seconds += r.seconds;
        layouts += 1;
        let a = honest_counts(&r, ask)?;
        let (blamed, lost) = knock_on_sum(
            (&b, &a),
            (&rolls_b, &rolls_in(&r.text)?),
            &tried,
            &reach,
            &at_joint,
            &nodes_of,
        );
        let keep: BTreeSet<usize> = tried
            .iter()
            .copied()
            .filter(|&k| !blamed.contains(&k) && helps_sum(&at(&b, k), &at(&a, k)))
            .collect();
        if keep == tried {
            if lost.is_empty() {
                kept = keep;
            } else {
                why = " (a joint that was whole is lost elsewhere with those that pass, which no \
                       member accounts for: none kept)";
            }
            break;
        }
        if round == WEIGH_ROUNDS {
            why = " (those that pass did not agree laid out together: none kept)";
            break;
        }
        tried = keep;
    }
    let not: BTreeSet<String> = s
        .level_near_not
        .iter()
        .cloned()
        .chain(all.difference(&kept).map(|&k| cands[k].clone()))
        .collect();
    let names: Vec<&str> = kept.iter().map(|&k| cands[k].as_str()).collect();
    let note = format!(
        "a plan's level end onto a horizontal a few degrees out of its plane (decision 29), \
         weighed over every joint its member reaches as a sum (decision 30: more ends in all, \
         no joint that was whole lost): {} member(s) weighed, kept at {}{}{why}; the weighing \
         laid the tower out {layouts} time(s) ({seconds:.1} s, measured)",
        cands.len(),
        kept.len(),
        if names.is_empty() {
            String::new()
        } else {
            format!(" ({})", names.join(", "))
        }
    );
    Ok(Some((with(s.level_near, &not), note)))
}
