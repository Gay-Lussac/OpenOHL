// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Bill of materials and cost estimate of a line (Phase 5).
//!
//! [`bill_of_materials`] counts what a line is built from:
//!
//! - **structures** by type and extension;
//! - **insulator assemblies** by id: one per attachment a section is
//!   strung through (a bundle hangs from one assembly); strings given in a
//!   pylon file or as geometry are listed by kind and length, e.g.
//!   `string suspension 3.500 m`;
//! - **wire lengths** per cable and role (conductor, earth wire, jumper):
//!   the unstressed (cut) lengths of every span at the section's stringing
//!   condition — given for a section clipped in, computed with
//!   [`ohl_line::solve::clip_lengths`] for one in the blocks — times the
//!   subconductors of the bundle; jumpers from their cut length, or chord
//!   plus the parabolic sag allowance \\( 8 d^2 / 3 c \\); also per section
//!   and jumper ([`Bom::sections`], [`Bom::jumpers`], written by
//!   [`Bom::wires_csv`] and [`Bom::wires_text`]; 2026-12-02, for grouping
//!   them into drums), cut lengths; with the cost file's stringing
//!   allowance ([`cost::Order`], [`bill_of_materials_ordered`]) also
//!   their **order lengths** beside them (the cut lengths never change),
//!   and with a maximum length per wire type (the wire library's
//!   `max_length`, or the cost file's for an estimate) a **drum
//!   proposal** ([`drums`]); with the cost file's `jumper_overlap` each
//!   jumper wire in **two overlapping halves** ([`JumperLength::
//!   overlap_m`], 2026-12-02);
//! - **hardware** by rule ([`cost::Hardware`]): spacers every so many
//!   metres on bundles, dampers per subconductor and span;
//! - **spans** between structures (stringing labour);
//! - the **equipment** fixed to the structures, by name and weight
//!   ([`equipment`], added by [`Bom::with_equipment`]: the line alone does
//!   not hold it).
//!
//! [`CostEstimate::new`] prices it with a cost file ([`cost::CostData`]);
//! items without a price are listed. Both are plain data (serde), written
//! as a text table ([`CostEstimate::text`]) or CSV ([`CostEstimate::csv`]).
//!
//! [`structure`] weighs one lattice structure from its members and its
//! joint details (plates, covers, bolts, welds) and makes its bill of
//! materials (joint details stage 4.6).
//!
//! On a line whose routes hold library sets of their own, a structure and its
//! insulator assemblies are counted as the versions it is drawn with
//! ([`versions`]), in every bill.
//!
//! [`parts`] reads the parts library (`.ohlparts`: parts, assemblies and
//! what structure types and insulator assemblies are built from) and
//! makes the bill of parts of a line, per structure and per route (roadmap
//! O31, 2026-12-13); [`parts_status`] compares two lines' bills: each
//! structure's status and what is ordered, dismantled, re-used or kept
//! (O31 part 2).

pub mod cost;
pub mod drums;
pub mod equipment;
pub mod parts;
pub mod parts_status;
pub mod structure;
#[cfg(test)]
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;
pub mod versions;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use ohl_core::geometry::vec3::dist;
use ohl_core::text::csv_field;
use ohl_line::{InsulatorString, Line, Stringing, Structure};
use serde::Serialize;

pub use cost::CostData;

/// Structures of one type and extension.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StructureCount {
    /// Structure type id, of a route's own version the version's
    /// ([`versions`]; none: a structure given by its attachments).
    pub structure_type: Option<String>,
    /// Extension (none: the type as it is).
    pub extension: Option<String>,
    /// How many.
    pub count: usize,
    /// Their ids.
    pub ids: Vec<String>,
}

/// Insulator assemblies of one kind.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InsulatorCount {
    /// Insulator assembly id, or the inline string's name.
    pub id: String,
    /// How many.
    pub count: usize,
}

/// Wire of one cable in one role.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CableLength {
    /// Cable id.
    pub cable: String,
    /// `"conductor"`, `"earth wire"`, `"wire"` (a line without electrical
    /// systems) or `"jumper"`.
    pub role: String,
    /// Total length, m (every subconductor).
    pub length_m: f64,
    /// Sections or jumpers counted.
    pub items: usize,
    /// The order length, m: the order totals of its sections (or
    /// jumpers) summed; none without a stringing allowance for the wire
    /// type (nothing added).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_length_m: Option<f64>,
}

/// The cut length of one section (one phase or one earth wire): the
/// wire lengths per section, for grouping them into drums.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SectionLength {
    /// Section id.
    pub section: String,
    /// Cable id.
    pub cable: String,
    /// Its role, as in [`CableLength::role`] (`"conductor"`, `"earth
    /// wire"` or `"wire"`).
    pub role: String,
    /// Its first structure, in the line's direction (the section's first
    /// point).
    pub from: String,
    /// Its last structure.
    pub to: String,
    /// Subconductors: the wires strung in the section.
    pub bundle: u32,
    /// Unstressed length of each span, per wire, m.
    pub spans_m: Vec<f64>,
    /// At this temperature, °C.
    pub temperature: f64,
    /// How the lengths were found: `"given"` (clipped in), `"stringing"`
    /// (sagged to the section's condition), `"simplified"` (the same, by the
    /// simplified model with one horizontal tension: the section is too slack
    /// to be solved over its suspension clamps), `"chord"` (estimate: the
    /// section could not be solved).
    pub method: String,
    /// Cut length per wire, m: the sum of [`SectionLength::spans_m`].
    pub length_per_wire_m: f64,
    /// The section's total, m: per wire × [`SectionLength::bundle`] (as
    /// added to its cable's [`CableLength::length_m`]).
    pub length_m: f64,
    /// Order length per wire, m: the cut length per wire × (1 + p) + 2 ×
    /// tail ([`cost::Allowance`]); none without an allowance for the wire
    /// type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_length_per_wire_m: Option<f64>,
    /// The section's order total, m: per wire × wires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_length_m: Option<f64>,
}

