// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Attachment points linked to joints in the line (2026-10-21): the
//! **Link tool** ([`crate::tools::Tool::Link`]), the **rigid links**
//! drawn, the point's facts for Properties.
//!
//! - **Link tool**: the tool click (a click with the tool held, or Link
//!   to a joint… in the point's right-click menu) on an attachment point of a typed
//!   structure chooses it; the attach joints of its type are ringed in
//!   the 3D view (only attach joints take links: decided
//!   2026-10-21), the one under the pointer showing the offset's length
//!   and its moment arm; the tool click on one links the point there —
//!   on the joint at once; farther than [`ohl_structures::ON_JOINT`] (1
//!   mm) the [`LinkWindow`] asks (decided 2026-11-15) onto the joint (the
//!   default) or its position kept, the distance its offset
//!   ([`ohl_session::Command::LinkPoint`]: one command, one undo).
//! - **Move attachment point** ([`crate::tools::Tool::MovePoint`], decided
//!   2026-11-15): the same two clicks (a [`PointChooser`] first when
//!   several points share the place clicked), the window always — the
//!   question above when needed, and **this structure only** (the same
//!   command) or **the type** ([`type_edit`]: its file edited with
//!   `ohl_structure_edit::links::relink_point`, read again). The
//!   structure's own links go to OHL-Structure in its line-values file
//!   ([`placed_links`]); a type saved there is compared here
//!   ([`type_links`], [`type_links_changed`]) and said.
//!   Another joint is neither ringed nor clickable: under the pointer it
//!   says "not an attach joint: set its kind to attach in OHL-Structure".
//!   Relinking a linked point is the same. Escape, or the tool click
//!   elsewhere, cancels. A point is unlinked from
//!   Properties (Unlink), the command
//!   [`ohl_session::Command::UnlinkPoint`].
//! - **Rigid links** ([`crate::scene::Layer::RigidLinks`]): a solid rod
//!   from the joint to each attachment point at an offset (none at zero
//!   offset), in its own colour, on its own layer; a click on one selects
//!   the attachment point, Properties shows the joint, the offset vector,
//!   its length and its moment per load case (when Checks › Structure
//!   loads has computed them).
//! - **Unlinked points** (their joint gone from the type, or unlinked)
//!   are drawn red: their loads are left out of the structure check (said,
//!   not on the safe side; decided 2026-11-15) until they are
//!   linked again.

use ohl_line::links::{PlacedJoint, linked, placed_joints, unlinked};
use ohl_line::{Structure, StructurePoint};
use ohl_session::Command;
use ohl_structures::JointKind;
use ohl_structures::structures::to_local;

use crate::model::Model;

/// The colour of the rigid links (magenta, apart from the steel and the
/// strings).
pub const RIGID: [u8; 4] = [230, 80, 220, 255];

/// The colour of an unlinked attachment point (red).
pub const UNLINKED: [u8; 4] = [240, 50, 50, 255];

/// A joint of the type, as the Link tool sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkJoint {
    /// Its id.
    pub id: String,
    /// Where it is, global, m.
    pub at: [f64; 3],
    /// An attach joint: ringed, a point may be linked to it. Else (a
    /// joint without a kind) only its hover says why not.
    pub attach: bool,
}

/// The Link tool's state in the 3D view: the point chosen, the joints it
/// may be linked to, the one under the pointer and the one clicked
/// (taken by the application).
#[derive(Debug, Clone, PartialEq)]
pub struct LinkOverlay {
    /// The structure.
    pub structure: String,
    /// The attachment point chosen.
    pub label: String,
    /// Where it is, global, m.
    pub point: [f64; 3],
    /// Its structure's orientation, degrees (the offset in its axes).
    pub orientation_deg: f64,
    /// The joints of its type but support joints (attach joints ringed
    /// and clickable).
    pub joints: Vec<LinkJoint>,
    /// The joint under the pointer (any of [`LinkOverlay::joints`]).
    pub hovered: Option<String>,
    /// The attach joint clicked with the tool.
    pub clicked: Option<String>,
}

