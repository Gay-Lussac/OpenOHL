// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Height extensions (`[[extension]]`) and their bodies (decisions 17 and
//! 20 of *Building structures*).
//!
//! An extension lengthens the structure below its reference level (the
//! feet, `foot`): placed, everything above the feet rises by its `dz`. At
//! levels 1 and 2 a name and a `dz` are enough. At level 3 an extension
//! may carry its own **body** — the piece between the ground and the
//! feet, its joints and members — and **leg extensions**, one leg longer
//! than the others (format version 3):
//!
//! ```toml
//! [[extension]]
//! name = "+3"
//! dz = "3 m"
//!
//! [[extension.node]]          # the piece, below the feet: z from foot − dz to foot
//! id = "E3-1"
//! point = ["-3.5 m", "-3.5 m", "-3 m"]
//! support = "pinned"
//!
//! [[extension.member]]        # joints of the piece or of the body, by id
//! id = "E3-M1"
//! nodes = ["E3-1", "body-L0-3"]
//! section = "L-61x7"
//!
//! [[extension.leg]]           # one leg longer: leg A, B, C, D or a joint id
//! leg = "A"
//! dz = "1 m"
//! ```
//!
//! **The rule** ([`StructureType::extended`]), in the structure's own axes
//! (the body is not moved; placed, the whole rises by `dz`):
//!
//! 1. A **body extension** adds its joints and members to the body's. A
//!    body joint that a member of the extension reaches stands on the
//!    extension: its support (and spring) is dropped; the extension's own
//!    joints carry the supports written on them.
//! 2. A **leg extension** lowers one support joint by its `dz`: leg A, B,
//!    C, D is the joint in the quarter x > 0, y > 0 (A), x < 0, y > 0
//!    (B), x < 0, y < 0 (C), x > 0, y < 0 (D) — among the supported joints
//!    when there are any, else among all joints — the lowest one there
//!    (two equally low: name the joint by its id). The joint slides along
//!    its **leg member** (of the members ending at it, the one rising most
//!    steeply to a joint above) until it is `dz` lower, so the leg member
//!    is stretched along its own line; with no member rising from it, it
//!    moves straight down. Every member ending at it follows it.
//!
//! **A set of leg extensions** (`[[leg_extension]]`, format version 40,
//! decided 2026-12-13): lengths any leg of the structure may take, each a
//! name and the `dz` its support goes lower (0: the leg as drawn). A
//! placed structure chooses one per leg (the line file's `legs`: leg A, B,
//! C, D or a joint id → a leg extension's name); each chosen leg is
//! lowered by the same rule as an extension's own leg, after the
//! extension's body. A leg chosen there replaces the extension's own leg
//! extension at that joint (the chosen length is the leg's length):
//!
//! ```toml
//! [[leg_extension]]
//! name = "+1.5"
//! dz = "1.5 m"
//! ```

use std::collections::{BTreeMap, BTreeSet};

use ohl_core::units::Length;
use serde::Deserialize;

use crate::structures::{StructureType, TypeMember, TypeNode};

/// Distance under which two positions or heights are one, m.
const SAME: f64 = 1e-3;

/// The legs named by a letter, with the signs of their quarter (x, y).
pub const LEGS: [(&str, [f64; 2]); 4] = [
    ("A", [1.0, 1.0]),
    ("B", [-1.0, 1.0]),
    ("C", [-1.0, -1.0]),
    ("D", [1.0, -1.0]),
];

/// A named height extension.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extension {
    /// Name, e.g. `"+3"`.
    pub name: String,
    /// Height added to every attachment point.
    pub dz: Length,
    /// Its body's joints, below the feet (level 3).
    #[serde(rename = "node", default)]
    pub nodes: Vec<TypeNode>,
    /// Its body's members, between its joints and the body's (level 3).
    #[serde(rename = "member", default)]
    pub members: Vec<TypeMember>,
    /// Legs made longer (level 3).
    #[serde(rename = "leg", default)]
    pub legs: Vec<LegExtension>,
}

/// One leg made longer than the others.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LegExtension {
    /// `"A"`, `"B"`, `"C"`, `"D"` (by quarter) or a joint id.
    pub leg: String,
    /// How much lower its support goes.
    pub dz: Length,
}

/// One length of the type's set of leg extensions (`[[leg_extension]]`,
/// version 40): any leg may take it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LegLength {
    /// Name, e.g. `"+1.5"`.
    pub name: String,
    /// How much lower the leg's support goes (0: the leg as drawn).
    pub dz: Length,
}