impl SectionLength {
    /// Whether its lengths are an estimate (`"chord"`).
    pub fn estimate(&self) -> bool {
        self.method == "chord"
    }
}

/// The cut length of one jumper.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JumperLength {
    /// Jumper id.
    pub jumper: String,
    /// Cable id.
    pub cable: String,
    /// The structure of its first end (a tap's text where it is on one).
    pub from: String,
    /// The structure of its other end.
    pub to: String,
    /// Subconductors of its bundle.
    pub bundle: u32,
    /// `"given"` (its cut length) or `"chord and sag"` (the chord between
    /// the clamps plus the parabolic slack).
    pub method: String,
    /// Cut length per wire, m.
    pub length_per_wire_m: f64,
    /// Its total, m: per wire × [`JumperLength::bundle`].
    pub length_m: f64,
    /// Order length per wire, m: the cut length × (1 + p) (a jumper is not
    /// pulled through blocks: no tails), + the overlap of its two halves
    /// with one ([`JumperLength::overlap_m`]); none without an allowance
    /// or an overlap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_length_per_wire_m: Option<f64>,
    /// Its order total, m: per wire × wires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_length_m: Option<f64>,
    /// The length its two halves overlap, m (the cost file's
    /// `jumper_overlap`, decided 2026-12-02: "Two halves overlap"): each
    /// wire is two pieces, one from each section's side, overlapping in
    /// the middle where the clamps bind both; none: one piece.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlap_m: Option<f64>,
    /// Pieces per wire: 2 (halves) with an overlap, else 1.
    #[serde(skip_serializing_if = "is_one")]
    pub pieces: u32,
    /// Each piece's length with an overlap, m: the order length per
    /// wire / 2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piece_length_m: Option<f64>,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if
fn is_one(n: &u32) -> bool {
    *n == 1
}

/// Hardware of one kind.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HardwareCount {
    /// What it is.
    pub item: String,
    /// How many.
    pub count: usize,
}

/// A bill of materials.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bom {
    /// Line name.
    pub line: String,
    /// Structures by type and extension.
    pub structures: Vec<StructureCount>,
    /// Insulator assemblies.
    pub insulators: Vec<InsulatorCount>,
    /// Wire lengths by cable and role.
    pub cables: Vec<CableLength>,
    /// Cut lengths per section, in the line's order.
    pub sections: Vec<SectionLength>,
    /// Cut lengths per jumper, in the line's order (those counted).
    pub jumpers: Vec<JumperLength>,
    /// Hardware.
    pub hardware: Vec<HardwareCount>,
    /// The equipment fixed to the structures ([`Bom::with_equipment`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub equipment: Vec<equipment::EquipmentCount>,
    /// Spans between two structures.
    pub spans: usize,
    /// What was estimated or left out.
    pub notes: Vec<String>,
    /// The stringing allowance of each wire type that has one (the cost
    /// file's `[order]`), by wire type id; empty: nothing added.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub allowances: BTreeMap<String, cost::Allowance>,
    /// The overlap of the jumper halves of each wire type that has one
    /// (the cost file's `jumper_overlap`), m; empty: jumpers as one piece.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub jumper_overlaps: BTreeMap<String, f64>,
    /// The drum proposal (none: no wire type has a maximum length).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drums: Option<drums::DrumProposal>,
}

/// Name of a string in the bill: its insulator assembly, else `string
/// <kind> <length>` (kind: strain for strain strings and those not
/// hanging below their top, else suspension).
fn insulator_name(s: &Structure, string: &InsulatorString) -> Option<String> {
    if let Some(id) = &string.insulator {
        return Some(id.clone());
    }
    let top = s.node(&string.top)?.position();
    let wire = s.wire(&string.wire)?.position;
    let length = dist(top, wire);
    let d = [wire[0] - top[0], wire[1] - top[1], wire[2] - top[2]];
    let kind = if string.strain || !(d[2] < 0.0 && d[0].hypot(d[1]) < -d[2]) {
        "strain"
    } else {
        "suspension"
    };
    // To the millimetre, as pylon files give them.
    let length = (length * 1000.0).round() / 1000.0;
    Some(format!("string {kind} {length:.3} m"))
}

/// Parabolic length of a slack cable over a chord `c` with sag `d`.
fn parabolic_length(c: f64, d: f64) -> f64 {
    if c > 0.0 {
        c + 8.0 * d * d / (3.0 * c)
    } else {
        0.0
    }
}

/// The strings holding the wires strung, each once also when sections
/// share them: (structure, string index); a section point without its
/// wire point said in `notes`.
fn strings_used(line: &Line, notes: &mut Vec<String>) -> BTreeSet<(String, usize)> {
    let (used, missing) = strings_found(line);
    notes.extend(missing.iter().map(|(structure, set)| {
        format!("{structure} set {set}: no such wire point (strings not counted)")
    }));
    used
}

/// The strings used (structure, string index) and the section points
/// without their wire point (structure, set).
type Found = (BTreeSet<(String, usize)>, Vec<(String, String)>);

/// [`strings_used`], and the section points without their wire point.
fn strings_found(line: &Line) -> Found {
    let mut used: BTreeSet<(String, usize)> = BTreeSet::new();
    let mut missing = Vec::new();
    for sec in &line.sections {
        for p in &sec.points {
            let wire = line
                .structure(&p.structure)
                .and_then(|s| Some((s, s.wire_at_set(p.set)?)));
            match wire {
                Some((s, w)) => {
                    for i in s.component(&w.label).strings {
                        used.insert((s.id.clone(), i));
                    }
                }
                None => missing.push((p.structure.clone(), p.set.to_string())),
            }
        }
    }
    (used, missing)
}

