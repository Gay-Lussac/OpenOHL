// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Room for a pasted panel** (2026-12-21): the panel there is made ordinary
//! where a generator made it ([`ohl_structure_edit::hand_over`]), and its
//! bracing taken out, both on the text the copy is then pasted into, so that
//! all of it is one step of undo. What is lost is said in words before.

use std::collections::BTreeSet;
use std::path::Path;

use ohl_structure_edit::edits::{Removal, connections_of, remove};
use ohl_structure_edit::hand_over::hand_over;
use ohl_structures::{LibraryItem, StructureType};
use toml_edit::{DocumentMut, Item};

use crate::paste_fit::Fitted;
use ohl_core::geometry::vec3::{cross, norm, sub};

/// A structure made ready for the panel.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Room {
    /// The file after.
    pub text: String,
    /// What is given up and what goes, a sentence each.
    pub words: Vec<String>,
    /// Joints that lost a member and stay.
    left: Vec<String>,
}

/// `text` made ready for the panel `f`: `ordinary` the panels a generator
/// made there, `in_place` the bracing there taken out.
pub fn make_room(text: &str, f: &Fitted, ordinary: bool, in_place: bool) -> Result<Room, String> {
    let mut doc: DocumentMut = text.parse().map_err(|e| format!("not TOML: {e}"))?;
    let mut out = Room::default();
    if ordinary {
        for by in &f.made_by {
            let t = parse(&doc.to_string())?;
            let h = hand_over(&mut doc, &t, by, f.z)?;
            out.words.extend(h.words);
        }
    }
    if in_place && !f.there.is_empty() {
        let t = parse(&doc.to_string())?;
        let goes = |m: &str| f.there.iter().any(|x| x == m);
        let ends: BTreeSet<&String> = t
            .members
            .iter()
            .filter(|m| goes(&m.id))
            .flat_map(|m| &m.nodes)
            .collect();
        // A joint nothing else is at goes with them.
        let (stay, joints): (Vec<&String>, Vec<&String>) = ends.into_iter().partition(|j| {
            t.members
                .iter()
                .any(|m| !goes(&m.id) && m.nodes.contains(j))
                || t.points.iter().any(|p| p.node.as_ref() == Some(j))
                || t.nodes.iter().any(|n| n.id == **j && n.support.is_some())
        });
        out.left = stay.into_iter().cloned().collect();
        let joints: Vec<String> = joints.into_iter().cloned().collect();
        let along: Vec<&str> = t
            .points
            .iter()
            .filter(|p| p.member.as_deref().is_some_and(goes))
            .map(|p| p.label.as_str())
            .collect();
        if !along.is_empty() {
            return Err(format!(
                "point {} lies along the bracing there: move it first, or keep that bracing",
                along.join(", ")
            ));
        }
        let r = Removal {
            connections: connections_of(&t, &f.there, &joints),
            members: f.there.clone(),
            joints,
            ..Default::default()
        };
        let doc_before = doc.clone();
        remove(&mut doc, &r);
        let mut s = format!("The {} bracing member(s) there go", r.members.len());
        if !r.joints.is_empty() {
            s.push_str(&format!(", with {} joint(s) between them", r.joints.len()));
        }
        if !r.connections.is_empty() {
            s.push_str(&format!(
                " and {} connection(s) or plate(s) of theirs",
                r.connections.len()
            ));
        }
        out.words.push(s);
        out.words.extend(work_going(&t, &doc_before, &f.there));
    }
    out.text = doc.to_string();
    Ok(out)
}

/// What was worked out for the members `going` and goes with them, by name:
/// their joint details, and what was typed at them by hand.
fn work_going(t: &StructureType, doc: &DocumentMut, going: &[String]) -> Vec<String> {
    let record = crate::layout_run::LayoutRecord::of(t);
    let (mut detailed, mut typed) = (Vec::new(), Vec::new());
    for id in going {
        let ends: Vec<_> = t.connections.iter().filter(|c| c.member == *id).collect();
        if !ends.is_empty() {
            detailed.push(id.clone());
        }
        // (What the joint layout wrote is no hand's work.)
        let turned = record.rolled.contains_key(id)
            || record.oriented.contains_key(id)
            || record.plane_turns.contains_key(id)
            || record.flange_turns.contains_key(id);
        let mut what: Vec<String> = doc
            .get("member")
            .and_then(Item::as_array_of_tables)
            .into_iter()
            .flatten()
            .filter(|m| m.get("id").and_then(Item::as_str) == Some(id))
            .flat_map(|m| m.iter().map(|(k, _)| k.to_owned()).collect::<Vec<_>>())
            .filter(|k| {
                !["id", "nodes", "section", "kind", "group", "made_by"].contains(&k.as_str())
                    && !(turned && ["roll", "orientation", "reference"].contains(&k.as_str()))
            })
            .collect();
        for c in ends {
            if !record
                .ends
                .contains_key(&(c.member.clone(), c.joint.clone()))
            {
                what.push(format!("connection at {}", c.joint));
            }
        }
        if !what.is_empty() {
            typed.push(format!("{id} ({})", what.join(", ")));
        }
    }
    let mut out = Vec::new();
    if !detailed.is_empty() {
        out.push(format!(
            "{} of them have a joint detail, which goes too: {}",
            detailed.len(),
            detailed.join(", ")
        ));
    }
    if !typed.is_empty() {
        out.push(format!(
            "{} of them have values set by hand, which go too: {}",
            typed.len(),
            typed.join(", ")
        ));
    }
    out
}

impl Room {
    /// Joints of `after` where only two pieces of one straight member are
    /// left: nothing holds them sideways any more.
    pub fn loose(&self, after: &StructureType) -> Vec<String> {
        let at = |j: &str| {
            after
                .nodes
                .iter()
                .find(|n| n.id == j)
                .map(|n| n.point.map(|v| v.si()))
        };
        self.left
            .iter()
            .filter(|j| {
                let far: Vec<[f64; 3]> = after
                    .members
                    .iter()
                    .filter(|m| m.nodes.contains(j))
                    .filter_map(|m| m.nodes.iter().find(|n| *n != *j))
                    .filter_map(|n| at(n))
                    .collect();
                match (&far[..], at(j)) {
                    ([a, b], Some(p)) => {
                        let (u, v) = (sub(*a, p), sub(*b, p));
                        norm(cross(u, v)) <= 1e-3 * norm(u) * norm(v)
                    }
                    _ => false,
                }
            })
            .map(|j| {
                format!(
                    "{j} is held by nothing but the two pieces of the member through it: brace \
                     it, or make that member one piece"
                )
            })
            .collect()
    }
}

fn parse(text: &str) -> Result<StructureType, String> {
    StructureType::parse(Path::new("structure.ohls"), text).map_err(|e| e.message)
}
