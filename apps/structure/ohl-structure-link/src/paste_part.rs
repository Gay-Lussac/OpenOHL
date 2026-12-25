// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Copying a part of a structure and pasting it** (2026-12-21): members
//! with the joints they end at, and the details of the joints that are whole
//! in the copy, put down at another place, turned or mirrored.
//!
//! - **Where it lands**: each joint is moved by the map chosen (one of the
//!   eight that keep the vertical, [`crate::joint_kinds::maps`]) and the move
//!   that brings the joint held onto the place chosen. A joint that comes to
//!   lie within a millimetre of one there **is** that one.
//! - **Nothing is doubled**: a member between two joints that have one
//!   already is not pasted again; one that would lie along another is left
//!   out; both are said.
//! - **The members' cross-sections** are turned so that their outlines lie
//!   where the map puts them ([`crate::mirror_roll::mapped_turn`]); a member
//!   whose turn cannot be worked out is said.
//! - **Names** are new ones; every field that names something is rewritten
//!   ([`ohl_structure_edit::refs`]).
//! - **What does not come along**: that a generator made it (a pasted part is
//!   made by hand), supports, the tick *reviewed*, the points and strings.
//! - **The joints' details** are put down as *Use this detail at other
//!   joints* does ([`crate::use_detail`]), each looked at in its new place;
//!   one that does not fit there is not written, and said. A joint where
//!   other members arrive too gets none.
//! - **A given buckling length** (`lk`) of a member that becomes longer is
//!   made longer in the same proportion, never shorter: on the safe side.
//!
//! Nothing of this says that the part holds at its new place: that is known
//! after a run only.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ohl_sections::SectionLibrary;
use ohl_structure_edit::clip::{Clip, What};
use ohl_structure_edit::edits::{next_id, point_value};
use ohl_structure_edit::generators::SAME;
use ohl_structure_edit::refs::{Names, rename};
use ohl_structure_edit::symmetry::Image;
use ohl_structures::bolts::BoltLibrary;
use ohl_structures::{LibraryItem, StructureType};
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, Value};

use crate::joint_kinds::Map;
use crate::use_detail::{UseAsk, use_detail, use_detail_plan};
use ohl_core::geometry::vec3::{add, cross, dot, norm, scale, sub};

/// A copy of the members `members` of a structure with the joints they end
/// at (and `joints`), and the details of the joints every member of which is
/// copied. Err: no member.
pub fn copy_part(
    doc: &DocumentMut,
    t: &StructureType,
    members: &BTreeSet<String>,
    joints: &BTreeSet<String>,
) -> Result<Clip, String> {
    let has = |j: &str| {
        t.members
            .iter()
            .filter(|m| m.nodes.iter().any(|n| n == j))
            .count()
    };
    let mut nodes: BTreeSet<&str> = joints.iter().map(String::as_str).collect();
    let mut arrive: BTreeMap<&str, usize> = BTreeMap::new();
    for m in t.members.iter().filter(|m| members.contains(&m.id)) {
        for n in &m.nodes {
            nodes.insert(n);
            *arrive.entry(n).or_default() += 1;
        }
    }
    if arrive.is_empty() {
        return Err("no member to copy: select the members of the part".to_owned());
    }
    let whole: BTreeSet<&str> = arrive
        .iter()
        .filter(|(j, n)| has(j) == **n)
        .map(|(j, _)| *j)
        .collect();
    let word = |x: &Table, k: &str| x.get(k).and_then(Item::as_str).map(str::to_owned);
    let mut out = DocumentMut::new();
    for (k, v) in doc.iter() {
        if !crate::clip_joint::KEPT.contains(&k) {
            continue;
        }
        let keep: Box<dyn Fn(&Table) -> bool> = match k {
            "node" => Box::new(|x| word(x, "id").is_some_and(|j| nodes.contains(j.as_str()))),
            "member" => Box::new(|x| word(x, "id").is_some_and(|m| members.contains(&m))),
            "connection" | "plate" | "splice" | "crossing" => {
                Box::new(|x| word(x, "joint").is_some_and(|j| whole.contains(j.as_str())))
            }
            "generator" => {
                Box::new(|x| word(x, "kind").as_deref() == Some(crate::layout_run::RECORD_KIND))
            }
            _ => Box::new(|_| true),
        };
        match v.as_array_of_tables() {
            Some(a) => {
                let mut rows = ArrayOfTables::new();
                for x in a.iter().filter(|x| keep(x)) {
                    let mut x = x.clone();
                    if k == "node" {
                        x.remove(crate::joint_review::REVIEWED_KEY);
                    }
                    rows.push(x);
                }
                if !rows.is_empty() {
                    out.insert(k, Item::ArrayOfTables(rows));
                }
            }
            None => {
                out.insert(k, v.clone());
            }
        }
    }
    let n = arrive.len();
    Ok(Clip {
        what: What::Part,
        source: t.id.clone(),
        of: format!("{} member(s), {n} joint(s)", members.len()),
        at: None,
        open: arrive
            .keys()
            .filter(|j| !whole.contains(*j))
            .map(|j| (*j).to_owned())
            .collect(),
        structure_version: t.version.unwrap_or(1),
        tables: out,
        used: DocumentMut::new(),
    })
}