/// What one structure is counted as in the bill of materials: its type
/// and extension and its insulator assemblies (by name, as
/// [`Bom::insulators`] counts them).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StructureParts {
    /// The structure's id.
    pub structure: String,
    /// Its type, in the version it is drawn with ([`versions`]; none: given
    /// by its attachments).
    pub structure_type: Option<String>,
    /// Its extension.
    pub extension: Option<String>,
    /// Its insulator assemblies strung: name and count.
    pub insulators: Vec<InsulatorCount>,
    /// The wire points each assembly holds (their labels), by its name.
    pub holding: BTreeMap<String, Vec<String>>,
    /// Its section points whose wire point it does not have (the set):
    /// their strings not counted.
    pub missing: Vec<String>,
}

/// The structures and insulator assemblies of the bill of materials,
/// structure by structure, in the line's order (roadmap O26 item 2: the
/// bill of materials of a sheet's structures); added up over every
/// structure they are [`Bom::structures`] and [`Bom::insulators`]. Wire
/// lengths, hardware and spans are per section, not per structure: not
/// here. Problems in `notes` as [`Bom::notes`] says them.
///
/// Expected cost: linear in the sections' points and the structures'
/// strings (no solve).
pub fn structure_parts(line: &Line, notes: &mut Vec<String>) -> Vec<StructureParts> {
    let read = line.reading_wires();
    let line = &*read;
    let versions = versions::Versions::of(line);
    let (used, missing) = strings_found(line);
    notes.extend(missing.iter().map(|(structure, set)| {
        format!("{structure} set {set}: no such wire point (strings not counted)")
    }));
    line.structures
        .iter()
        .map(|s| {
            let mut insulators: BTreeMap<String, usize> = BTreeMap::new();
            let mut holding: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for (_, i) in used.range((s.id.clone(), 0)..=(s.id.clone(), usize::MAX)) {
                let string = &s.strings[*i];
                if let Some(name) = insulator_name(s, string) {
                    let name = versions.insulator(s, name);
                    *insulators.entry(name.clone()).or_default() += 1;
                    let wires = holding.entry(name).or_default();
                    if !wires.contains(&string.wire) {
                        wires.push(string.wire.clone());
                    }
                }
            }
            let mut missing: Vec<String> = missing
                .iter()
                .filter(|(id, _)| *id == s.id)
                .map(|(_, set)| set.clone())
                .collect();
            missing.dedup();
            StructureParts {
                structure: s.id.clone(),
                structure_type: versions.type_of(s),
                extension: s.extension.clone(),
                insulators: insulators
                    .into_iter()
                    .map(|(id, count)| InsulatorCount { id, count })
                    .collect(),
                holding,
                missing,
            }
        })
        .collect()
}

/// The bill of materials of a line whose typed structures are resolved
/// ([`Line::resolve`]); cables from `library`, hardware by `hardware`'s
/// rules; no stringing allowance (the drum proposal from the wire
/// library's maximum lengths, by the cut lengths).
///
/// Expected cost: one still-air solve per section in the blocks (a few
/// milliseconds each).
pub fn bill_of_materials(
    line: &Line,
    library: &ohl_cables::Library,
    hardware: &cost::Hardware,
) -> Bom {
    bill_of_materials_ordered(line, library, hardware, &cost::Order::default())
}

/// [`bill_of_materials`] with what is ordered (2026-12-02): the order
/// lengths beside the cut lengths by `order`'s stringing allowance (the
/// cut lengths are the same bit for bit), and the drum proposal by the
/// wire library's maximum lengths or `order`'s.
pub fn bill_of_materials_ordered(
    line: &Line,
    library: &ohl_cables::Library,
    hardware: &cost::Hardware,
    order: &cost::Order,
) -> Bom {
    // C3's question 24: each section's and jumper's wire as its route's
    // library set reads it (a route's release its own line in the bill).
    let read = line.reading_wires();
    // (The line's lookups made once, not once per section.)
    ohl_line::lookups::indexed(&read, Some(library), || {
        bill_read(&read, library, hardware, order)
    })
}

/// The lengths of the spans of `section` that hold all its wire, and their
/// temperature, where those solved, `held`, are less than it is strung with
/// ([`ohl_loads::implausible`]); none: they are not.
fn all_the_wire(
    strung: &ohl_loads::implausible::Strung<'_>,
    library: &ohl_cables::Library,
    section: &ohl_line::Section,
    held: &[f64],
) -> Option<(Vec<f64>, f64)> {
    strung.missing(section, library, held)?;
    strung.as_typed(section, library.get(&section.cable)?)
}

