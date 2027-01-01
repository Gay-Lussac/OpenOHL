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
//! - **a wire runs on through the strain structures** (decided
//!   2026-12-02: "Also if the max length can do multiple sections it's not
//!   necessary to have a cut in all jumpers. Some lines might have
//!   multiple tension pylons in a row but with just one conductor from one
//!   drum"): consecutive sections of one wire — the next section
//!   continuing it at the same wire point or joined to it by a jumper of
//!   the same wire type and bundle ([`continuations`], the conductor path
//!   the single-span load rules follow) — go on one drum, in route order,
//!   while the chain's order length fits the drum: the sections' cut
//!   lengths and those of the jumpers between them × (1 + percent / 100),
//!   plus a tail at each of the chain's two ends only (none at the structures
//!   it runs through: the wire there forms the jumper itself — its cut
//!   length, no halves, no overlap). Where it no longer fits, the cut is
//!   at a strain structure (that jumper then a piece of its own: two
//!   overlapping halves with the cost file's `jumper_overlap`, else one),
//!   listed with why; never in a span unless one section alone is longer
//!   than a drum. The cost file's `cut_at_every_strain_structure = true`
//!   keeps one piece per section;
//! - a wire longer than the drum is cut into pieces — full drums, then the
//!   rest — and **each joint is listed**: a joint in a section is a design
//!   decision (where it may be, whether it is allowed), never hidden;
//! - the pieces of one wire type are packed onto its drums by **first-fit
//!   decreasing** (longest first, each onto the first drum it fits on);
//! - two sections (or jumpers) may share a drum, cut on site; one drum
//!   never carries two pieces of the same section (or chain): the wires of
//!   a bundle are pulled together, each from its own drum — a bundle of 2
//!   needs 2 drums for one phase (decided 2026-12-02: "1 yes for a bundle
//!   of 2, 2 drums would be needed for one phase"). The two halves of a
//!   jumper are cut on site, not pulled: they (and the halves of its other
//!   wires) may share a drum.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use ohl_core::text::csv_field;
use ohl_line::Line;
use serde::Serialize;

use crate::{JumperLength, SectionLength, cost};

/// One piece of wire on a drum.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DrumPiece {
    /// `"section"` or `"jumper"`.
    pub kind: String,
    /// The section's or jumper's id (a chain's first section).
    pub id: String,
    /// Which wire of its bundle, from 1.
    pub wire: u32,
    /// Which piece of that wire, from 1.
    pub piece: u32,
    /// Pieces the wire is cut into (more than 1: joints in it; a jumper's
    /// two halves: [`DrumPiece::halves`]).
    pub pieces: u32,
    /// Its length, m.
    pub length_m: f64,
    /// A chain's sections in route order, from [`DrumPiece::id`] (the
    /// wire runs on through the strain structures between them; empty: one
    /// section).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<String>,
    /// The strain structures a chain runs through without a cut.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub through: Vec<String>,
    /// The jumpers a chain's wire forms there (no cut, no halves).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jumpers: Vec<String>,
    /// A half of a jumper wire in two overlapping halves.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub halves: bool,
}

impl DrumPiece {
    /// `S2 wire 1`, `S2 wire 1 piece 2/3`, `jumper J1 wire 1`, `jumper J1
    /// wire 1 half 1/2`, `S1–S3 wire 1 (through T4, T7)`.
    pub fn label(&self) -> String {
        let id = if self.kind == "jumper" {
            format!("jumper {}", self.id)
        } else if let Some(last) = self.sections.last().filter(|_| self.sections.len() > 1) {
            format!("{}–{last}", self.id)
        } else {
            self.id.clone()
        };
        let through = if self.through.is_empty() {
            String::new()
        } else {
            format!(" (through {})", self.through.join(", "))
        };
        if self.halves && self.pieces == 2 {
            format!("{id} wire {} half {}/2", self.wire, self.piece)
        } else if self.pieces > 1 {
            format!(
                "{id} wire {} piece {}/{}{through}",
                self.wire, self.piece, self.pieces
            )
        } else {
            format!("{id} wire {}{through}", self.wire)
        }
    }

