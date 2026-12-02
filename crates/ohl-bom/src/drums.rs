// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The drum proposal (2026-12-02): how the sections' wires could fill
//! drums of a wire type's maximum length — the longest piece delivered in
//! one length, the wire library's `max_length` ([`ohl_cables::Cable::
//! max_length`]), or the cost file's for an estimate
//! ([`crate::cost::OrderCable::max_length`], which replaces it, said in
//! the output).
//!
//! The rule, a **proposal, not an optimum**, never changing a length:
//!
//! - each section's wires (each subconductor of its bundle) and each
//!   jumper's, by the **order length** per wire where the wire type has a
//!   stringing allowance, else the cut length;
//! - a wire longer than the drum is cut into pieces — full drums, then the
//!   rest — and **each joint is listed**: a joint in a section is a design
//!   decision (where it may be, whether it is allowed), never hidden;
//! - the pieces of one wire type are packed onto its drums by **first-fit
//!   decreasing** (longest first, each onto the first drum it fits on);
//! - two sections (or jumpers) may share a drum, cut on site; one drum
//!   never carries two pieces of the same section: the wires of a bundle
//!   are pulled together, each from its own drum.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use ohl_core::text::csv_field;
use serde::Serialize;

use crate::{JumperLength, SectionLength, cost};

/// One piece of wire on a drum.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DrumPiece {
    /// `"section"` or `"jumper"`.
    pub kind: String,
    /// The section's or jumper's id.
    pub id: String,
    /// Which wire of its bundle, from 1.
    pub wire: u32,
    /// Which piece of that wire, from 1.
    pub piece: u32,
    /// Pieces the wire is cut into (more than 1: joints in it).
    pub pieces: u32,
    /// Its length, m.
    pub length_m: f64,
}

impl DrumPiece {
    /// `S2 wire 1`, `S2 wire 1 piece 2/3`, `jumper J1 wire 1`.
    pub fn label(&self) -> String {
        let id = if self.kind == "jumper" {
            format!("jumper {}", self.id)
        } else {
            self.id.clone()
        };
        if self.pieces > 1 {
            format!(
                "{id} wire {} piece {}/{}",
                self.wire, self.piece, self.pieces
            )
        } else {
            format!("{id} wire {}", self.wire)
        }
    }
}

/// One drum of the proposal.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Drum {
    /// Its number, from 1, over every wire type.
    pub number: usize,
    /// Wire type id.
    pub cable: String,
    /// Its length (the wire type's maximum length), m.
    pub max_length_m: f64,
    /// What is on it, in the order put on.
    pub pieces: Vec<DrumPiece>,
    /// Its pieces' lengths summed, m.
    pub used_m: f64,
    /// What is left, m.
    pub spare_m: f64,
}

impl Drum {
    /// Its pieces' labels, `; ` between.
    pub fn contents(&self) -> String {
        self.pieces
            .iter()
            .map(DrumPiece::label)
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// A wire type's drum length and where it comes from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DrumLimit {
    /// Wire type id.
    pub cable: String,
    /// The drum length used, m.
    pub max_length_m: f64,
    /// `"wire library"` or `"cost file"`.
    pub source: String,
    /// The wire library's, m, when the cost file's replaces it.
    pub replaced_m: Option<f64>,
    /// `"order length"` (it has a stringing allowance) or `"cut length"`.
    pub lengths: String,
}

/// The drum proposal of a bill of materials.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DrumProposal {
    /// The drum length of each wire type proposed for.
    pub limits: Vec<DrumLimit>,
    /// The drums, by wire type.
    pub drums: Vec<Drum>,
    /// Each section or jumper whose wire is longer than a drum: its
    /// joints, in words (a design decision to take).
    pub joints: Vec<String>,
    /// The wire types used without a maximum length (not on drums).
    pub without_limit: Vec<String>,
}

/// What the proposal says of itself.
pub const PROPOSAL_NOTE: &str = "a proposal (first-fit decreasing), not an optimum; the \
lengths are not changed; sections may share a drum (cut on site), a section's wires are each \
on their own drum";