/// [`bill_of_materials_ordered`] of a line whose wires are read
/// ([`Line::reading_wires`]).
fn bill_read(
    line: &Line,
    library: &ohl_cables::Library,
    hardware: &cost::Hardware,
    order: &cost::Order,
) -> Bom {
    let mut notes: Vec<String> = versions::several_note(line).into_iter().collect();
    let versions = versions::Versions::of(line);

    let mut structures: BTreeMap<(Option<String>, Option<String>), Vec<String>> = BTreeMap::new();
    for s in &line.structures {
        structures
            .entry((versions.type_of(s), s.extension.clone()))
            .or_default()
            .push(s.id.clone());
    }
    let structures = structures
        .into_iter()
        .map(|((structure_type, extension), ids)| StructureCount {
            structure_type,
            extension,
            count: ids.len(),
            ids,
        })
        .collect();

    let used = strings_used(line, &mut notes);
    let mut insulators: BTreeMap<String, usize> = BTreeMap::new();
    for (structure, i) in &used {
        let s = line.structure(structure).expect("found above");
        if let Some(name) = insulator_name(s, &s.strings[*i]) {
            let name = versions.insulator(s, name);
            *insulators.entry(name).or_default() += 1;
        }
    }
    let insulators = insulators
        .into_iter()
        .map(|(id, count)| InsulatorCount { id, count })
        .collect();

    let roles = if line.systems.is_empty() {
        None
    } else {
        match line.section_phases() {
            Ok(p) => Some(p),
            Err(e) => {
                notes.push(format!("electrical systems: {e} (roles not told apart)"));
                None
            }
        }
    };
    let role = |id: &str| match &roles {
        None => "wire",
        Some(p) => match p.get(id) {
            Some(Some(_)) => "conductor",
            _ => "earth wire",
        },
    };

    let mut sections = Vec::new();
    let mut cables: BTreeMap<(String, String), (f64, usize)> = BTreeMap::new();
    let mut spacers = 0;
    let mut dampers = 0;
    let mut spans = BTreeSet::new();
    let strung = ohl_loads::implausible::Strung::of(line);
    for s in &line.sections {
        for w in s.points.windows(2) {
            if w[0].structure != w[1].structure {
                let mut pair = [w[0].structure.clone(), w[1].structure.clone()];
                pair.sort();
                spans.insert(pair);
            }
        }
        let chords = || -> Vec<f64> {
            s.points
                .windows(2)
                .map(|w| match (line.wire_point(&w[0]), line.wire_point(&w[1])) {
                    (Some(a), Some(b)) => dist(a.position, b.position),
                    _ => 0.0,
                })
                .collect()
        };
        let (spans_m, temperature, method) = match &s.stringing {
            Stringing::UnstressedLengths {
                lengths,
                temperature,
                ..
            } => (lengths.clone(), *temperature, "given"),
            other => {
                let solved = library
                    .get(&s.cable)
                    .ok_or_else(|| format!("wire type {} not in the wire library", s.cable))
                    .and_then(|c| {
                        ohl_line::solve::clip_lengths(line, s, c).map_err(|e| e.to_string())
                    });
                match solved {
                    // Less wire than it is strung with: what is ordered is
                    // the wire as strung, by the model that has it all.
                    Ok((l, _)) if let Some((whole, t)) = all_the_wire(&strung, library, s, &l) => {
                        notes.push(format!(
                            "section {}: too slack to be solved rolling over its suspension \
                             clamps; its wire is counted as strung, by Calculation options › \
                             Sections in the blocks › Simplified (equal H). Its total is right, \
                             the share of each span is not exact",
                            s.id
                        ));
                        (whole, t, "simplified")
                    }
                    Ok((l, t)) => (l, t, "stringing"),
                    Err(e) => {
                        notes.push(format!(
                            "section {}: {e}; lengths estimated from the chords",
                            s.id
                        ));
                        (chords(), other.temperature(), "chord")
                    }
                }
            }
        };
        let bundle = s.bundle.max(1);
        let per_wire: f64 = spans_m.iter().sum::<f64>();
        let total = per_wire * f64::from(bundle);
        let role = role(&s.id).to_owned();
        let e = cables.entry((s.cable.clone(), role.clone())).or_default();
        e.0 += total;
        e.1 += 1;
        if bundle >= 2
            && let Some(interval) = hardware.spacer_interval
        {
            let i = interval.si();
            spacers += spans_m
                .iter()
                .map(|l| ((l / i).ceil() as usize).saturating_sub(1))
                .sum::<usize>();
        }
        dampers += hardware.dampers_per_span as usize * bundle as usize * spans_m.len();
        let end =
            |p: Option<&ohl_line::SectionPoint>| p.map_or(String::new(), |p| p.structure.clone());
        sections.push(SectionLength {
            section: s.id.clone(),
            cable: s.cable.clone(),
            role,
            from: end(s.points.first()),
            to: end(s.points.last()),
            bundle,
            spans_m,
            temperature,
            method: method.into(),
            length_per_wire_m: per_wire,
            length_m: total,
            order_length_per_wire_m: None,
            order_length_m: None,
        });
    }
    let mut jumpers = Vec::new();
    for j in &line.jumpers {
        let ends = (
            ohl_line::jumper::approximate_end(line, &j.from, 0),
            ohl_line::jumper::approximate_end(line, &j.to, 0),
        );
        let (length, method) = match (j.length, ends) {
            (Some(l), _) => (l, "given"),
            (None, (Some(a), Some(b))) => (
                parabolic_length(dist(a, b), j.sag.unwrap_or(0.0)),
                "chord and sag",
            ),
            _ => {
                notes.push(format!("jumper {}: ends not found (not counted)", j.id));
                continue;
            }
        };
        let bundle = line.jumper_bundle(j).count.max(1);
        let total = length * f64::from(bundle);
        let e = cables
            .entry((j.cable.clone(), "jumper".to_owned()))
            .or_default();
        e.0 += total;
        e.1 += 1;
        let end = |e: &ohl_line::JumperEnd| match (e.structure(), e.as_tap()) {
            (Some(s), _) => s.to_owned(),
            (None, Some(t)) => t.text(),
            (None, None) => String::new(),
        };
        jumpers.push(JumperLength {
            jumper: j.id.clone(),
            cable: j.cable.clone(),
            from: end(&j.from),
            to: end(&j.to),
            bundle,
            method: method.into(),
            length_per_wire_m: length,
            length_m: total,
            order_length_per_wire_m: None,
            order_length_m: None,
            overlap_m: None,
            pieces: 1,
            piece_length_m: None,
        });
    }
    // The order lengths (2026-12-02): beside the cut lengths, never in
    // them; a section has a tail at each end, a jumper none.
    let mut allowances = BTreeMap::new();
    for s in &mut sections {
        if let Some(a) = order.allowance(&s.cable) {
            let per = a.order_length(s.length_per_wire_m, 2);
            s.order_length_per_wire_m = Some(per);
            s.order_length_m = Some(per * f64::from(s.bundle));
            allowances.insert(s.cable.clone(), a);
        }
    }
    // A jumper in two overlapping halves (2026-12-02): + the overlap, two
    // equal halves of that.
    let mut jumper_overlaps = BTreeMap::new();
    for j in &mut jumpers {
        let allowance = order.allowance(&j.cable);
        let overlap = order.jumper_overlap(&j.cable);
        let mut per = match allowance {
            Some(a) => {
                allowances.insert(j.cable.clone(), a);
                a.order_length(j.length_per_wire_m, 0)
            }
            None if overlap.is_some() => j.length_per_wire_m,
            None => continue,
        };
        if let Some(o) = overlap {
            per += o;
            j.overlap_m = Some(o);
            j.pieces = 2;
            j.piece_length_m = Some(per / 2.0);
            jumper_overlaps.insert(j.cable.clone(), o);
        }
        j.order_length_per_wire_m = Some(per);
        j.order_length_m = Some(per * f64::from(j.bundle));
    }
    let cables = cables
        .into_iter()
        .map(|((cable, role), (length_m, items))| {
            let ordered = allowances.contains_key(&cable)
                || (role == "jumper" && jumper_overlaps.contains_key(&cable));
            let order_length_m = ordered.then(|| {
                if role == "jumper" {
                    jumpers
                        .iter()
                        .filter(|j| j.cable == cable)
                        .filter_map(|j| j.order_length_m)
                        .sum()
                } else {
                    sections
                        .iter()
                        .filter(|s| s.cable == cable && s.role == role)
                        .filter_map(|s| s.order_length_m)
                        .sum()
                }
            });
            CableLength {
                cable,
                role,
                length_m,
                items,
                order_length_m,
            }
        })
        .collect();
    // Where a wire may run on through a strain structure from one drum
    // (2026-12-02), unless the cost file cuts at every one.
    let links = if order.cut_at_every_strain_structure {
        Vec::new()
    } else {
        drums::continuations(line, &sections, &jumpers)
    };
    let drums = drums::propose(&sections, &jumpers, &links, library, order);
    let mut hw = Vec::new();
    if spacers > 0 {
        hw.push(HardwareCount {
            item: "spacer".into(),
            count: spacers,
        });
    }
    if dampers > 0 {
        hw.push(HardwareCount {
            item: "damper".into(),
            count: dampers,
        });
    }
    Bom {
        line: line.name.clone(),
        structures,
        insulators,
        cables,
        sections,
        jumpers,
        hardware: hw,
        equipment: Vec::new(),
        spans: spans.len(),
        notes,
        allowances,
        jumper_overlaps,
        drums,
    }
}