/// Each leg's own leg extension on a placed structure: the leg (`"A"`,
/// `"B"`, `"C"`, `"D"` by quarter, or a joint id) → the name of one of the
/// type's [`LegLength`]s. Empty: every leg as the extension makes it.
pub type LegChoice = BTreeMap<String, String>;

/// The structure file version of the set of leg extensions
/// (`[[leg_extension]]`, decided 2026-12-13).
pub const LEG_EXTENSIONS_VERSION: u32 = 40;

impl Extension {
    /// A name and a `dz` only (as at levels 1 and 2).
    pub fn plain(name: &str, dz: f64) -> Self {
        Self {
            name: name.to_owned(),
            dz: Length::from_meters(dz),
            nodes: Vec::new(),
            members: Vec::new(),
            legs: Vec::new(),
        }
    }

    /// It has joints or members of its own.
    pub fn has_body(&self) -> bool {
        !self.nodes.is_empty() || !self.members.is_empty()
    }

    /// It changes the structure model: a body or leg extensions.
    pub fn changes_model(&self) -> bool {
        self.has_body() || !self.legs.is_empty()
    }
}

/// The joints and members of a structure with an extension, in its own
/// axes ([`StructureType::extended`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExtendedBody {
    /// The body's joints then the extension's; supports and positions as
    /// the rule makes them.
    pub nodes: Vec<TypeNode>,
    /// The body's members then the extension's.
    pub members: Vec<TypeMember>,
    /// Ids of the extension's own joints and members.
    pub added: BTreeSet<String>,
    /// Body joints standing on the extension (their supports dropped).
    pub unsupported: Vec<String>,
    /// Joints lowered by a leg extension: joint, leg as written.
    pub lowered: Vec<(String, String)>,
    /// The legs chosen one by one ([`LegChoice`]): joint, leg as written,
    /// the leg extension's name and its `dz`, m (0 included).
    pub chosen: Vec<(String, String, String, f64)>,
}

impl StructureType {
    /// The extension `name`.
    pub fn extension(&self, name: &str) -> Option<&Extension> {
        self.extensions.iter().find(|e| e.name == name)
    }

    /// The leg extension `name` of the type's set.
    pub fn leg_extension(&self, name: &str) -> Option<&LegLength> {
        self.leg_extensions.iter().find(|e| e.name == name)
    }

    /// The joints and members with extension `extension` (none: the body
    /// as written), by the rule of [`mod@crate::extensions`]; an extension
    /// without a body or legs gives the body as written.
    pub fn extended(&self, extension: Option<&str>) -> Result<ExtendedBody, String> {
        self.extended_legs(extension, &LegChoice::new())
    }

    /// [`StructureType::extended`] with each leg's own leg extension
    /// `legs` (the rule of [`mod@crate::extensions`]: a chosen leg replaces
    /// the extension's own leg at its joint); empty: the same as
    /// [`StructureType::extended`]. A leg the type cannot find, a leg
    /// extension it does not hold, or two legs naming one joint are
    /// refused, naming them.
    pub fn extended_legs(
        &self,
        extension: Option<&str>,
        legs: &LegChoice,
    ) -> Result<ExtendedBody, String> {
        let e = self.extended_borrowed(extension, legs)?;
        Ok(ExtendedBody {
            nodes: e.nodes,
            members: e.members.into_iter().cloned().collect(),
            added: e.added,
            unsupported: e.unsupported,
            lowered: e.lowered,
            chosen: e.chosen,
        })
    }

    /// Whether [`StructureType::extended_legs`] takes `extension` and
    /// `legs`: its error, else nothing — without copying the members
    /// (2026-12-19: the copies a third of placing the structures of a
    /// country network, for the leg check alone).
    pub fn check_legs(&self, extension: Option<&str>, legs: &LegChoice) -> Result<(), String> {
        self.extended_borrowed(extension, legs).map(|_| ())
    }