/// A joint pasted this near another, m, and not on it, is said: most likely
/// it was meant to land there.
const NEARLY: f64 = 0.05;

/// Where a copy is put down.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// How it is turned or mirrored.
    pub map: Map,
    /// Where each of its joints goes.
    pub at: BTreeMap<String, [f64; 3]>,
}

impl Placed {
    /// The copy `part`, mapped by `map`, its joint `held` at `to`.
    pub fn held(part: &StructureType, map: Map, held: &str, to: [f64; 3]) -> Option<Self> {
        let from = place(part, held)?;
        Some(Self {
            at: part
                .nodes
                .iter()
                .map(|n| {
                    let p = n.point.map(|v| v.si());
                    (n.id.clone(), add(to, map.apply(sub(p, from))))
                })
                .collect(),
            map,
        })
    }

    /// Its image under the mirror (or both mirrors) with the signs `s`.
    pub fn image(&self, s: [f64; 3]) -> Self {
        let m = self.map.m;
        let m = [0, 1, 2].map(|i| m[i].map(|v| v * s[i]));
        let map = crate::joint_kinds::maps()
            .into_iter()
            .find(|x| (0..3).all(|i| (0..3).all(|k| (x.m[i][k] - m[i][k]).abs() < 1e-9)))
            .unwrap_or(Map {
                m,
                mirrors: self.map.mirrors != (s[0] * s[1] * s[2] < 0.0),
                name: "its image",
            });
        Self {
            map,
            at: self
                .at
                .iter()
                .map(|(k, p)| (k.clone(), [p[0] * s[0], p[1] * s[1], p[2] * s[2]]))
                .collect(),
        }
    }

    /// Its members as lines, to be drawn before it is pasted.
    pub fn lines(&self, part: &StructureType) -> Vec<[[f64; 3]; 2]> {
        part.members
            .iter()
            .filter_map(|m| Some([*self.at.get(&m.nodes[0])?, *self.at.get(&m.nodes[1])?]))
            .collect()
    }
}

/// The images a part pasted at a place has by the structure's symmetry, as
/// signs along x, y, z (none: no symmetry of everything).
pub fn images(t: &StructureType) -> Vec<[f64; 3]> {
    let (mut x, mut y, mut both) = (false, false, false);
    for s in ohl_structure_edit::body::symmetries(t).unwrap_or_default() {
        if !s.groups.is_empty() {
            continue;
        }
        for v in s.mirror.signs() {
            match (v[0] < 0.0, v[1] < 0.0) {
                (true, false) => x = true,
                (false, true) => y = true,
                _ => both = true,
            }
        }
    }
    let mut out = Vec::new();
    if x {
        out.push([-1.0, 1.0, 1.0]);
    }
    if y {
        out.push([1.0, -1.0, 1.0]);
    }
    if both || (x && y) {
        out.push([-1.0, -1.0, 1.0]);
    }
    out
}