    /// A piece of a wire cut into several in a span: a joint (a jumper's
    /// two halves are no joint: they overlap at the clamps).
    pub fn joint(&self) -> bool {
        self.pieces > 1 && !(self.halves && self.pieces == 2)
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
    /// Where a wire that could run on through a strain structure is cut
    /// there, and why (the drum full, or a section longer than a drum), in
    /// words (2026-12-02).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cuts: Vec<String>,
}

/// What the proposal says of itself.
pub const PROPOSAL_NOTE: &str = "a proposal (first-fit decreasing), not an optimum; the \
lengths are not changed; sections may share a drum (cut on site), a section's wires are each \
on their own drum";

/// What it says when a wire runs on through a strain structure
/// (2026-12-02).
pub const CHAINS_NOTE: &str = "a wire runs on through the strain structures from one drum \
where the drum allows (set cut_at_every_strain_structure for one piece per section): the wire \
there forms the jumper — its cut length × (1 + percent / 100), no halves, no overlap, no tail; \
the lengths per section give each section and jumper as if cut";

/// What it says when a jumper is in two halves (2026-12-02).
pub const HALVES_NOTE: &str = "a jumper's two overlapping halves are cut on site, not \
pulled: they may share a drum";

/// The header of [`DrumProposal::csv`] (`last_section` and `through`,
/// a chain's, added 2026-12-02).
pub const DRUMS_CSV_HEADER: &str = "drum,cable,max_length_m,kind,id,wire,piece,pieces,length_m,\
used_m,spare_m,joint,last_section,through";

/// Tolerance of "fits", m (rounding of sums).
const FIT: f64 = 1e-9;

/// Where a wire may run on from one section into the next through a
/// strain structure (2026-12-02): the next section continues it at the
/// same wire point, or a jumper joins the two wire points.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// One section (index in the bill's sections) and its end there
    /// (false: its first point, true: its last).
    pub a: (usize, bool),
    /// The other.
    pub b: (usize, bool),
    /// The jumper joining them (index in the bill's jumpers); none: at the
    /// same wire point.
    pub jumper: Option<usize>,
    /// The strain structure (both ends' when a jumper joins two).
    pub structure: String,
}

/// The links of `line` along which a wire may run on from one drum: two
/// section ends at one wire point (nothing else there), or a jumper (not
/// rigid, both ends at wire points, each the end of exactly one section
/// and of nothing else) — the conductor path the single-span load rules
/// follow along the route (2026-11-30). Both sections and the jumper of
/// the same wire type and bundle; a section end with more than one such
/// link (a branch) has none.
///
/// Expected cost: linear in the sections' points and the jumpers.
pub fn continuations(
    line: &Line,
    sections: &[SectionLength],
    jumpers: &[JumperLength],
) -> Vec<Link> {
    let by_id: BTreeMap<&str, usize> = sections
        .iter()
        .enumerate()
        .map(|(k, s)| (s.section.as_str(), k))
        .collect();
    // Per wire point: the section ends there, and whether a section
    // passes through it.
    let mut ends: BTreeMap<(&str, u32), Vec<(usize, bool)>> = BTreeMap::new();
    let mut inner: BTreeSet<(&str, u32)> = BTreeSet::new();
    for s in &line.sections {
        let Some(&k) = by_id.get(s.id.as_str()) else {
            continue;
        };
        let n = s.points.len();
        if n < 2 {
            continue;
        }
        for (i, p) in s.points.iter().enumerate() {
            let key = (p.structure.as_str(), p.set);
            if i == 0 || i == n - 1 {
                ends.entry(key).or_default().push((k, i == n - 1));
            } else {
                inner.insert(key);
            }
        }
    }
    let alike = |a: usize, b: usize| {
        a != b && sections[a].cable == sections[b].cable && sections[a].bundle == sections[b].bundle
    };
    let mut links = Vec::new();
    for (key, at) in &ends {
        if let [a, b] = at[..]
            && !inner.contains(key)
            && alike(a.0, b.0)
        {
            links.push(Link {
                a,
                b,
                jumper: None,
                structure: key.0.to_owned(),
            });
        }
    }
    let only_end = |p: &ohl_line::SectionPoint| {
        let key = (p.structure.as_str(), p.set);
        match ends.get(&key).map(Vec::as_slice) {
            Some([e]) if !inner.contains(&key) => Some(*e),
            _ => None,
        }
    };
    for (ji, jl) in jumpers.iter().enumerate() {
        let Some(j) = line.jumpers.iter().find(|j| j.id == jl.jumper) else {
            continue;
        };
        if j.rigid {
            continue;
        }
        let (Some(pa), Some(pb)) = (j.from.point(), j.to.point()) else {
            continue;
        };
        let (Some(a), Some(b)) = (only_end(pa), only_end(pb)) else {
            continue;
        };
        if !alike(a.0, b.0) || jl.cable != sections[a.0].cable || jl.bundle != sections[a.0].bundle
        {
            continue;
        }
        let structure = if pa.structure == pb.structure {
            pa.structure.clone()
        } else {
            format!("{}/{}", pa.structure, pb.structure)
        };
        links.push(Link {
            a,
            b,
            jumper: Some(ji),
            structure,
        });
    }
    // A section end with two links: a branch, none of them.
    let mut count: BTreeMap<(usize, bool), usize> = BTreeMap::new();
    for l in &links {
        *count.entry(l.a).or_default() += 1;
        *count.entry(l.b).or_default() += 1;
    }
    links.retain(|l| count[&l.a] == 1 && count[&l.b] == 1);
    links
}