impl LinkOverlay {
    /// From the point to joint `id`: the offset it would be linked at, in
    /// the structure's axes, m.
    pub fn offset_to(&self, id: &str) -> Option<[f64; 3]> {
        let j = self.joints.iter().find(|j| j.id == id)?;
        Some(offset(self.orientation_deg, j.at, self.point))
    }

    /// What the joint under the pointer says: the link it would make, or
    /// (not an attach joint) why it makes none.
    pub fn hover_text(&self) -> Option<String> {
        let id = self.hovered.as_ref()?;
        let j = self.joints.iter().find(|j| &j.id == id)?;
        if !j.attach {
            return Some(format!("joint {id}: {}", ohl_structures::NOT_ATTACH));
        }
        let o = self.offset_to(id)?;
        Some(format!(
            "link {} of {} to joint {id}: {}",
            self.label,
            self.structure,
            offset_words(o)
        ))
    }

    /// The tool click on the joint under the pointer: an attach joint is
    /// clicked; another one is not (none).
    pub fn click(&mut self) -> Option<String> {
        let id = self.hovered.clone()?;
        let attach = self.joints.iter().any(|j| j.id == id && j.attach);
        attach.then(|| {
            self.clicked = Some(id.clone());
            id
        })
    }
}

/// The offset from `joint` to `point` (global) in the axes of a structure
/// turned `orientation_deg`, rounding noise taken off.
pub fn offset(orientation_deg: f64, joint: [f64; 3], point: [f64; 3]) -> [f64; 3] {
    let d = [0, 1, 2].map(|k| point[k] - joint[k]);
    to_local([0.0; 3], orientation_deg, d).map(|v| {
        if v.abs() < ohl_structures::SAME_JOINT {
            0.0
        } else {
            v
        }
    })
}

/// The offset in words: its components, its length and its moment arm
/// for a vertical load.
pub fn offset_words(o: [f64; 3]) -> String {
    let length = (o[0] * o[0] + o[1] * o[1] + o[2] * o[2]).sqrt();
    if length < ohl_structures::SAME_JOINT {
        return "on it (no offset)".into();
    }
    format!(
        "offset ({:.3}, {:.3}, {:.3}) m, {:.3} m long; moment arm {:.3} m for a vertical load",
        o[0],
        o[1],
        o[2],
        length,
        o[0].hypot(o[1])
    )
}

/// Structure `id` (as resolved) and its type, when it has one in the
/// library.
fn typed<'a>(
    model: &'a Model,
    id: &str,
) -> Result<(&'a Structure, &'a ohl_structures::StructureType), String> {
    let s = model
        .line
        .structure(id)
        .ok_or_else(|| format!("no structure {id}"))?;
    let t = s
        .structure_type
        .as_deref()
        .ok_or_else(|| format!("{id} has no type: its attachment points are their own joints"))?;
    let t = model
        .types
        .as_ref()
        .and_then(|(types, _)| types.get(t))
        .ok_or_else(|| format!("{id}: type {t} not in the library"))?;
    Ok((s, t))
}

/// The joints of structure `id`'s type but support joints, where they
/// are, each marked whether it is an attach joint (only those take a
/// link).
pub fn joints(model: &Model, id: &str) -> Vec<LinkJoint> {
    let Ok((s, t)) = typed(model, id) else {
        return Vec::new();
    };
    placed_joints(t, s)
        .into_iter()
        .filter(|j: &PlacedJoint| j.joint.kind != Some(JointKind::Support))
        .map(|j| LinkJoint {
            attach: j.joint.kind == Some(JointKind::Attach),
            id: j.joint.id,
            at: j.position,
        })
        .collect()
}