/// The header of [`Bom::wires_csv`] (the two order lengths added
/// 2026-12-02, empty without an allowance; then a jumper's overlap, its
/// pieces per wire and their length, 2026-12-02, empty without an
/// overlap).
pub const WIRES_CSV_HEADER: &str = "kind,id,from_structure,to_structure,cable,role,spans,wires,\
length_per_wire_m,length_m,temperature_c,method,estimate,order_length_per_wire_m,order_length_m,\
jumper_overlap_m,pieces,piece_length_m";

/// What [`Bom::wires_text`] and the application say of the lengths
/// without a stringing allowance: cut lengths, nothing added.
pub const CUT_LENGTHS_NOTE: &str = "cut (unstressed) lengths; no stringing allowance set \
(the cost file's [order]): nothing added — add the tails, the sag in the blocks and the drum \
spare for ordering";

/// What they say with one ([`Bom::allowances`]).
pub const ORDER_LENGTHS_NOTE: &str = "cut (unstressed) lengths, never changed; the order \
lengths beside them add the cost file's stringing allowance ([order]): per wire, cut × (1 + \
percent / 100) + 2 × tail, a jumper the percentage only; a wire type without one: nothing \
added, no order length";

/// What they say of the jumpers without an overlap (2026-12-02).
pub const JUMPERS_ONE_PIECE_NOTE: &str =
    "jumpers as one piece; set jumper_overlap for two overlapping halves";

/// What they say of the jumpers with one.
pub const JUMPER_HALVES_NOTE: &str = "a jumper with jumper_overlap is two pieces per wire, one \
from each section's side, overlapping in the middle where the clamps bind both: order length = \
cut × (1 + percent / 100) + overlap, two equal halves of that; its cut length is unchanged";

fn opt_m(x: Option<f64>) -> String {
    x.map_or(String::new(), |v| format!("{v}"))
}

impl Bom {
    /// With the equipment `on` the structures of `line`, and what is said of
    /// it.
    #[must_use]
    pub fn with_equipment(mut self, line: &Line, on: &equipment::OfLine) -> Self {
        self.equipment = on.count(&line.structures);
        self.notes.extend(equipment::notes(&self.equipment));
        self
    }

