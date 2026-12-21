// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A copy of a joint's detail ([`ohl_structure_edit::clip`]): the joint with
//! what its details read of the structure around it (`reduce`) and
//! nothing else — no loads, no points, no other joint's detail —, so that it
//! can be matched and drawn without the file it comes from
//! ([`crate::use_detail::use_detail_plan`] takes its text as the structure
//! copied from).

use std::collections::BTreeSet;

use ohl_structure_edit::clip::{Clip, What};
use ohl_structures::StructureType;
use toml_edit::{Array, DocumentMut, Item, Value};

use crate::layout_run::RECORD_KIND;

/// The structure file's own tables and values a joint's detail reads, beside
/// the members and what is at their joints.
pub(crate) const KEPT: [&str; 15] = [
    "material",
    "kind",
    "node",
    "member",
    "connection",
    "plate",
    "splice",
    "crossing",
    "section",
    "bolt_grade",
    "default_bolt_minimums",
    "analysis",
    "design",
    "layout_practice",
    "generator",
];

/// A copy of joint `joint`'s detail. Err: nothing is detailed there.
pub fn copy_joint(doc: &DocumentMut, t: &StructureType, joint: &str) -> Result<Clip, String> {
    let given = t.connections.iter().any(|c| c.joint == joint)
        || t.plates.iter().any(|p| p.joint == joint)
        || t.crossings.iter().any(|c| c.joint == joint);
    if !given {
        return Err(format!("joint {joint} has no detail to copy yet"));
    }
    let keep = crate::reduce::members_for(doc, &BTreeSet::from([joint.to_owned()]));
    let mut cut = crate::reduce::cut_down(doc, &keep);
    let out: Vec<String> = cut
        .iter()
        .map(|(k, _)| k.to_owned())
        .filter(|k| !KEPT.contains(&k.as_str()))
        .collect();
    for k in out {
        cut.remove(&k);
    }
    // The joints of the members kept, without the review's tick.
    let mut nodes: BTreeSet<String> = BTreeSet::new();
    if let Some(a) = cut.get("member").and_then(Item::as_array_of_tables) {
        for n in a.iter().filter_map(|m| m.get("nodes")?.as_array()) {
            nodes.extend(n.iter().filter_map(|v| v.as_str().map(str::to_owned)));
        }
    }
    let at = |x: &toml_edit::Table, k: &str| x.get(k).and_then(Item::as_str).map(str::to_owned);
    if let Some(a) = cut.get_mut("node").and_then(Item::as_array_of_tables_mut) {
        a.retain(|x| at(x, "id").is_some_and(|i| nodes.contains(&i)));
        for x in a.iter_mut() {
            x.remove(crate::joint_review::REVIEWED_KEY);
        }
    }
    // Another joint's detail is not this copy's (its members stay: how they
    // are held there is read of theirs).
    for k in ["crossing", "splice"] {
        if let Some(a) = cut.get_mut(k).and_then(Item::as_array_of_tables_mut) {
            a.retain(|x| at(x, "joint").as_deref() == Some(joint));
        }
    }
    if let Some(a) = cut
        .get_mut("generator")
        .and_then(Item::as_array_of_tables_mut)
    {
        a.retain(|x| at(x, "kind").as_deref() == Some(RECORD_KIND));
        // Why it was left for a hand detail goes with it.
        if let (Some(why), Some(x)) = (
            crate::layout_run::LayoutRecord::of(t).hand.get(joint),
            a.iter_mut().next(),
        ) {
            let mut row = Array::new();
            row.push(joint);
            row.push(why.as_str());
            let mut rows = Array::new();
            rows.push(Value::Array(row));
            x.insert("hand", Item::Value(Value::Array(rows)));
        }
    }
    let empty: Vec<String> = cut
        .iter()
        .filter(|(_, v)| {
            v.as_array_of_tables()
                .is_some_and(toml_edit::ArrayOfTables::is_empty)
        })
        .map(|(k, _)| k.to_owned())
        .collect();
    for k in empty {
        cut.remove(&k);
    }
    Ok(Clip {
        what: What::Joint,
        source: t.id.clone(),
        of: joint.to_owned(),
        at: None,
        open: Vec::new(),
        structure_version: t.version.unwrap_or(1),
        tables: cut,
        used: DocumentMut::new(),
    })
}

/// Joint `joint`'s detail taken out ([`ohl_structure_edit::clip::cut_joint`])
/// with what the layout's record holds of it, so that no later edit lays the
/// joint out again. How many tables went.
pub fn cut_joint(doc: &mut DocumentMut, t: &StructureType, joint: &str) -> usize {
    let n = ohl_structure_edit::clip::cut_joint(doc, joint);
    let before = crate::layout_run::LayoutRecord::of(t);
    let mut rec = before.clone();
    rec.joints.remove(joint);
    rec.hand.remove(joint);
    rec.ends.retain(|(_, j), _| j != joint);
    rec.made.retain(|_, (j, _)| j != joint);
    rec.provisional.retain(|(_, j)| j != joint);
    if rec != before {
        rec.write(doc);
    }
    n
}