/// The attach joints of structure `id`'s type (only these take strings),
/// with where they are in the structure's axes (from its position, as an
/// editor puts its points); none for a structure without a type.
pub fn attach_joints(model: &Model, id: &str) -> Vec<(String, [f64; 3])> {
    let Ok((s, t)) = typed(model, id) else {
        return Vec::new();
    };
    placed_joints(t, s)
        .into_iter()
        .filter(|j| j.joint.kind == Some(JointKind::Attach))
        .map(|j| {
            (
                j.joint.id,
                to_local(s.position, s.orientation_deg, j.position),
            )
        })
        .collect()
}

/// The Link tool's overlay for attachment point `label` of structure
/// `id`: refused for a wire point or a structure without a type.
pub fn overlay(model: &Model, id: &str, label: &str) -> Result<LinkOverlay, String> {
    let (s, _) = typed(model, id)?;
    let p = s.point(label).ok_or_else(|| {
        format!("{id} {label}: not an attachment point (a wire point is not linked to a joint)")
    })?;
    Ok(LinkOverlay {
        structure: id.to_owned(),
        label: label.to_owned(),
        point: p.position,
        orientation_deg: s.orientation_deg,
        joints: joints(model, id),
        hovered: None,
        clicked: None,
    })
}

/// The command linking attachment point `label` of structure `id` to
/// joint `joint` where the point is (its distance kept as the offset),
/// with what it does in words.
pub fn link_command(
    model: &Model,
    id: &str,
    label: &str,
    joint: &str,
) -> Result<(String, Command), String> {
    model.can_edit()?;
    let (s, t) = typed(model, id)?;
    let old = s
        .point(label)
        .ok_or_else(|| format!("{id} has no attachment point {label}"))?;
    let j = placed_joints(t, s)
        .into_iter()
        .find(|j| j.joint.id == joint)
        .ok_or_else(|| format!("{id}: type {} has no joint {joint}", t.id))?;
    let o = offset(s.orientation_deg, j.position, old.position);
    link_at(model, id, label, joint, o)
}

/// The command linking attachment point `label` of structure `id` to
/// joint `joint` at offset `o` (structure axes, m).
pub fn link_at(
    model: &Model,
    id: &str,
    label: &str,
    joint: &str,
    o: [f64; 3],
) -> Result<(String, Command), String> {
    model.can_edit()?;
    let (s, t) = typed(model, id)?;
    let old = s.point(label);
    let p = linked(t, s, old, label, joint, o)?;
    let relink = old
        .and_then(|p| p.joint.as_deref())
        .is_some_and(|j| j != joint);
    Ok((
        format!(
            "{} attachment point {label} of {id} to joint {joint}: {}",
            if relink { "relinked" } else { "linked" },
            offset_words(o)
        ),
        Command::LinkPoint {
            structure: id.to_owned(),
            label: label.to_owned(),
            joint: joint.to_owned(),
            offset: p.offset,
            position: p.position,
        },
    ))
}

/// Where a move of an attachment point goes (decided 2026-11-15): this
/// placed structure only (its own relink, a command of the line), or its
/// structure type (the `.ohls` file: every structure of the type).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// This structure only: the line's relink (one command, one undo).
    ThisStructure,
    /// The structure type: its file edited as OHL-Structure edits it, read
    /// again (every structure of the type follows).
    Type,
}

/// The Link or Move attachment point window: the point, the joint, how
/// it goes there (asked when it is not on it) and, for a move, where.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkWindow {
    /// The structure.
    pub structure: String,
    /// The attachment point.
    pub label: String,
    /// The joint of its type.
    pub joint: String,
    /// From the joint to the point as it is, in the structure's axes, m.
    pub offset: [f64; 3],
    /// The point is not on the joint (farther than
    /// [`ohl_structures::ON_JOINT`]): onto it or its position kept is
    /// asked.
    pub ask_how: bool,
    /// The answer (default: onto the joint).
    pub how: ohl_structure_edit::links::LinkHow,
    /// The Move attachment point tool: the scope is offered.
    pub moving: bool,
    /// This structure only (default) or the type.
    pub scope: Scope,
    /// Why the last Apply was refused.
    pub error: Option<String>,
}