    /// [`StructureType::extended_legs`] with its members borrowed (none of
    /// them is changed): what the stick drawing takes of it without
    /// copying every member (2026-12-19: the copies a third of placing the
    /// structures of a country network with the masts' outlines).
    pub(crate) fn extended_borrowed(
        &self,
        extension: Option<&str>,
        legs: &LegChoice,
    ) -> Result<Extended<'_>, String> {
        let mut out = Extended {
            nodes: self.nodes.clone(),
            members: self.members.iter().collect(),
            added: BTreeSet::new(),
            unsupported: Vec::new(),
            lowered: Vec::new(),
            chosen: Vec::new(),
        };
        let e =
            match extension {
                None => None,
                Some(name) => Some(self.extension(name).ok_or_else(|| {
                    format!("structure type {}: no extension \"{name}\"", self.id)
                })?),
            };
        if let Some(e) = e.filter(|e| e.has_body()) {
            let reached: BTreeSet<&str> = e
                .members
                .iter()
                .flat_map(|m| m.nodes.iter().map(String::as_str))
                .collect();
            for n in out.nodes.iter_mut() {
                if reached.contains(n.id.as_str()) && stands(n) {
                    n.support = None;
                    n.spring = None;
                    out.unsupported.push(n.id.clone());
                }
            }
            out.added.extend(e.nodes.iter().map(|n| n.id.clone()));
            out.added.extend(e.members.iter().map(|m| m.id.clone()));
            out.nodes.extend(e.nodes.iter().cloned());
            out.members.extend(e.members.iter());
        }
        // The legs chosen one by one first: the extension's own legs do
        // not lower their joints again.
        let mut chosen: Vec<(usize, &str, &str, f64)> = Vec::new();
        for (leg, name) in legs {
            let bad = |m: String| format!("leg {leg}: {m}");
            let l = self.leg_extension(name).ok_or_else(|| {
                bad(format!(
                    "structure type {} has no leg extension \"{name}\"",
                    self.id
                ))
            })?;
            let k = leg_joint(&out.nodes, leg).map_err(bad)?;
            if let Some(other) = chosen.iter().find(|c| c.0 == k) {
                return Err(bad(format!(
                    "joint {} is chosen by leg {} too",
                    out.nodes[k].id, other.1
                )));
            }
            chosen.push((k, leg.as_str(), name.as_str(), l.dz.si()));
        }
        let mut lower: Vec<(usize, String, f64)> = Vec::new();
        if let Some(e) = e {
            for leg in &e.legs {
                let bad = |m: String| format!("extension {}: leg {}: {m}", e.name, leg.leg);
                let k = leg_joint(&out.nodes, &leg.leg).map_err(bad)?;
                if chosen.iter().any(|c| c.0 == k) {
                    continue;
                }
                if lower.iter().any(|l| l.0 == k) {
                    return Err(bad(format!(
                        "joint {} is lowered by another leg",
                        out.nodes[k].id
                    )));
                }
                lower.push((k, leg.leg.clone(), leg.dz.si()));
            }
        }
        for (k, leg, dz) in lower {
            lower_leg(&mut out, k, dz);
            out.lowered.push((out.nodes[k].id.clone(), leg));
        }
        for (k, leg, name, dz) in chosen {
            if dz > 0.0 {
                lower_leg(&mut out, k, dz);
                out.lowered.push((out.nodes[k].id.clone(), leg.to_owned()));
            }
            out.chosen
                .push((out.nodes[k].id.clone(), leg.to_owned(), name.to_owned(), dz));
        }
        Ok(out)
    }

    /// The extensions as read: ids unique and known, the piece below the
    /// feet, legs known and lowered.
    pub(crate) fn check_extensions(&self) -> Result<(), String> {
        let foot = self.foot_level();
        for e in &self.extensions {
            let bad = |m: String| Err(format!("extension {}: {m}", e.name));
            let mut joints: BTreeSet<&str> = self.nodes.iter().map(|n| n.id.as_str()).collect();
            for n in &e.nodes {
                if n.id.is_empty() || !joints.insert(n.id.as_str()) {
                    return bad(format!("joint \"{}\": empty or given twice", n.id));
                }
                let z = n.point[2].si();
                if z < foot - e.dz.si() - SAME || z > foot + SAME {
                    return bad(format!(
                        "joint {}: its piece is below the feet, z from {:.3} to {:.3} m",
                        n.id,
                        foot - e.dz.si(),
                        foot
                    ));
                }
            }
            let mut members: BTreeSet<&str> = self.members.iter().map(|m| m.id.as_str()).collect();
            for m in &e.members {
                if m.id.is_empty() || !members.insert(m.id.as_str()) {
                    return bad(format!("member \"{}\": empty or given twice", m.id));
                }
                for n in &m.nodes {
                    if !joints.contains(n.as_str()) {
                        return bad(format!("member {}: no joint \"{n}\"", m.id));
                    }
                }
                if m.nodes[0] == m.nodes[1] {
                    return bad(format!("member {}: both ends at the same joint", m.id));
                }
            }
            if e.has_body() && !above_zero(e.dz.si()) {
                return bad("a body below the feet needs dz above 0".into());
            }
            let mut legs = BTreeSet::new();
            for l in &e.legs {
                if !LEGS.iter().any(|x| x.0 == l.leg) && !joints.contains(l.leg.as_str()) {
                    return bad(format!(
                        "leg \"{}\": A, B, C, D or the id of a joint",
                        l.leg
                    ));
                }
                if !above_zero(l.dz.si()) {
                    return bad(format!("leg {}: dz above 0", l.leg));
                }
                if !legs.insert(l.leg.as_str()) {
                    return bad(format!("leg {}: given twice", l.leg));
                }
            }
        }
        let mut names = BTreeSet::new();
        for l in &self.leg_extensions {
            if l.name.trim().is_empty() || !names.insert(l.name.as_str()) {
                return Err(format!(
                    "leg extension \"{}\": empty or given twice",
                    l.name
                ));
            }
            let dz = l.dz.si();
            if !(dz.is_finite() && dz >= 0.0) {
                return Err(format!("leg extension {}: dz 0 or above", l.name));
            }
        }
        Ok(())
    }
}