/// What to paste with.
#[derive(Clone, Copy)]
pub struct PartAsk<'a> {
    /// The cross-sections.
    pub sections: &'a SectionLibrary,
    /// The bolts.
    pub bolts: &'a BoltLibrary,
    /// The structure's folder.
    pub dir: Option<&'a Path>,
    /// The joints' details too.
    pub details: bool,
    /// A group there with another cross-section: a new group (else the
    /// members take that group's section).
    pub new_groups: bool,
}

/// What a paste makes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pasted {
    /// The file after.
    pub text: String,
    /// The joints made.
    pub joints: Vec<String>,
    /// The joints there it landed on.
    pub on: Vec<String>,
    /// The members made.
    pub members: Vec<String>,
    /// The members there already, kept.
    pub kept: Vec<String>,
    /// The joints given a detail.
    pub detailed: Vec<String>,
    /// What was left out or has to be looked at, each in words.
    pub notes: Vec<String>,
    /// How long it took, s.
    pub seconds: f64,
}

fn place(t: &StructureType, j: &str) -> Option<[f64; 3]> {
    t.nodes
        .iter()
        .find(|n| n.id == j)
        .map(|n| n.point.map(|v| v.si()))
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() <= SAME)
}

fn parse(text: &str) -> Result<StructureType, String> {
    StructureType::parse(Path::new("structure.ohls"), text).map_err(|e| e.message)
}

/// The structure being pasted into, as it grows.
struct Work {
    joints: Vec<(String, [f64; 3])>,
    members: Vec<(String, [String; 2])>,
    groups: BTreeMap<String, Option<String>>,
}

impl Work {
    fn at(&self, j: &str) -> Option<[f64; 3]> {
        self.joints.iter().find(|x| x.0 == j).map(|x| x.1)
    }

    fn joint_near(&self, p: [f64; 3]) -> Option<&str> {
        self.joints
            .iter()
            .find(|x| near(x.1, p))
            .map(|x| x.0.as_str())
    }

    /// The member there between two joints, either way round.
    fn between(&self, a: &str, b: &str) -> Option<&str> {
        self.members
            .iter()
            .find(|m| (m.1[0] == a && m.1[1] == b) || (m.1[0] == b && m.1[1] == a))
            .map(|m| m.0.as_str())
    }

    /// The member there a new one from `a` to `b` would lie along.
    fn along(&self, a: [f64; 3], b: [f64; 3]) -> Option<&str> {
        let l = norm(sub(b, a));
        let d = scale(sub(b, a), 1.0 / l);
        self.members
            .iter()
            .find(|m| {
                let (Some(p), Some(q)) = (self.at(&m.1[0]), self.at(&m.1[1])) else {
                    return false;
                };
                let off = |x: [f64; 3]| norm(cross(sub(x, a), d));
                if off(p) > SAME || off(q) > SAME {
                    return false;
                }
                let (s, e) = (dot(sub(p, a), d), dot(sub(q, a), d));
                s.max(e).min(l) - s.min(e).max(0.0) > SAME
            })
            .map(|m| m.0.as_str())
    }
}