    /// What the lengths are: [`CUT_LENGTHS_NOTE`] without a stringing
    /// allowance, else [`ORDER_LENGTHS_NOTE`].
    pub fn lengths_note(&self) -> &'static str {
        if self.allowances.is_empty() {
            CUT_LENGTHS_NOTE
        } else {
            ORDER_LENGTHS_NOTE
        }
    }

    /// What the jumpers are (2026-12-02): [`JUMPER_HALVES_NOTE`] when one
    /// has an overlap, [`JUMPERS_ONE_PIECE_NOTE`] when one has none; empty
    /// without jumpers.
    pub fn jumper_notes(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.jumpers.iter().any(|j| j.overlap_m.is_some()) {
            out.push(JUMPER_HALVES_NOTE);
        }
        if self.jumpers.iter().any(|j| j.overlap_m.is_none()) {
            out.push(JUMPERS_ONE_PIECE_NOTE);
        }
        out
    }

    /// What the wire lengths are (none: no wire).
    fn length_notes(&self) -> Vec<&'static str> {
        if self.sections.is_empty() && self.jumpers.is_empty() {
            return Vec::new();
        }
        let mut out = vec![self.lengths_note()];
        out.extend(self.jumper_notes());
        out
    }

    /// The wire lengths per section as CSV ([`WIRES_CSV_HEADER`]): one
    /// `section` row per section (its first and last structure, spans,
    /// wires = subconductors, the cut length per wire and the section's
    /// total, the temperature and how they were found; `estimate` `yes`
    /// for chords), one `jumper` row per jumper, then one `total` row per
    /// cable and role ([`Bom::cables`]: the same totals as the estimate);
    /// the order lengths last (empty without an allowance). Under the table
    /// the notes, those on the structures not.
    pub fn wires_csv(&self) -> String {
        let mut out = String::from(WIRES_CSV_HEADER);
        out.push('\n');
        for s in &self.sections {
            let _ = writeln!(
                out,
                "section,{},{},{},{},{},{},{},{},{},{},{},{},{},{},,,",
                csv_field(&s.section),
                csv_field(&s.from),
                csv_field(&s.to),
                csv_field(&s.cable),
                csv_field(&s.role),
                s.spans_m.len(),
                s.bundle,
                s.length_per_wire_m,
                s.length_m,
                s.temperature,
                s.method,
                if s.estimate() { "yes" } else { "" },
                opt_m(s.order_length_per_wire_m),
                opt_m(s.order_length_m)
            );
        }
        for j in &self.jumpers {
            let _ = writeln!(
                out,
                "jumper,{},{},{},{},jumper,,{},{},{},,{},,{},{},{},{},{}",
                csv_field(&j.jumper),
                csv_field(&j.from),
                csv_field(&j.to),
                csv_field(&j.cable),
                j.bundle,
                j.length_per_wire_m,
                j.length_m,
                j.method,
                opt_m(j.order_length_per_wire_m),
                opt_m(j.order_length_m),
                opt_m(j.overlap_m),
                if j.overlap_m.is_some() {
                    j.pieces.to_string()
                } else {
                    String::new()
                },
                opt_m(j.piece_length_m)
            );
        }
        for c in &self.cables {
            let of = |s: &&SectionLength| s.cable == c.cable && s.role == c.role;
            let spans: usize = self
                .sections
                .iter()
                .filter(of)
                .map(|s| s.spans_m.len())
                .sum();
            let estimate = self.sections.iter().filter(of).any(SectionLength::estimate);
            let spans = if c.role == "jumper" {
                String::new()
            } else {
                spans.to_string()
            };
            let _ = writeln!(
                out,
                "total,,,,{},{},{spans},,,{},,,{},,{},,,",
                csv_field(&c.cable),
                csv_field(&c.role),
                c.length_m,
                if estimate { "yes" } else { "" },
                opt_m(c.order_length_m)
            );
        }
        let notes = (self.notes.iter()).filter(|n| !versions::is_of_structures(n));
        let lengths = self.length_notes().into_iter().map(str::to_owned);
        notes_csv(&mut out, lengths.chain(notes.cloned()));
        out
    }

    /// The wire lengths per section as a text table (as
    /// [`Bom::wires_csv`], lengths to the decimetre; the order lengths
    /// only with an allowance), then the totals per cable and role.
    pub fn wires_text(&self) -> String {
        let mut out = String::new();
        if self.sections.is_empty() && self.jumpers.is_empty() {
            return out;
        }
        let _ = writeln!(out, "Wire lengths per section ({}):", self.lengths_note());
        let halves = !self.jumper_overlaps.is_empty();
        let ordered = !self.allowances.is_empty() || halves;
        let order = |per: Option<f64>, total: Option<f64>| {
            let f = |x: Option<f64>| x.map_or("nothing added".to_owned(), |v| format!("{v:.1}"));
            [f(per), total.map_or(String::new(), |v| format!("{v:.1}"))]
        };
        let head = [
            "section",
            "from",
            "to",
            "wire type",
            "role",
            "spans",
            "wires",
            "per wire m",
            "total m",
            "at °C",
            "method",
            "order/wire m",
            "order total m",
            "overlap m",
            "pieces/wire",
        ]
        .map(str::to_owned);
        let mut rows: Vec<[String; 15]> = vec![head];
        for s in &self.sections {
            let [op, ot] = order(s.order_length_per_wire_m, s.order_length_m);
            rows.push([
                s.section.clone(),
                s.from.clone(),
                s.to.clone(),
                s.cable.clone(),
                s.role.clone(),
                s.spans_m.len().to_string(),
                s.bundle.to_string(),
                format!("{:.1}", s.length_per_wire_m),
                format!("{:.1}", s.length_m),
                format!("{}", s.temperature),
                if s.estimate() {
                    "chord (estimate)".to_owned()
                } else {
                    s.method.clone()
                },
                op,
                ot,
                String::new(),
                String::new(),
            ]);
        }
        for j in &self.jumpers {
            let [op, ot] = order(j.order_length_per_wire_m, j.order_length_m);
            rows.push([
                format!("jumper {}", j.jumper),
                j.from.clone(),
                j.to.clone(),
                j.cable.clone(),
                "jumper".into(),
                String::new(),
                j.bundle.to_string(),
                format!("{:.1}", j.length_per_wire_m),
                format!("{:.1}", j.length_m),
                String::new(),
                j.method.clone(),
                op,
                ot,
                j.overlap_m.map_or(String::new(), |o| format!("{o:.2}")),
                match j.piece_length_m {
                    Some(l) => format!("{} × {l:.2} m", j.pieces),
                    None => "1".to_owned(),
                },
            ]);
        }
        let shown = if halves {
            15
        } else if ordered {
            13
        } else {
            11
        };
        let mut width = [0usize; 15];
        for r in &rows {
            for (k, c) in r.iter().enumerate() {
                width[k] = width[k].max(c.chars().count());
            }
        }
        for r in &rows {
            let cells: Vec<String> = r[..shown]
                .iter()
                .enumerate()
                .map(|(k, c)| {
                    if (5..=9).contains(&k) || k >= 11 {
                        format!("{c:>w$}", w = width[k])
                    } else {
                        format!("{c:<w$}", w = width[k])
                    }
                })
                .collect();
            let _ = writeln!(out, "  {}", cells.join("  ").trim_end());
        }
        let _ = writeln!(out, "Wire totals per wire type and role:");
        for c in &self.cables {
            let what = if c.role == "jumper" {
                "jumper"
            } else {
                "section"
            };
            let _ = writeln!(
                out,
                "  {} ({}): {:.1} m ({} {what}{}){}",
                c.cable,
                c.role,
                c.length_m,
                c.items,
                if c.items == 1 { "" } else { "s" },
                c.order_length_m
                    .map_or(String::new(), |o| format!("; order length {o:.1} m"))
            );
        }
        for (cable, a) in &self.allowances {
            let _ = writeln!(
                out,
                "  stringing allowance of {cable}: {} m per section end, {} %",
                a.tail_m, a.percent
            );
        }
        for (cable, o) in &self.jumper_overlaps {
            let _ = writeln!(out, "  jumper halves of {cable}: overlap {o} m");
        }
        for n in self.jumper_notes() {
            let _ = writeln!(out, "  {n}");
        }
        out
    }
}