/// [`ExtendedBody`] with its members borrowed from the type and its
/// extension ([`StructureType::extended_borrowed`]).
#[derive(Debug)]
pub(crate) struct Extended<'a> {
    pub(crate) nodes: Vec<TypeNode>,
    pub(crate) members: Vec<&'a TypeMember>,
    added: BTreeSet<String>,
    unsupported: Vec<String>,
    lowered: Vec<(String, String)>,
    chosen: Vec<(String, String, String, f64)>,
}

/// Lowers joint `k` of `out` by `drop`, m, along its leg member (of the
/// members ending at it, the one rising most steeply to a joint above), or
/// straight down with none.
fn lower_leg(out: &mut Extended<'_>, k: usize, drop: f64) {
    let at = out.nodes[k].point.map(|v| v.si());
    let id = out.nodes[k].id.clone();
    let pos = |j: &str| {
        out.nodes
            .iter()
            .find(|n| n.id == j)
            .map(|n| n.point.map(|v| v.si()))
    };
    let along = out
        .members
        .iter()
        .filter_map(|m| {
            let other = match (&m.nodes[0], &m.nodes[1]) {
                (a, b) if *a == id => b,
                (a, b) if *b == id => a,
                _ => return None,
            };
            let o = pos(other)?;
            let d = [at[0] - o[0], at[1] - o[1], at[2] - o[2]];
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            (d[2] < -SAME).then_some((-d[2] / len, d))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|x| x.1);
    let to = match along {
        Some(d) => [0, 1, 2].map(|i| at[i] + d[i] * drop / -d[2]),
        None => [at[0], at[1], at[2] - drop],
    };
    out.nodes[k].point = to.map(Length::from_meters);
}

/// The joint leg `leg` names among `nodes`: a joint id, or a letter's
/// quarter (supported joints first), the lowest there.
fn leg_joint(nodes: &[TypeNode], leg: &str) -> Result<usize, String> {
    if let Some(k) = nodes.iter().position(|n| n.id == leg) {
        return Ok(k);
    }
    let sign = LEGS
        .iter()
        .find(|x| x.0 == leg)
        .map(|x| x.1)
        .ok_or("A, B, C, D or the id of a joint")?;
    let supported = nodes.iter().any(stands);
    let mut inside: Vec<(usize, f64)> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| !supported || stands(n))
        .filter(|(_, n)| n.point[0].si() * sign[0] > SAME && n.point[1].si() * sign[1] > SAME)
        .map(|(k, n)| (k, n.point[2].si()))
        .collect();
    inside.sort_by(|a, b| a.1.total_cmp(&b.1));
    match inside.as_slice() {
        [] => Err(format!(
            "no {}joint in its quarter",
            if supported { "supported " } else { "" }
        )),
        [a, b, ..] if b.1 - a.1 <= SAME => Err(format!(
            "joints {} and {} are equally low: name the joint",
            nodes[a.0].id, nodes[b.0].id
        )),
        [a, ..] => Ok(a.0),
    }
}

/// Whether `n` stands on something: a support, or springs alone, which the
/// finite-element model holds it by too (2026-12-24; before, a foot with
/// springs alone kept them on an extension, held at its old height).
fn stands(n: &TypeNode) -> bool {
    n.support.is_some() || n.spring.is_some()
}

/// Above 0 (not NaN).
fn above_zero(v: f64) -> bool {
    v > 0.0
}