/// `clip` pasted into `text` at each of `places`.
pub fn paste_part(
    text: &str,
    clip: &Clip,
    places: &[Placed],
    ask: &PartAsk<'_>,
) -> Result<Pasted, String> {
    let start = std::time::Instant::now();
    let (part_text, part) = clip.structure()?;
    let t = parse(text)?;
    // A section nothing here knows: nothing could be calculated with it.
    let known = |s: &str| {
        ask.sections.section(s).is_some()
            || t.sections
                .iter()
                .any(|x| x.get("id").and_then(|v| v.as_str()) == Some(s))
    };
    let missing: BTreeSet<&str> = part
        .members
        .iter()
        .filter_map(|m| m.section.as_deref())
        .filter(|s| !known(s))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "no section library here has {}: add it first (Libraries)",
            missing.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
    let mut doc: DocumentMut = text.parse().map_err(|e| format!("not TOML: {e}"))?;
    ohl_structure_edit::raise_version(&mut doc, i64::from(clip.structure_version));
    let mut out = Pasted::default();
    for g in ohl_structure_edit::clip::bring_grades(&mut doc, clip) {
        out.notes.push(format!(
            "bolt grade {g} has other strengths in this structure: the ones here count"
        ));
    }
    let mut w = Work {
        joints: t
            .nodes
            .iter()
            .map(|n| (n.id.clone(), n.point.map(|v| v.si())))
            .collect(),
        members: t
            .members
            .iter()
            .map(|m| (m.id.clone(), m.nodes.clone()))
            .collect(),
        groups: BTreeMap::new(),
    };
    for m in &t.members {
        if let Some(g) = &m.group {
            w.groups
                .entry(g.clone())
                .or_insert_with(|| m.section.clone());
        }
    }
    // A group of the copy whose section is another here: its new name, or
    // the section there.
    let mut renamed: BTreeMap<String, String> = BTreeMap::new();
    let mut taken_section: BTreeMap<String, Option<String>> = BTreeMap::new();
    for m in &part.members {
        let Some(g) = &m.group else { continue };
        if renamed.contains_key(g) || taken_section.contains_key(g) {
            continue;
        }
        let Some(there) = w.groups.get(g).filter(|s| **s != m.section).cloned() else {
            continue;
        };
        let name = |s: &Option<String>| s.clone().unwrap_or_else(|| "no section".to_owned());
        if ask.new_groups {
            let new = next_id(w.groups.keys().map(String::as_str), &format!("{g}-1"));
            out.notes.push(format!(
                "group {g} has {} here, not {}: pasted as group {new}",
                name(&there),
                name(&m.section)
            ));
            w.groups.insert(new.clone(), m.section.clone());
            renamed.insert(g.clone(), new);
        } else {
            out.notes.push(format!(
                "group {g} has {} here, not {}: its members take {}",
                name(&there),
                name(&m.section),
                name(&there)
            ));
            taken_section.insert(g.clone(), there);
        }
    }
    // Where each whole joint of the copy went, once per place.
    let mut landed: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let part_doc: DocumentMut = part_text
        .parse()
        .map_err(|e| format!("the copy does not read: {e}"))?;
    for p in places {
        one_place(
            &mut doc,
            &mut out,
            &mut w,
            &part,
            &part_doc,
            p,
            ask,
            &renamed,
            &taken_section,
            &mut landed,
        )?;
    }
    // A joint pasted onto a member, not joined to it.
    for j in &out.joints {
        let Some(p) = w.at(j) else { continue };
        for (m, [a, b]) in &w.members {
            let (Some(a), Some(b)) = (w.at(a), w.at(b)) else {
                continue;
            };
            let l = norm(sub(b, a));
            let s = dot(sub(p, a), sub(b, a)) / (l * l);
            if s * l > SAME && (1.0 - s) * l > SAME && norm(cross(sub(p, a), sub(b, a))) / l <= SAME
            {
                out.notes.push(format!(
                    "{j} lies on {m} and is not joined to it: insert a joint on {m} there"
                ));
            }
        }
    }
    // One that nearly lands on another is not joined to it.
    for j in &out.joints {
        let Some(p) = w.at(j) else { continue };
        for (o, q) in w.joints.iter().filter(|x| !out.joints.contains(&x.0)) {
            let d = norm(sub(*q, p));
            if d <= NEARLY {
                out.notes.push(format!(
                    "{j} lies {:.0} mm from {o} and is not joined to it",
                    d * 1000.0
                ));
            }
        }
    }
    // Beside the joints it lands on, one that was joined to more where it was
    // copied hangs free here: said, as from the picture it may look joined.
    for p in places {
        let on: Vec<f64> =
            p.at.values()
                .filter(|a| {
                    w.joints
                        .iter()
                        .any(|(j, q)| out.on.contains(j) && near(**a, *q))
                })
                .map(|a| a[2])
                .collect();
        let free: Vec<&str> = clip
            .open
            .iter()
            .filter_map(|j| p.at.get(j))
            .filter(|a| on.iter().any(|z| (z - a[2]).abs() <= SAME))
            .filter_map(|a| w.joints.iter().find(|(_, q)| near(*a, *q)))
            .map(|(j, _)| j.as_str())
            .filter(|j| out.joints.iter().any(|x| x == j))
            .collect();
        if !free.is_empty() {
            out.notes.push(format!(
                "{} land on no joint here and are joined to nothing but the part itself",
                free.join(", ")
            ));
        }
    }
    // A joint looked at before has other members now.
    for j in &out.on {
        if let Some(x) = ohl_structure_edit::edits::entry(&mut doc, "node", "id", j)
            && x.remove(crate::joint_review::REVIEWED_KEY).is_some()
        {
            out.notes
                .push(format!("{j} was ticked as reviewed: to be looked at again"));
        }
    }
    out.text = doc.to_string();
    if ask.details {
        details(&mut out, &part_text, &part, &landed, ask)?;
    }
    out.seconds = start.elapsed().as_secs_f64();
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn one_place(
    doc: &mut DocumentMut,
    out: &mut Pasted,
    w: &mut Work,
    part: &StructureType,
    part_doc: &DocumentMut,
    p: &Placed,
    ask: &PartAsk<'_>,
    renamed: &BTreeMap<String, String>,
    taken_section: &BTreeMap<String, Option<String>>,
    landed: &mut BTreeMap<String, BTreeSet<String>>,
) -> Result<(), String> {
    let rows = |key: &str| -> Vec<Table> {
        part_doc
            .get(key)
            .and_then(Item::as_array_of_tables)
            .map(|a| a.iter().cloned().collect())
            .unwrap_or_default()
    };
    let id_of = |x: &Table| x.get("id").and_then(Item::as_str).unwrap_or("").to_owned();
    // The joints.
    let mut joint: BTreeMap<String, String> = BTreeMap::new();
    for mut x in rows("node") {
        let id = id_of(&x);
        let Some(at) = p.at.get(&id).copied() else {
            continue;
        };
        if let Some(there) = w.joint_near(at) {
            let there = there.to_owned();
            if !out.on.contains(&there) && !out.joints.contains(&there) {
                out.on.push(there.clone());
            }
            joint.insert(id, there);
            continue;
        }
        let new = free_id(w.joints.iter().map(|j| j.0.as_str()), &id);
        x.insert("id", toml_edit::value(new.as_str()));
        x.insert("point", point_value(at));
        x.remove("made_by");
        // (A string hangs, a foot stands where the copy was, not here.)
        x.remove("kind");
        if x.remove("support").is_some() {
            out.notes.push(format!(
                "{id} stands on its foundation: {new} does not, give it a support if it should"
            ));
        }
        crate::use_detail::push(doc, "node", x);
        w.joints.push((new.clone(), at));
        out.joints.push(new.clone());
        joint.insert(id, new);
    }
    // The members: those made, then the names they give each other.
    let mut member: BTreeMap<String, String> = BTreeMap::new();
    let mut made: Vec<String> = Vec::new();
    for mut x in rows("member") {
        let id = id_of(&x);
        let Some(m) = part.members.iter().find(|m| m.id == id) else {
            continue;
        };
        let (Some(a), Some(b)) = (joint.get(&m.nodes[0]), joint.get(&m.nodes[1])) else {
            continue;
        };
        if a == b {
            out.notes
                .push(format!("{id} would have both its ends at {a}: left out"));
            continue;
        }
        let (Some(pa), Some(pb)) = (w.at(a), w.at(b)) else {
            continue;
        };
        if let Some(there) = w.between(a, b) {
            let there = there.to_owned();
            if !out.kept.contains(&there) && !out.members.contains(&there) {
                out.kept.push(there.clone());
            }
            member.insert(id, there);
            continue;
        }
        if let Some(there) = w.along(pa, pb) {
            out.notes
                .push(format!("{id} would lie along {there}: left out"));
            continue;
        }
        let (Some(qa), Some(qb)) = (place(part, &m.nodes[0]), place(part, &m.nodes[1])) else {
            continue;
        };
        let unit = |v: [f64; 3]| scale(v, 1.0 / norm(v).max(1e-12));
        let was = unit(p.map.apply(sub(qb, qa)));
        let now = unit(sub(pb, pa));
        // (Stretched: turned by the least turn that takes its line there.)
        let onto = |v: [f64; 3]| crate::use_detail::between(was, now, p.map.apply(v));
        let image = crate::mirror_roll::mapped_turn(part, ask.sections, m, &onto, [pa, pb]);
        let new = free_id(w.members.iter().map(|m| m.0.as_str()), &id);
        x.insert("id", toml_edit::value(new.as_str()));
        x.remove("made_by");
        let ends = match &image {
            Image::Turned {
                orientation,
                reversed,
                ..
            } => {
                for k in ["reference", "roll", "orientation"] {
                    x.remove(k);
                }
                if let Some(o) = orientation {
                    x.insert("orientation", toml_edit::value(o.as_str()));
                }
                if *reversed { [b, a] } else { [a, b] }
            }
            Image::Unknown => {
                out.notes.push(format!(
                    "how {new} (as {id}) has to be turned about its axis is not known (its \
                     section is in no library here): look at it"
                ));
                [a, b]
            }
            Image::Untold => [a, b],
        };
        let mut nodes = Array::new();
        nodes.extend(ends.iter().map(|j| j.as_str()));
        x.insert("nodes", Item::Value(Value::Array(nodes)));
        if let Some(g) = &m.group {
            if let Some(g) = renamed.get(g) {
                x.insert("group", toml_edit::value(g.as_str()));
            }
            match taken_section.get(g) {
                Some(Some(s)) => {
                    x.insert("section", toml_edit::value(s.as_str()));
                }
                Some(None) => {
                    x.remove("section");
                }
                None => {}
            }
        }
        // A buckling length follows a longer member, never a shorter one.
        let k = norm(sub(pb, pa)) / norm(sub(qb, qa)).max(1e-9);
        if k > 1.0 + 1e-3
            && let Some(l) = length(x.get("lk"))
        {
            x.insert(
                "lk",
                toml_edit::value(format!("{} m", (l * k * 1000.0).ceil() / 1000.0)),
            );
            out.notes.push(format!(
                "{new} is {:.0} % longer than {id}: its buckling length made longer alike",
                (k - 1.0) * 100.0
            ));
        }
        crate::use_detail::push(doc, "member", x);
        if let Image::Turned { roll, .. } = image {
            ohl_structure_edit::edits::set_member_roll(doc, &new, roll);
        }
        w.members.push((new.clone(), [a.clone(), b.clone()]));
        out.members.push(new.clone());
        made.push(new.clone());
        member.insert(id, new);
    }
    for m in &made {
        if let Some(x) = ohl_structure_edit::edits::entry(doc, "member", "id", m) {
            // Pieces of a member cut at an attachment point: of the copy,
            // not of the one copied.
            let from = x.get("cut_from").and_then(Item::as_str);
            if let Some(n) = from.and_then(|c| member.get(c)) {
                x.insert("cut_from", toml_edit::value(n.as_str()));
            }
            // (Its joints and its own name are the new ones already.)
            let crossing = x
                .get("design")
                .and_then(Item::as_table_like)
                .and_then(|d| d.get("crossing"))
                .and_then(Item::as_str)
                .map(str::to_owned);
            if let Some(c) = crossing
                && let Some(d) = x.get_mut("design").and_then(Item::as_table_like_mut)
            {
                match member.get(&c) {
                    Some(n) => {
                        d.insert("crossing", toml_edit::value(n.as_str()));
                    }
                    None => {
                        d.remove("crossing");
                        out.notes.push(format!(
                            "{m} crossed {c}, which was not copied: no crossing member given"
                        ));
                    }
                }
            }
        }
    }
    // The splices of the whole joints: the members run on there too.
    for mut x in rows("splice") {
        let id = id_of(&x);
        let at = x
            .get("joint")
            .and_then(Item::as_str)
            .unwrap_or("")
            .to_owned();
        out.notes.push(format!(
            "the splice {id} at {at} is not pasted: give {} its own",
            joint.get(&at).map_or("that joint", String::as_str)
        ));
        let _ = rename(&mut x, "splice", &mut |_: Names, _| None);
    }
    for (from, to) in &joint {
        landed.entry(from.clone()).or_default().insert(to.clone());
    }
    Ok(())
}

/// The details of the copy's whole joints, where they landed.
fn details(
    out: &mut Pasted,
    part_text: &str,
    part: &StructureType,
    landed: &BTreeMap<String, BTreeSet<String>>,
    ask: &PartAsk<'_>,
) -> Result<(), String> {
    for (from, to) in landed {
        let given = part.connections.iter().any(|c| c.joint == *from)
            || part.plates.iter().any(|p| p.joint == *from)
            || part.crossings.iter().any(|c| c.joint == *from);
        if !given {
            continue;
        }
        // Those with a detail already keep it.
        let now = parse(&out.text)?;
        let bare: BTreeSet<String> = to
            .iter()
            .filter(|j| {
                !now.connections.iter().any(|c| c.joint == **j)
                    && !now.plates.iter().any(|p| p.joint == **j)
            })
            .cloned()
            .collect();
        for j in to.difference(&bare) {
            out.notes
                .push(format!("{j} has a detail already: kept, not {from}'s"));
        }
        if bare.is_empty() {
            continue;
        }
        let use_ask = UseAsk {
            sections: ask.sections,
            bolts: ask.bolts,
            dir: ask.dir,
            limit_deg: crate::joint_kinds_near::NEAR_DEG,
            sizes: true,
            only: Some(&bare),
        };
        let plan = match use_detail_plan(&out.text, (part_text, from), &use_ask) {
            Ok(p) => p,
            Err(e) => {
                out.notes.push(format!("no details pasted: {e}"));
                return Ok(());
            }
        };
        let mut at = BTreeSet::new();
        for j in &bare {
            match plan.uses.iter().find(|u| u.joint == *j) {
                Some(u) if u.taken() => {
                    at.insert(j.clone());
                }
                Some(u) => out.notes.push(format!(
                    "{from}'s detail is not given to {j}: {}",
                    u.why_not
                        .clone()
                        .or(u.asks().map(str::to_owned))
                        .unwrap_or_default()
                )),
                None => out.notes.push(format!(
                    "{from}'s detail is not given to {j}: {}",
                    plan.left
                        .iter()
                        .find(|l| l.0 == *j)
                        .map_or("other members arrive there", |l| l.1.as_str())
                )),
            }
        }
        if !at.is_empty() {
            out.text = use_detail(&out.text, (part_text, from), &use_ask, &plan, &at)?;
            out.detailed.extend(at);
        }
    }
    Ok(())
}

/// `like` where no id there is that, else the next free one like it.
fn free_id<'a>(taken: impl Iterator<Item = &'a str> + Clone, like: &str) -> String {
    if taken.clone().any(|t| t == like) {
        next_id(taken, like)
    } else {
        like.to_owned()
    }
}

/// A length written as text or as metres, m.
fn length(x: Option<&Item>) -> Option<f64> {
    match x? {
        Item::Value(Value::String(s)) => s
            .value()
            .parse::<ohl_core::units::Length>()
            .ok()
            .map(ohl_core::units::Length::si),
        i => i.as_float().or(i.as_integer().map(|v| v as f64)),
    }
}