/// The header of [`DrumProposal::csv`].
pub const DRUMS_CSV_HEADER: &str =
    "drum,cable,max_length_m,kind,id,wire,piece,pieces,length_m,used_m,spare_m,joint";

/// Tolerance of "fits", m (rounding of sums).
const FIT: f64 = 1e-9;

/// The drum proposal of `sections` and `jumpers` (none when no wire type
/// of them has a maximum length): the drum length of each wire type from
/// `order` (the cost file's) or else `library`.
pub fn propose(
    sections: &[SectionLength],
    jumpers: &[JumperLength],
    library: &ohl_cables::Library,
    order: &cost::Order,
) -> Option<DrumProposal> {
    let used: BTreeSet<&str> = sections
        .iter()
        .map(|s| s.cable.as_str())
        .chain(jumpers.iter().map(|j| j.cable.as_str()))
        .collect();
    let mut limits = Vec::new();
    let mut without_limit = Vec::new();
    for cable in used {
        let wire = library
            .get(cable)
            .and_then(|c| c.max_length)
            .map(|l| l.si());
        let (max, source, replaced) = match (order.max_length(cable), wire) {
            (Some(m), w) => (m, "cost file", w),
            (None, Some(w)) => (w, "wire library", None),
            (None, None) => {
                without_limit.push(cable.to_owned());
                continue;
            }
        };
        let ordered = order.allowance(cable).is_some();
        limits.push(DrumLimit {
            cable: cable.to_owned(),
            max_length_m: max,
            source: source.into(),
            replaced_m: replaced,
            lengths: if ordered {
                "order length"
            } else {
                "cut length"
            }
            .into(),
        });
    }
    if limits.is_empty() {
        return None;
    }
    let mut drums = Vec::new();
    let mut joints = Vec::new();
    for limit in &limits {
        // (kind, id, wires, length per wire) of this wire type, in the
        // line's order.
        let items = sections
            .iter()
            .filter(|s| s.cable == limit.cable)
            .map(|s| {
                (
                    "section",
                    s.section.as_str(),
                    s.bundle,
                    s.order_length_per_wire_m.unwrap_or(s.length_per_wire_m),
                )
            })
            .chain(jumpers.iter().filter(|j| j.cable == limit.cable).map(|j| {
                (
                    "jumper",
                    j.jumper.as_str(),
                    j.bundle,
                    j.order_length_per_wire_m.unwrap_or(j.length_per_wire_m),
                )
            }));
        let max = limit.max_length_m;
        let mut pieces = Vec::new();
        for (kind, id, wires, length) in items {
            if length.is_nan() || length <= 0.0 {
                continue;
            }
            let n = if length <= max + FIT {
                1
            } else {
                (length / max - FIT).ceil() as u32
            };
            if n > 1 {
                let what = if kind == "jumper" {
                    format!("jumper {id}")
                } else {
                    format!("section {id}")
                };
                let each = if wires > 1 {
                    format!("each of its {wires} wires")
                } else {
                    "its wire".to_owned()
                };
                joints.push(format!(
                    "{what}: {each} {length:.1} m, longer than the {max:.1} m drum of {}: cut \
                     into {n} pieces, {} joint{} per wire in the section — a joint in a span is \
                     a design decision: check where it may be (or use longer drums)",
                    limit.cable,
                    n - 1,
                    if n == 2 { "" } else { "s" }
                ));
            }
            for wire in 1..=wires {
                for piece in 1..=n {
                    let l = if piece < n {
                        max
                    } else {
                        length - f64::from(n - 1) * max
                    };
                    pieces.push(DrumPiece {
                        kind: kind.into(),
                        id: id.into(),
                        wire,
                        piece,
                        pieces: n,
                        length_m: l,
                    });
                }
            }
        }
        // First-fit decreasing; ties keep the line's order.
        pieces.sort_by(|a, b| b.length_m.total_cmp(&a.length_m));
        let mut packed: Vec<(Drum, BTreeSet<(String, String)>)> = Vec::new();
        for p in pieces {
            let key = (p.kind.clone(), p.id.clone());
            let at = packed
                .iter()
                .position(|(d, on)| d.spare_m + FIT >= p.length_m && !on.contains(&key));
            let k = match at {
                Some(k) => k,
                None => {
                    packed.push((
                        Drum {
                            number: 0,
                            cable: limit.cable.clone(),
                            max_length_m: max,
                            pieces: Vec::new(),
                            used_m: 0.0,
                            spare_m: max,
                        },
                        BTreeSet::new(),
                    ));
                    packed.len() - 1
                }
            };
            let (d, on) = &mut packed[k];
            d.used_m += p.length_m;
            d.spare_m = (max - d.used_m).max(0.0);
            d.pieces.push(p);
            on.insert(key);
        }
        drums.extend(packed.into_iter().map(|(d, _)| d));
    }
    for (k, d) in drums.iter_mut().enumerate() {
        d.number = k + 1;
    }
    Some(DrumProposal {
        limits,
        drums,
        joints,
        without_limit,
    })
}