/// One line of the estimate.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CostLine {
    /// `"structures"`, `"foundations"`, `"erection"`, `"insulators"`,
    /// `"wire"`, `"stringing"`, `"hardware"`, `"equipment"` or `"fixed"`.
    pub category: String,
    /// What it is.
    pub item: String,
    /// How much.
    pub quantity: f64,
    /// Unit of the quantity (`"pcs"`, `"m"`, `"spans"`).
    pub unit: String,
    /// Price per unit (none: not in the cost file).
    pub unit_price: Option<f64>,
    /// Quantity × unit price.
    pub amount: Option<f64>,
    /// A wire's order length, m (with a stringing allowance; the
    /// `quantity` stays the cut length unless the cost file prices by the
    /// order length).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_quantity: Option<f64>,
}

/// A bill of materials priced (or listed without prices).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CostEstimate {
    /// The bill of materials.
    pub bom: Bom,
    /// Currency label (empty without a cost file).
    pub currency: String,
    /// Lines, in the order of the bill.
    pub lines: Vec<CostLine>,
    /// Sum of the priced lines.
    pub total: f64,
    /// Items without a price (with a cost file).
    pub missing: Vec<String>,
    /// Whether a cost file was used.
    pub priced: bool,
}

fn structure_name(s: &StructureCount) -> String {
    let t = s.structure_type.as_deref().unwrap_or("(no type)");
    match &s.extension {
        Some(e) => format!("{t} ext {e}"),
        None => t.to_owned(),
    }
}

impl CostEstimate {
    /// Prices `bom` with `cost` (none: quantities only).
    pub fn new(mut bom: Bom, cost: Option<&CostData>) -> Self {
        if let Some(c) = cost {
            bom.notes.extend(c.priced_as_the_models(&bom));
        }
        let mut lines = Vec::new();
        let mut orders: Vec<(String, f64)> = Vec::new();
        let supply_item_of = |item: &str, by_order: bool| {
            if by_order {
                format!("{item}, order length")
            } else {
                item.to_owned()
            }
        };
        let mut missing = Vec::new();
        let mut add = |category: &str,
                       item: String,
                       quantity: f64,
                       unit: &str,
                       unit_price: Option<f64>,
                       required: bool| {
            if cost.is_some() && unit_price.is_none() && required {
                missing.push(format!("{category}: {item}"));
            }
            lines.push(CostLine {
                category: category.into(),
                item,
                quantity,
                unit: unit.into(),
                unit_price,
                amount: unit_price.map(|p| p * quantity),
                order_quantity: None,
            });
        };
        for s in &bom.structures {
            let n = s.count as f64;
            let name = structure_name(s);
            let ty = s.structure_type.as_deref().unwrap_or("");
            let supply = cost.and_then(|c| c.structure_supply(ty, s.extension.as_deref()));
            add("structures", name.clone(), n, "pcs", supply, true);
            if let Some(f) = cost
                .and_then(|c| c.structure(ty))
                .and_then(|p| p.foundation)
            {
                add("foundations", name.clone(), n, "pcs", Some(f), false);
            }
            let erection = cost.and_then(|c| {
                c.structure(ty)
                    .and_then(|p| p.erection)
                    .or(c.labour.per_structure)
            });
            if erection.is_some() {
                add("erection", name, n, "pcs", erection, false);
            }
        }
        for i in &bom.insulators {
            let p = cost.and_then(|c| c.insulator(&i.id));
            add("insulators", i.id.clone(), i.count as f64, "pcs", p, true);
        }
        for c in &bom.cables {
            let price = cost.and_then(|x| x.cable(&c.cable));
            let item = format!("{} ({})", c.cable, c.role);
            // The supply by the order length only when the file says so
            // (2026-12-02; default the cut length, as before).
            let by_order = cost.is_some_and(|x| x.order.price_by_order_length);
            let by_order = by_order && c.order_length_m.is_some();
            let supply_item = supply_item_of(&item, by_order);
            let supply = match c.order_length_m {
                Some(o) if by_order => o,
                _ => c.length_m,
            };
            add(
                "wire",
                supply_item,
                supply,
                "m",
                price.map(|p| p.price_per_m),
                true,
            );
            if let Some(o) = c.order_length_m {
                orders.push((supply_item_of(&item, by_order), o));
                orders.push((item.clone(), o));
            }
            if let Some(p) = price.and_then(|p| p.stringing_per_m) {
                add("stringing", item, c.length_m, "m", Some(p), false);
            }
        }
        for h in &bom.hardware {
            let p = cost.and_then(|c| match h.item.as_str() {
                "spacer" => c.hardware.spacer_price,
                "damper" => c.hardware.damper_price,
                _ => None,
            });
            add("hardware", h.item.clone(), h.count as f64, "pcs", p, true);
        }
        // (A cost file has no price for it: listed among those without one.)
        for e in &bom.equipment {
            add("equipment", e.words(), e.count as f64, "pcs", None, true);
        }
        if let Some(p) = cost.and_then(|c| c.labour.per_span) {
            add(
                "stringing",
                "spans".into(),
                bom.spans as f64,
                "spans",
                Some(p),
                false,
            );
        }
        for f in cost.map(|c| c.fixed.as_slice()).unwrap_or_default() {
            add("fixed", f.item.clone(), 1.0, "pcs", Some(f.price), false);
        }
        // The order lengths beside the wire and stringing lines.
        for l in &mut lines {
            if l.category == "wire" || l.category == "stringing" {
                l.order_quantity = orders.iter().find(|o| o.0 == l.item).map(|o| o.1);
            }
        }
        let total = lines.iter().filter_map(|l| l.amount).sum();
        Self {
            bom,
            currency: cost.map(|c| c.currency.clone()).unwrap_or_default(),
            lines,
            total,
            missing,
            priced: cost.is_some(),
        }
    }