/// Several attachment points at the place clicked (Move attachment
/// point): one to choose.
#[derive(Debug, Clone, PartialEq)]
pub struct PointChooser {
    /// The structure.
    pub structure: String,
    /// Its points there.
    pub labels: Vec<String>,
}

/// The attachment points of structure `id` at the place of its point
/// `label` (within [`ohl_structures::ON_JOINT`]), `label` first: more
/// than one, the Move attachment point tool asks which.
pub fn sharing(model: &Model, id: &str, label: &str) -> Vec<String> {
    let Some(s) = model.line.structure(id) else {
        return Vec::new();
    };
    let Some(p) = s.point(label) else {
        return Vec::new();
    };
    let mut out = vec![label.to_owned()];
    for q in s.points.iter().filter(|q| q.label != label) {
        let d = (0..3)
            .map(|k| (q.position[k] - p.position[k]).powi(2))
            .sum::<f64>()
            .sqrt();
        if d <= ohl_structures::ON_JOINT {
            out.push(q.label.clone());
        }
    }
    out
}

/// What hangs from attachment point `label` of structure `id`: its
/// strings and their sets, in words.
pub fn hanging(model: &Model, id: &str, label: &str) -> String {
    let Some(s) = model.line.structure(id) else {
        return String::new();
    };
    let strings: Vec<&ohl_line::InsulatorString> =
        s.strings.iter().filter(|x| x.top == label).collect();
    if strings.is_empty() {
        return "nothing hangs from it".into();
    }
    let mut sets: Vec<u32> = strings
        .iter()
        .filter_map(|x| s.wires.iter().find(|w| w.label == x.wire)?.set)
        .collect();
    sets.sort_unstable();
    sets.dedup();
    let names: Vec<&str> = strings.iter().map(|x| x.label.as_str()).collect();
    if sets.is_empty() {
        format!("string {}", names.join(", "))
    } else {
        format!(
            "string {} (set {})",
            names.join(", "),
            sets.iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

/// The window for linking (or moving, `moving`) attachment point `label`
/// of structure `id` to joint `joint`: refused when the joint takes no
/// link. None: nothing to ask (Link, the point on the joint).
pub fn window_for(
    model: &Model,
    id: &str,
    label: &str,
    joint: &str,
    moving: bool,
) -> Result<Option<LinkWindow>, String> {
    model.can_edit()?;
    let (s, t) = typed(model, id)?;
    let p = s
        .point(label)
        .ok_or_else(|| format!("{id} has no attachment point {label}"))?;
    let j = placed_joints(t, s)
        .into_iter()
        .find(|j| j.joint.id == joint && j.joint.source == ohl_structures::JointSource::Node)
        .ok_or_else(|| format!("{id}: type {} has no joint {joint}", t.id))?;
    if j.joint.kind != Some(JointKind::Attach) {
        return Err(format!("joint {joint}: {}", ohl_structures::NOT_ATTACH));
    }
    let o = offset(s.orientation_deg, j.position, p.position);
    let ask_how = o.iter().map(|v| v * v).sum::<f64>().sqrt() > ohl_structures::ON_JOINT;
    if !moving && !ask_how {
        return Ok(None);
    }
    Ok(Some(LinkWindow {
        structure: id.to_owned(),
        label: label.to_owned(),
        joint: joint.to_owned(),
        offset: o,
        ask_how,
        how: ohl_structure_edit::links::LinkHow::Onto,
        moving,
        scope: Scope::ThisStructure,
        error: None,
    }))
}

/// The command linking attachment point `label` of structure `id` to
/// joint `joint` as `how` says: onto it (no offset: the point and the
/// strings hanging from it move there), or kept where it is at an offset
/// — this structure's own link, one command.
pub fn move_command(
    model: &Model,
    id: &str,
    label: &str,
    joint: &str,
    how: ohl_structure_edit::links::LinkHow,
) -> Result<(String, Command), String> {
    match how {
        ohl_structure_edit::links::LinkHow::KeepPosition => link_command(model, id, label, joint),
        ohl_structure_edit::links::LinkHow::Onto => {
            let (what, c) = link_at(model, id, label, joint, [0.0; 3])?;
            Ok((
                format!("{what} (moved onto the joint, its strings with it)"),
                c,
            ))
        }
    }
}

/// Attachment point `label` of structure `id`'s type moved to joint
/// `joint` in the type's file (every structure of the type follows), as
/// `how` says, with the edit functions OHL-Structure uses: the file, its
/// new text and what was done. Refused while the type is open in
/// OHL-Structure (`open_there`: its own copy would overwrite this one).
pub fn type_edit(
    model: &Model,
    id: &str,
    label: &str,
    joint: &str,
    how: ohl_structure_edit::links::LinkHow,
    open_there: bool,
) -> Result<(std::path::PathBuf, String, String), String> {
    model.can_edit()?;
    let (_, t) = typed(model, id)?;
    if open_there {
        return Err(format!(
            "type {} is open in OHL-Structure: move the point there (its Move attachment point \
             tool), or close it first",
            t.id
        ));
    }
    let path = model
        .types
        .as_ref()
        .and_then(|(types, _)| types.path(&t.id))
        .ok_or_else(|| format!("type {}: no file read", t.id))?
        .to_path_buf();
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut doc: toml_edit::DocumentMut = text
        .parse()
        .map_err(|e: toml_edit::TomlError| format!("{}: {e}", path.display()))?;
    ohl_structure_edit::links::relink_point(&mut doc, t, label, joint, how)?;
    let users: Vec<&str> = model
        .line
        .structures
        .iter()
        .filter(|s| s.structure_type.as_deref() == Some(t.id.as_str()))
        .map(|s| s.id.as_str())
        .collect();
    Ok((
        path,
        doc.to_string(),
        format!(
            "type {}: attachment point {label} moved to joint {joint}{} — {} structure(s) follow \
             ({})",
            t.id,
            match how {
                ohl_structure_edit::links::LinkHow::Onto => " (onto it)",
                ohl_structure_edit::links::LinkHow::KeepPosition => " (its position kept)",
            },
            users.len(),
            users.join(", ")
        ),
    ))
}

/// The links of type `id`'s attachment points (label, joint, offset; a
/// point standing alone: no joint), to tell what a save elsewhere
/// changed.
pub fn type_links(model: &Model, id: &str) -> Vec<(String, Option<String>, [f64; 3])> {
    let Some(t) = model.types.as_ref().and_then(|(types, _)| types.get(id)) else {
        return Vec::new();
    };
    t.points
        .iter()
        .map(|p| match t.point_link(&p.label) {
            Some((j, o)) => (p.label.clone(), Some(j.to_owned()), o),
            None => (p.label.clone(), None, [0.0; 3]),
        })
        .collect()
}

/// What changed between type links `before` and `after` for the
/// structures `users` of the type, in words (`T7, T9: point A1 linked to
/// joint 42Y`).
pub fn type_links_changed(
    users: &[String],
    before: &[(String, Option<String>, [f64; 3])],
    after: &[(String, Option<String>, [f64; 3])],
) -> Vec<String> {
    let whose = if users.is_empty() {
        "no structure of the line".to_owned()
    } else {
        users.join(", ")
    };
    after
        .iter()
        .filter(|a| !before.contains(a))
        .map(|(l, j, o)| match j {
            Some(j) if *o == [0.0; 3] => format!("{whose}: point {l} linked to joint {j}"),
            Some(j) => format!(
                "{whose}: point {l} linked to joint {j} (offset {:.3}, {:.3}, {:.3} m)",
                o[0], o[1], o[2]
            ),
            None => format!("{whose}: point {l} linked to no joint"),
        })
        .collect()
}

/// The placed structures' own links that differ from their types' (the
/// stored line: a relink, a move, an unlink made here), per structure
/// id — sent to OHL-Structure in the line-values file (version 9).
pub fn placed_links(
    model: &Model,
) -> std::collections::HashMap<String, Vec<ohl_structure_loads::PlacedLink>> {
    let mut out = std::collections::HashMap::new();
    let Some((types, _)) = &model.types else {
        return out;
    };
    let stored = model.stored_line().unwrap_or(&model.line);
    for s in stored.structures.iter().filter(|s| !s.points.is_empty()) {
        let Some(t) = s.structure_type.as_deref().and_then(|t| types.get(t)) else {
            continue;
        };
        let resolved = model.line.structure(&s.id);
        let mut links = Vec::new();
        for own in &s.points {
            if !t.points.iter().any(|p| p.label == own.label) {
                continue;
            }
            // As resolved (its joint found, unlinked when its joint went).
            let p = resolved.and_then(|r| r.point(&own.label)).unwrap_or(own);
            let link = ohl_structure_loads::PlacedLink {
                label: p.label.clone(),
                joint: (!p.unlinked).then(|| p.joint.clone()).flatten(),
                offset: if p.unlinked { [0.0; 3] } else { p.offset },
                unlinked: p.unlinked || p.joint.is_none(),
            };
            let same = match (t.point_link(&p.label), &link.joint) {
                (Some((j, o)), Some(lj)) => {
                    j == lj && (0..3).all(|k| (o[k] - link.offset[k]).abs() <= 1e-9)
                }
                (None, None) => true,
                _ => false,
            };
            if !same {
                links.push(link);
            }
        }
        if !links.is_empty() {
            out.insert(s.id.clone(), links);
        }
    }
    out
}

/// The command unlinking attachment point `label` of structure `id`: it
/// stays where it is, its loads left out of the structure check until it is linked
/// again.
pub fn unlink_command(model: &Model, id: &str, label: &str) -> Result<(String, Command), String> {
    model.can_edit()?;
    let (s, _) = typed(model, id)?;
    let p = s
        .point(label)
        .ok_or_else(|| format!("{id} has no attachment point {label}"))?;
    let u = unlinked(p);
    Ok((
        format!(
            "unlinked attachment point {label} of {id}: it stays where it is; NOT ON THE SAFE \
             SIDE: its loads are left out of the structure check, so the members carry more \
             than computed, until it is linked again"
        ),
        Command::UnlinkPoint {
            structure: id.to_owned(),
            label: label.to_owned(),
            position: u.position,
        },
    ))
}

/// A rigid link drawn: (structure, label, from the joint, to the point).
pub type DrawnLink = (String, String, [f64; 3], [f64; 3]);

/// The rigid links of every typed structure of the line
/// ([`DrawnLink`]): kept by the line's version and the libraries'
/// revision (2026-12-19: each structure with a link placed all its
/// type's joints, 230 ms at every change on a country network with the
/// masts' outlines).
pub fn drawn_links(model: &Model) -> std::sync::Arc<[DrawnLink]> {
    model
        .kept
        .rigid_links
        .get((model.line_version, model.revisions.libraries), || {
            links_made(model).into()
        })
}

/// [`drawn_links`] made: those of [`ohl_line::links::rigid_links`], for
/// the drawing alone, without reading a type (2026-12-21; every type of a
/// country with its masts' outlines has points off their joints): a
/// resolved point is its joint as placed plus its offset, so its joint is
/// the point less its offset (to the rounding, some 1e-9 m).
pub(crate) fn links_made(model: &Model) -> Vec<DrawnLink> {
    let Some((types, _)) = &model.types else {
        return Vec::new();
    };
    let typed = |s: &&Structure| {
        s.structure_type
            .as_deref()
            .is_some_and(|t| types.contains(t))
    };
    let mut out = Vec::new();
    for s in model.line.structures.iter().filter(typed) {
        for p in &s.points {
            if p.is_linked() && p.offset != [0.0; 3] {
                let o = ohl_line::links::from_structure_axes(s.orientation_deg, p.offset);
                let from = [0, 1, 2].map(|k| p.position[k] - o[k]);
                out.push((s.id.clone(), p.label.clone(), from, p.position));
            }
        }
    }
    out
}

/// Structure `s`'s attachment points unlinked.
pub fn unlinked_of(s: &Structure) -> impl Iterator<Item = &StructurePoint> {
    s.points
        .iter()
        .filter(|p| p.unlinked && s.structure_type.is_some())
}

/// The facts of attachment point `p` of structure `s` for Properties: its
/// joint (or unlinked), the offset vector and length, and the moment of
/// the offset per load case of `loads` (r × F of its factored force),
/// where computed.
pub fn point_rows(
    s: &Structure,
    p: &StructurePoint,
    loads: Option<&[ohl_loads::CaseLoads]>,
) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    if s.structure_type.is_none() {
        rows.push((
            "joint".to_owned(),
            "its own (a structure without a type)".to_owned(),
        ));
        return rows;
    }
    if p.unlinked {
        rows.push((
            "joint".to_owned(),
            "unlinked: its loads are left out of the structure check (not on the safe side: the \
             members carry more than computed) until it is linked again (Link or Move attachment \
             point tool)"
                .to_owned(),
        ));
        return rows;
    }
    if p.joint.is_none() {
        rows.push((
            "joint".to_owned(),
            "none named: as its type links it (a type's point standing alone, or a version 1 \
             attachment found by it)"
                .to_owned(),
        ));
        return rows;
    }
    rows.push(("joint".to_owned(), p.joint.clone().unwrap_or_default()));
    let o = p.offset;
    rows.push((
        "offset (x, y, z)".to_owned(),
        format!("{:.3}, {:.3}, {:.3} m", o[0], o[1], o[2]),
    ));
    rows.push((
        "offset length".to_owned(),
        format!("{:.3} m", p.offset_length()),
    ));
    if p.offset == [0.0; 3] {
        return rows;
    }
    for c in loads.unwrap_or_default() {
        let f = c
            .loads
            .iter()
            .filter(|l| l.structure == s.id && l.point == p.label)
            .fold([0.0; 3], |a, l| {
                // Structure axes, z up: transverse, longitudinal, −down.
                [
                    a[0] + l.factored[0],
                    a[1] + l.factored[1],
                    a[2] - l.factored[2],
                ]
            });
        if f == [0.0; 3] {
            continue;
        }
        let m = [
            o[1] * f[2] - o[2] * f[1],
            o[2] * f[0] - o[0] * f[2],
            o[0] * f[1] - o[1] * f[0],
        ];
        let size = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
        rows.push((
            format!("moment, {}", c.case.name),
            format!(
                "{:.2} kN·m ({:.2}, {:.2}, {:.2})",
                size / 1000.0,
                m[0] / 1000.0,
                m[1] / 1000.0,
                m[2] / 1000.0
            ),
        ));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_in_the_structures_axes_and_in_words() {
        // A structure turned 90°: global +x is its −y (or +y): the length
        // is kept, rounding taken off.
        let o = offset(90.0, [10.0, 0.0, 5.0], [10.0, 0.5, 5.0]);
        assert!(((o[0] * o[0] + o[1] * o[1]).sqrt() - 0.5).abs() < 1e-12);
        assert_eq!(o[2], 0.0);
        assert_eq!(offset_words([0.0; 3]), "on it (no offset)");
        let w = offset_words([0.3, 0.4, 0.0]);
        assert!(w.contains("0.500 m long"), "{w}");
        assert!(w.contains("moment arm 0.500 m"), "{w}");
    }
}