impl DrumProposal {
    /// The drums of wire type `cable`.
    pub fn of(&self, cable: &str) -> impl Iterator<Item = &Drum> {
        self.drums.iter().filter(move |d| d.cable == cable)
    }

    /// Each wire type's drum length in words: `acsr-x: drums of 2500.0 m
    /// (wire library), by the order lengths`.
    pub fn limit_lines(&self) -> Vec<String> {
        let by: BTreeMap<&str, usize> = self.drums.iter().fold(BTreeMap::new(), |mut m, d| {
            *m.entry(d.cable.as_str()).or_default() += 1;
            m
        });
        self.limits
            .iter()
            .map(|l| {
                let source = match l.replaced_m {
                    Some(w) => format!("{}; the wire library's {w:.1} m replaced", l.source),
                    None => l.source.clone(),
                };
                let n = by.get(l.cable.as_str()).copied().unwrap_or(0);
                format!(
                    "{}: {n} drum{} of {:.1} m ({source}), by the {}s",
                    l.cable,
                    if n == 1 { "" } else { "s" },
                    l.max_length_m,
                    l.lengths
                )
            })
            .collect()
    }

    /// As CSV ([`DRUMS_CSV_HEADER`]): one row per piece, its drum's
    /// number, wire type, length, used and spare on each; `joint` `yes`
    /// for a piece of a wire cut into several. Lengths in metres,
    /// unrounded.
    pub fn csv(&self) -> String {
        let mut out = String::from(DRUMS_CSV_HEADER);
        out.push('\n');
        for d in &self.drums {
            for p in &d.pieces {
                let _ = writeln!(
                    out,
                    "{},{},{},{},{},{},{},{},{},{},{},{}",
                    d.number,
                    csv_field(&d.cable),
                    d.max_length_m,
                    p.kind,
                    csv_field(&p.id),
                    p.wire,
                    p.piece,
                    p.pieces,
                    p.length_m,
                    d.used_m,
                    d.spare_m,
                    if p.pieces > 1 { "yes" } else { "" }
                );
            }
        }
        out
    }

    /// As text: the drum lengths, one line per drum (lengths to the
    /// decimetre), the joints and the wire types without a maximum length.
    pub fn text(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "Drum proposal ({PROPOSAL_NOTE}):");
        for l in self.limit_lines() {
            let _ = writeln!(out, "  {l}");
        }
        for d in &self.drums {
            let _ = writeln!(
                out,
                "  drum {}  {}  {:.1} m: {}  (used {:.1} m, spare {:.1} m)",
                d.number,
                d.cable,
                d.max_length_m,
                d.contents(),
                d.used_m,
                d.spare_m
            );
        }
        for j in &self.joints {
            let _ = writeln!(out, "  joint: {j}");
        }
        if !self.without_limit.is_empty() {
            let _ = writeln!(
                out,
                "  no maximum length (not on drums): {}",
                self.without_limit.join(", ")
            );
        }
        out
    }
}