/// The paths of `n` sections along `links`, in route order, each from an
/// end without a link (a closed loop: from its first section in the
/// line's order); a section without links alone. Each step: the section
/// and the link into it (none for the first).
fn paths(n: usize, links: &[Link]) -> Vec<Vec<(usize, Option<usize>)>> {
    let mut adj: BTreeMap<(usize, bool), usize> = BTreeMap::new();
    for (i, l) in links.iter().enumerate() {
        adj.insert(l.a, i);
        adj.insert(l.b, i);
    }
    let mut seen = vec![false; n];
    let mut out = Vec::new();
    let walk = |k: usize, enter: bool, seen: &mut [bool]| {
        let mut path = vec![(k, None)];
        seen[k] = true;
        let (mut k, mut enter) = (k, enter);
        while let Some(&i) = adj.get(&(k, !enter)) {
            let l = &links[i];
            let next = if l.a == (k, !enter) { l.b } else { l.a };
            if seen[next.0] {
                break;
            }
            seen[next.0] = true;
            path.push((next.0, Some(i)));
            (k, enter) = next;
        }
        path
    };
    // Each path from its end that comes first in the line's order.
    for k in 0..n {
        if seen[k] {
            continue;
        }
        let free_first = !adj.contains_key(&(k, false));
        let free_last = !adj.contains_key(&(k, true));
        if free_first || free_last {
            out.push(walk(k, !free_first, &mut seen));
        }
    }
    for k in 0..n {
        if !seen[k] {
            out.push(walk(k, false, &mut seen));
        }
    }
    // In the line's order of their first sections (a section alone where
    // it was before).
    out.sort_by_key(|p| p.iter().map(|s| s.0).min());
    out
}

/// One wire's run onto drums: a section, a chain of sections, or a
/// jumper.
struct Run<'a> {
    kind: &'static str,
    id: &'a str,
    wires: u32,
    /// Per wire, m.
    length: f64,
    sections: Vec<String>,
    through: Vec<String>,
    jumpers: Vec<String>,
    halves: bool,
}