    /// A text table: one row per line, the total and what has no price.
    pub fn text(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "Bill of materials: {}", self.bom.line);
        let rows: Vec<[String; 6]> = self
            .lines
            .iter()
            .map(|l| {
                [
                    l.category.clone(),
                    l.item.clone(),
                    quantity(l.quantity, &l.unit),
                    l.unit.clone(),
                    l.unit_price.map_or(String::new(), |p| format!("{p:.2}")),
                    l.amount.map_or(String::new(), |a| format!("{a:.2}")),
                ]
            })
            .collect();
        let head = [
            "category",
            "item",
            "quantity",
            "unit",
            format!("unit price {}", self.currency).trim(),
            format!("amount {}", self.currency).trim(),
        ]
        .map(str::to_owned);
        let shown = if self.priced { 6 } else { 4 };
        let mut width = [0usize; 6];
        for r in std::iter::once(&head).chain(&rows) {
            for (k, c) in r.iter().enumerate() {
                width[k] = width[k].max(c.chars().count());
            }
        }
        let row = |out: &mut String, r: &[String; 6]| {
            let cells: Vec<String> = (0..shown)
                .map(|k| {
                    if k >= 2 && k != 3 {
                        format!("{:>w$}", r[k], w = width[k])
                    } else {
                        format!("{:<w$}", r[k], w = width[k])
                    }
                })
                .collect();
            let _ = writeln!(out, "  {}", cells.join("  ").trim_end());
        };
        row(&mut out, &head);
        for r in &rows {
            row(&mut out, r);
        }
        let _ = writeln!(out, "  spans between structures: {}", self.bom.spans);
        if self.priced {
            let _ = writeln!(out, "Total: {:.2} {}", self.total, self.currency);
            if !self.missing.is_empty() {
                let _ = writeln!(out, "No price in the cost file ({}):", self.missing.len());
                for m in &self.missing {
                    let _ = writeln!(out, "  {m}");
                }
            }
        }
        out.push_str(&self.bom.wires_text());
        if let Some(d) = &self.bom.drums {
            out.push_str(&d.text());
        }
        for n in &self.bom.notes {
            let _ = writeln!(out, "note: {n}");
        }
        out
    }

    /// CSV: `category,item,quantity,unit,unit_price,amount,currency`, a
    /// total row when priced; under the table the items without a price, and
    /// the notes.
    pub fn csv(&self) -> String {
        let mut out = String::from("category,item,quantity,unit,unit_price,amount,currency\n");
        let opt = |x: Option<f64>| x.map_or(String::new(), |v| format!("{v}"));
        for l in &self.lines {
            let _ = writeln!(
                out,
                "{},{},{},{},{},{},{}",
                csv_field(&l.category),
                csv_field(&l.item),
                l.quantity,
                l.unit,
                opt(l.unit_price),
                opt(l.amount),
                csv_field(&self.currency)
            );
        }
        if self.priced {
            let _ = writeln!(
                out,
                "total,,,,,{},{}",
                self.total,
                csv_field(&self.currency)
            );
        }
        let without = (self.priced && !self.missing.is_empty()).then(|| {
            format!(
                "no price in the cost file, not in the total: {}",
                self.missing.join("; ")
            )
        });
        let lengths = self.bom.length_notes().into_iter().map(str::to_owned);
        let notes = without.into_iter().chain(lengths);
        notes_csv(&mut out, notes.chain(self.bom.notes.iter().cloned()));
        out
    }
}

/// `notes` as the last lines of a table in CSV, under its rows: each in one
/// cell that begins with `# `, which no row's first cell does.
pub(crate) fn notes_csv(out: &mut String, notes: impl IntoIterator<Item = String>) {
    for n in notes {
        let _ = writeln!(out, "{}", csv_field(&format!("# {n}")));
    }
}

fn quantity(q: f64, unit: &str) -> String {
    if unit == "m" {
        format!("{q:.1}")
    } else {
        format!("{q}")
    }
}

#[cfg(test)]
mod tests;