/// The drum proposal of `sections` and `jumpers` (none when no wire type
/// of them has a maximum length): the drum length of each wire type from
/// `order` (the cost file's) or else `library`; a wire runs on through
/// the strain structures along `links` ([`continuations`]; none: one piece
/// per section, as with `cut_at_every_strain_structure`).
pub fn propose(
    sections: &[SectionLength],
    jumpers: &[JumperLength],
    links: &[Link],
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
    let paths = paths(sections.len(), links);
    let mut drums = Vec::new();
    let mut joints = Vec::new();
    let mut cuts = Vec::new();
    for limit in &limits {
        let max = limit.max_length_m;
        let allowance = order.allowance(&limit.cable);
        // A section alone: its order length per wire, else its cut length.
        let alone = |s: &SectionLength| s.order_length_per_wire_m.unwrap_or(s.length_per_wire_m);
        // The runs of this wire type, in the line's order: the sections
        // (chained along the links where the drum allows), then the
        // jumpers not run through.
        let mut runs: Vec<Run<'_>> = Vec::new();
        let mut run_through: BTreeSet<usize> = BTreeSet::new();
        for path in paths
            .iter()
            .filter(|p| sections[p[0].0].cable == limit.cable)
        {
            // The chain being grown: its runs' index, its cut length per
            // wire.
            let mut open: Option<(usize, f64)> = None;
            for &(k, link) in path {
                let s = &sections[k];
                if let (Some((r, cut)), Some(i)) = (open, link) {
                    let l = &links[i];
                    let jumper = l.jumper.map(|j| &jumpers[j]);
                    let chained =
                        cut + jumper.map_or(0.0, |j| j.length_per_wire_m) + s.length_per_wire_m;
                    let length = allowance.map_or(chained, |a| a.order_length(chained, 2));
                    let first_alone = runs[r].sections.len() <= 1 && runs[r].length > max + FIT;
                    let fits = !first_alone && alone(s) <= max + FIT && length <= max + FIT;
                    if fits {
                        let run = &mut runs[r];
                        if run.sections.is_empty() {
                            run.sections.push(run.id.to_owned());
                        }
                        run.sections.push(s.section.clone());
                        run.through.push(l.structure.clone());
                        if let Some(j) = jumper {
                            run.jumpers.push(j.jumper.clone());
                        }
                        run.length = length;
                        run_through.extend(l.jumper);
                        open = Some((r, chained));
                        continue;
                    }
                    let first = runs[r].id;
                    let chain = match runs[r].sections.last() {
                        Some(last) => format!("{first}–{last}"),
                        None => first.to_owned(),
                    };
                    let at = match jumper {
                        Some(j) => format!("{} (jumper {})", l.structure, j.jumper),
                        None => l.structure.clone(),
                    };
                    let why = if first_alone {
                        format!("section {first} alone is longer than the {max:.1} m drum")
                    } else if alone(s) > max + FIT {
                        format!(
                            "section {} alone is longer than the {max:.1} m drum",
                            s.section
                        )
                    } else {
                        let with = match jumper {
                            Some(j) => format!("jumper {} and {}", j.jumper, s.section),
                            None => s.section.clone(),
                        };
                        format!(
                            "{chain} with {with} would be {length:.1} m per wire, longer than \
                             the {max:.1} m drum"
                        )
                    };
                    let piece = match jumper {
                        Some(j) if j.overlap_m.is_some() => {
                            format!("; jumper {} in two overlapping halves", j.jumper)
                        }
                        Some(j) => format!("; jumper {} one piece", j.jumper),
                        None => String::new(),
                    };
                    cuts.push(format!(
                        "{}: cut at strain structure {at}: {why}{piece}",
                        limit.cable
                    ));
                }
                runs.push(Run {
                    kind: "section",
                    id: &s.section,
                    wires: s.bundle,
                    length: alone(s),
                    sections: Vec::new(),
                    through: Vec::new(),
                    jumpers: Vec::new(),
                    halves: false,
                });
                open = Some((runs.len() - 1, s.length_per_wire_m));
            }
        }
        for (k, j) in jumpers.iter().enumerate() {
            if j.cable != limit.cable || run_through.contains(&k) {
                continue;
            }
            runs.push(Run {
                kind: "jumper",
                id: &j.jumper,
                wires: j.bundle,
                length: j.order_length_per_wire_m.unwrap_or(j.length_per_wire_m),
                sections: Vec::new(),
                through: Vec::new(),
                jumpers: Vec::new(),
                halves: j.overlap_m.is_some(),
            });
        }
        let mut pieces = Vec::new();
        for run in runs {
            let length = run.length;
            if length.is_nan() || length <= 0.0 {
                continue;
            }
            // A jumper in halves: two equal halves, each on its own.
            let (parts, each) = if run.halves {
                (2, length / 2.0)
            } else {
                (1, length)
            };
            let n = if each <= max + FIT {
                1
            } else {
                (each / max - FIT).ceil() as u32
            };
            if n > 1 {
                let what = if run.kind == "jumper" {
                    format!("jumper {}", run.id)
                } else {
                    format!("section {}", run.id)
                };
                let each_wire = if run.wires > 1 {
                    format!("each of its {} wires", run.wires)
                } else {
                    "its wire".to_owned()
                };
                let half = if run.halves { " (each half)" } else { "" };
                joints.push(format!(
                    "{what}: {each_wire}{half} {each:.1} m, longer than the {max:.1} m drum of \
                     {}: cut into {n} pieces, {} joint{} per wire in the section — a joint in a \
                     span is a design decision: check where it may be (or use longer drums)",
                    limit.cable,
                    n - 1,
                    if n == 2 { "" } else { "s" }
                ));
            }
            for wire in 1..=run.wires {
                for part in 0..parts {
                    for piece in 1..=n {
                        let l = if piece < n {
                            max
                        } else {
                            each - f64::from(n - 1) * max
                        };
                        pieces.push(DrumPiece {
                            kind: run.kind.into(),
                            id: run.id.into(),
                            wire,
                            piece: part * n + piece,
                            pieces: parts * n,
                            length_m: l,
                            sections: run.sections.clone(),
                            through: run.through.clone(),
                            jumpers: run.jumpers.clone(),
                            halves: run.halves,
                        });
                    }
                }
            }
        }
        // First-fit decreasing; ties keep the line's order.
        pieces.sort_by(|a, b| b.length_m.total_cmp(&a.length_m));
        let mut packed: Vec<(Drum, BTreeSet<(String, String)>)> = Vec::new();
        for p in pieces {
            // A jumper's halves are cut on site: they may share a drum.
            let key = (!p.halves).then(|| (p.kind.clone(), p.id.clone()));
            let at = packed.iter().position(|(d, on)| {
                d.spare_m + FIT >= p.length_m && key.as_ref().is_none_or(|k| !on.contains(k))
            });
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
            on.extend(key);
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
        cuts,
    })
}

impl DrumProposal {
    /// The drums of wire type `cable`.
    pub fn of(&self, cable: &str) -> impl Iterator<Item = &Drum> {
        self.drums.iter().filter(move |d| d.cable == cable)
    }

    /// Its notes beside [`PROPOSAL_NOTE`]: [`CHAINS_NOTE`] when a wire
    /// runs on through a strain structure, [`HALVES_NOTE`] when a jumper
    /// is in halves.
    pub fn notes(&self) -> Vec<&'static str> {
        let on = || self.drums.iter().flat_map(|d| &d.pieces);
        let mut out = Vec::new();
        if on().any(|p| !p.through.is_empty()) {
            out.push(CHAINS_NOTE);
        }
        if on().any(|p| p.halves) {
            out.push(HALVES_NOTE);
        }
        out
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
    /// for a piece of a wire cut into several in a span, `overlap` for a
    /// jumper's half; a chain's last section and the strain structures it
    /// runs through (`;` between). Lengths in metres, unrounded. Under the
    /// table what the proposal says of itself, the cuts, the joints and the
    /// wire types not on drums.
    pub fn csv(&self) -> String {
        let mut out = String::from(DRUMS_CSV_HEADER);
        out.push('\n');
        for d in &self.drums {
            for p in &d.pieces {
                let last = if p.sections.len() > 1 {
                    p.sections.last().map_or("", String::as_str)
                } else {
                    ""
                };
                let _ = writeln!(
                    out,
                    "{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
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
                    if p.joint() {
                        "yes"
                    } else if p.halves {
                        "overlap"
                    } else {
                        ""
                    },
                    csv_field(last),
                    csv_field(&p.through.join(";"))
                );
            }
        }
        let own = std::iter::once(PROPOSAL_NOTE).chain(self.notes());
        let cuts = self.cuts.iter().map(|c| format!("cut: {c}"));
        let joints = self.joints.iter().map(|j| format!("joint: {j}"));
        let notes = own.map(str::to_owned).chain(cuts).chain(joints);
        crate::notes_csv(&mut out, notes.chain(self.not_on_drums()));
        out
    }

    /// The wire types not on drums, in words (none: every one is).
    fn not_on_drums(&self) -> Option<String> {
        (!self.without_limit.is_empty()).then(|| {
            let types = self.without_limit.join(", ");
            format!("no maximum length (not on drums): {types}")
        })
    }

    /// As text: the drum lengths, one line per drum (lengths to the
    /// decimetre), the cuts at strain structures, the joints and the wire
    /// types without a maximum length.
    pub fn text(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "Drum proposal ({PROPOSAL_NOTE}):");
        for n in self.notes() {
            let _ = writeln!(out, "  ({n})");
        }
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
        for c in &self.cuts {
            let _ = writeln!(out, "  cut: {c}");
        }
        for j in &self.joints {
            let _ = writeln!(out, "  joint: {j}");
        }
        if let Some(n) = self.not_on_drums() {
            let _ = writeln!(out, "  {n}");
        }
        out
    }
}
