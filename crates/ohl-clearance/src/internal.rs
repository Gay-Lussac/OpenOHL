// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Internal clearances** (roadmap O6, first part; decided 2026-10-25):
//! the electrified parts at each structure against the structure's own
//! body, as solved in each weather case — `ohl internal` (and the desktop
//! application's window, written apart).
//!
//! What is measured, per structure at detail level 2 or 3 (a body:
//! members, a pole):
//!
//! - **the conductors near it**: each span's wire from its clamp at the
//!   structure out to the rule's `reach` (default 20 m, measured in plan
//!   along the solved wire), as solved in the case (the strings' swing is
//!   in the solved shape); a bundle subconductor by subconductor;
//! - **the jumpers at it** (a jumper end on one of its wire points), as
//!   solved; in still air also in their second stable shape where the solve
//!   found one ([`JumperShape::other_still`], 2026-12-17), the nearer of the
//!   two given ([`Part::JumperOther`]);
//! - **the live end of each string** with an electrified volume: its
//!   wire point as solved (the string's bottom, not in still air). A
//!   string without one is left to the conductor (decided 2026-10-27): its
//!   wire point is the conductor's clamp, already measured to the
//!   conductor's surface;
//! - **the volumes on the strings** (second part, 2026-10-25): each
//!   string's **electrified** shapes (its assembly's, its own overrides
//!   merged: [`ohl_structures::StringVolumes`]) placed on the solved string
//!   ([`crate::volumes::place`]: the freedoms, several strings in one
//!   assembly).
//!
//! Each against **every member of the body**: to the member's **surface**
//! where it is known (its solid's triangles: a member whose section has a
//! profile in the section library, a pole's outline); else to its centre
//! line, which leaves out the member's size — **on the unsafe side**, said
//! in the notes per structure and on every row ([`InternalRow::to_surface`]).
//! Each part is also measured against the **grounded** shapes of every
//! string at the structure (top fittings, a tower-side horn: at the
//! structure's potential), to their surface; insulated shapes (the
//! insulator itself) are not clearance targets.
//!
//! Distances are exact on the solved polylines (segment to segment,
//! segment to triangle: [`crate::geometry`]), to the wire's **surface**:
//! the subconductor's radius in the case (iced with ice) and the bound of
//! how far the wire lies off its polyline
//! ([`ohl_line::solve::polyline_error`]) are taken off — a distance is
//! never more than the exact one (conservative). A string's wire point is
//! a point (no fitting's size counted: on the unsafe side unless its
//! fittings are given as shapes). The shapes are measured exactly as
//! convex solids ([`crate::volumes::separation`]: a lower bound within
//! 1 nm, conservative); a torus (a grading ring, not convex) exactly
//! against a point, else by the chords of its circle — never more than
//! the exact distance, at most 0.5 mm less (conservative).
//!
//! The **equipment** fixed to a structure (its type's `[[equipment]]`,
//! 2026-12-28) is measured to as the members are, as earthed solids
//! ([`crate::internal_equipment`]).
//!
//! Earthed wires (earth wires: no potential) are not electrified and not
//! checked. A structure without a body (level 1) is listed as not checked.
//!
//! Rules ([`InternalRule`], `[[internal_rule]]` tables of a rule file
//! `.ohlr`) give the weather cases, the voltages, the required distance (a
//! distance or by voltage, as the clearance rules; optionally another in
//! the cases with wind, `distance_wind`: decided 2026-10-19) and which
//! parts. One row per rule, structure, case and part: its smallest
//! distance to the body and the grounded shapes, the nearest member or
//! shape and the required distance; the worst first.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use ohl_line::index::LineIndex;
use ohl_line::jumper::JumperShape;
use ohl_line::solve::SectionShape;
use ohl_line::{Jumper, Line, Section};

use crate::geometry::{P3, closest_between_segments, closest_segment_triangle, distance as dist};
use crate::internal_sets::{CaseSets, Sets, State, Under};
use crate::rules::Requirement;
use crate::solve_notes::Own;
use crate::volumes::{Convex, StringAt, separation};

/// The reach along a span from its clamp when a rule gives none, m (decided
/// 2026-10-25).
pub const DEFAULT_REACH: f64 = 20.0;

/// One rule of the internal clearance check (`[[internal_rule]]`).
#[derive(Debug, Clone, PartialEq)]
pub struct InternalRule {
    /// Name, for reports.
    pub name: String,
    /// Weather cases (names, `*` `?` wildcards); empty: every case.
    pub cases: Vec<String>,
    /// Nominal voltages of the parts checked, kV; empty: every
    /// electrified part (as the clearance windows' rules).
    pub voltages: Vec<f64>,
    /// Only the parts of systems of this insulation level (decided
    /// 2026-11-11; `insulation = "low"` / `"high"`;
    /// [`ohl_line::electrical::System::insulation`], high when the system
    /// gives none); none: every part, whatever its system's level.
    pub insulation: Option<ohl_line::electrical::InsulationLevel>,
    /// The distance to keep: fixed, or by the part's nominal voltage.
    pub distance: Requirement,
    /// Check the conductors near the structure.
    pub conductors: bool,
    /// Check the jumpers at the structure.
    pub jumpers: bool,
    /// Check the strings' wire points.
    pub string_ends: bool,
    /// How far along each span from its clamp the conductor is checked
    /// (in plan), m.
    pub reach: f64,
    /// Check the volumes on the strings: their electrified shapes, and
    /// every part against their grounded ones.
    pub shapes: bool,
    /// The distance to keep in the cases with wind (a wind pressure above
    /// 0); none: `distance` in every case.
    pub distance_wind: Option<Requirement>,
    /// The distances' increase with the altitude ([`crate::rules::Altitude`]),
    /// taken at the highest point of the structure and of the part
    /// measured (conservative); none: as given at any height.
    pub altitude: Option<crate::rules::Altitude>,
}

impl InternalRule {
    /// A rule for every part in every case, required distance 0 m (to be
    /// set), reach [`DEFAULT_REACH`].
    pub fn blank(name: &str) -> Self {
        Self {
            name: name.into(),
            cases: Vec::new(),
            voltages: Vec::new(),
            insulation: None,
            distance: Requirement::Fixed(0.0),
            conductors: true,
            jumpers: true,
            string_ends: true,
            reach: DEFAULT_REACH,
            shapes: true,
            distance_wind: None,
            altitude: None,
        }
    }

    /// The distance to keep for a part of `kv` in a case with wind
    /// (`wind`) or in still air, at height `h` (m: [`InternalRule::altitude`]).
    pub fn required(&self, kv: f64, wind: bool, h: f64) -> Result<f64, String> {
        let f = crate::rules::Altitude::of(self.altitude.as_ref(), h);
        match (&self.distance_wind, wind) {
            (Some(d), true) => d.at(kv),
            _ => self.distance.at(kv),
        }
        .map(|d| d * f)
    }

    /// What is wrong with it (none: nothing).
    pub fn problem(&self) -> Option<String> {
        if !(self.reach.is_finite() && self.reach > 0.0) {
            return Some(format!("\"{}\": reach must be above 0 m", self.name));
        }
        if !self.conductors && !self.jumpers && !self.string_ends && !self.shapes {
            return Some(format!("\"{}\": checks nothing", self.name));
        }
        None
    }

    /// Whether it applies to weather case `case`.
    pub fn applies(&self, case: &str) -> bool {
        ohl_core::pattern::matches_list(&self.cases, case)
    }

    /// Whether it takes a part of nominal voltage `kv`.
    pub fn takes_voltage(&self, kv: f64) -> bool {
        self.voltages.is_empty() || self.voltages.iter().any(|v| (v - kv).abs() < 1e-6)
    }

    /// Whether it takes a part of a system of insulation level `level`:
    /// its own condition, or any level without one.
    pub fn takes_insulation(&self, level: ohl_line::electrical::InsulationLevel) -> bool {
        self.insulation.is_none_or(|l| l == level)
    }

    /// Its name for the results, with its insulation condition when it
    /// has one — `Phase to steel (insulation low)` — so that a reader
    /// sees which row was applied.
    pub fn label(&self) -> String {
        match self.insulation {
            Some(l) => format!("{} (insulation {})", self.name, l.as_str()),
            None => self.name.clone(),
        }
    }

    /// The parts it checks, in words: "conductors (20 m), jumpers, string
    /// ends" — and its insulation condition, when it has one.
    pub fn describe_parts(&self) -> String {
        let mut parts = Vec::new();
        if self.conductors {
            parts.push(format!("conductors ({} m)", self.reach));
        }
        if self.jumpers {
            parts.push("jumpers".to_owned());
        }
        if self.string_ends {
            parts.push("string ends".to_owned());
        }
        if self.shapes {
            parts.push("string shapes".to_owned());
        }
        if let Some(l) = self.insulation {
            parts.push(format!("insulation {} only", l.as_str()));
        }
        parts.join(", ")
    }

    /// The rule as an `[[internal_rule]]` table of a rule file.
    pub fn to_toml(&self) -> String {
        use std::fmt::Write;
        let q = |t: &str| toml::Value::String(t.to_owned()).to_string();
        let mut t = format!("\n[[internal_rule]]\nname = {}\n", q(&self.name));
        if !self.cases.is_empty() {
            let list: Vec<String> = self.cases.iter().map(|c| q(c)).collect();
            let _ = writeln!(t, "cases = [{}]", list.join(", "));
        }
        if !self.voltages.is_empty() {
            let list: Vec<String> = self.voltages.iter().map(|v| format!("{v:?}")).collect();
            let _ = writeln!(t, "voltages = [{}]", list.join(", "));
        }
        if let Some(l) = self.insulation {
            let _ = writeln!(t, "insulation = \"{}\"", l.as_str());
        }
        let _ = writeln!(t, "distance = {}", self.distance.to_toml());
        if let Some(d) = &self.distance_wind {
            let _ = writeln!(t, "distance_wind = {}", d.to_toml());
        }
        for (k, v) in [
            ("conductors", self.conductors),
            ("jumpers", self.jumpers),
            ("string_ends", self.string_ends),
            ("shapes", self.shapes),
        ] {
            if !v {
                let _ = writeln!(t, "{k} = false");
            }
        }
        if self.reach != DEFAULT_REACH {
            let _ = writeln!(t, "reach = \"{} m\"", self.reach);
        }
        if let Some(a) = &self.altitude {
            let _ = writeln!(t, "altitude = {}", a.to_toml());
        }
        t
    }
}

fn yes() -> bool {
    true
}

/// An `[[internal_rule]]` table as read.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawInternalRule {
    name: String,
    #[serde(default)]
    cases: Vec<String>,
    #[serde(default)]
    voltages: Vec<f64>,
    #[serde(default)]
    insulation: Option<String>,
    distance: crate::rules::RawRequirement,
    #[serde(default = "yes")]
    conductors: bool,
    #[serde(default = "yes")]
    jumpers: bool,
    #[serde(default = "yes")]
    string_ends: bool,
    #[serde(default)]
    reach: Option<ohl_core::units::Length>,
    #[serde(default = "yes")]
    shapes: bool,
    #[serde(default)]
    distance_wind: Option<crate::rules::RawRequirement>,
    #[serde(default)]
    altitude: Option<crate::rules::RawAltitude>,
}

impl RawInternalRule {
    pub(crate) fn resolve(self) -> Result<InternalRule, String> {
        let distance_wind = match self.distance_wind {
            Some(d) => Some(
                d.resolve()
                    .map_err(|e| format!("internal rule \"{}\": distance_wind: {e}", self.name))?,
            ),
            None => None,
        };
        let altitude = match self.altitude {
            Some(a) => Some(
                a.resolve()
                    .map_err(|e| format!("internal rule \"{}\": {e}", self.name))?,
            ),
            None => None,
        };
        let insulation = match self.insulation.as_deref() {
            None => None,
            Some(l) => Some(
                ohl_line::electrical::InsulationLevel::parse(l).ok_or_else(|| {
                    format!(
                        "internal rule \"{}\": insulation \"{l}\": use low or high",
                        self.name
                    )
                })?,
            ),
        };
        let rule = InternalRule {
            altitude,
            insulation,
            distance: self
                .distance
                .resolve()
                .map_err(|e| format!("internal rule \"{}\": distance: {e}", self.name))?,
            name: self.name,
            cases: self.cases,
            voltages: self.voltages,
            conductors: self.conductors,
            jumpers: self.jumpers,
            string_ends: self.string_ends,
            reach: self.reach.map_or(DEFAULT_REACH, |l| l.si()),
            shapes: self.shapes,
            distance_wind,
        };
        match rule.problem() {
            Some(e) => Err(format!("internal rule {e}")),
            None => Ok(rule),
        }
    }
}

/// The circuits no rule takes because of the rules' insulation
/// conditions (decided 2026-11-11): an electrified section whose voltage a
/// rule takes, but only rules of the other insulation level — none
/// without the condition, none of its own level — or whose voltage no rule
/// takes at all (2026-12-24). Not skipped silently: one note per circuit,
/// "NOT CHECKED, NOT ON THE SAFE SIDE: …".
fn no_rule_for_insulation(
    line: &Line,
    rules: &[InternalRule],
    kv_of: &dyn Fn(&str) -> Option<f64>,
    levels: &BTreeMap<String, ohl_line::electrical::InsulationLevel>,
) -> Vec<String> {
    let mut circuits: BTreeSet<(String, &'static str)> = BTreeSet::new();
    let mut voltages: BTreeSet<(String, String)> = BTreeSet::new();
    let usable = rules.iter().any(|r| r.problem().is_none());
    for section in &line.sections {
        let Some(kv) = kv_of(&section.id).filter(|kv| usable && *kv > 0.0) else {
            continue;
        };
        let circuit = || {
            if section.circuit_name.is_empty() {
                format!("section {}", section.id)
            } else {
                section.circuit_name.clone()
            }
        };
        if !rules
            .iter()
            .any(|r| r.problem().is_none() && r.takes_voltage(kv))
        {
            voltages.insert((circuit(), format!("{kv}")));
            continue;
        }
        let Some(level) = levels.get(&section.id) else {
            continue;
        };
        let of_voltage = || {
            rules
                .iter()
                .filter(|r| r.problem().is_none() && r.takes_voltage(kv))
        };
        if !of_voltage().any(|r| r.takes_insulation(*level)) {
            circuits.insert((circuit(), level.as_str()));
        }
    }
    let of_voltage = voltages.into_iter().map(|(circuit, kv)| {
        format!(
            "NOT CHECKED, NOT ON THE SAFE SIDE: no internal rule takes the {kv} kV of {circuit}: a \
             distance too small for it would not be found; add an internal rule for this voltage"
        )
    });
    circuits
        .into_iter()
        .map(|(circuit, level)| {
            format!(
                "NOT CHECKED, NOT ON THE SAFE SIDE: no internal rule for {circuit} (insulation \
                 {level}): the rules of its voltage are for the other insulation level only, so \
                 a distance too small for it would not be found; add an internal rule for this \
                 insulation level"
            )
        })
        .chain(of_voltage)
        .collect()
}

/// A member of a structure's body, in project coordinates.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BodyMember {
    /// The member's id (none: a body polyline, a pole).
    pub id: Option<String>,
    /// Its centre line (a polyline), m.
    pub line: Vec<[f64; 3]>,
    /// Its solid's triangles, m; empty: its size is not known (measured to
    /// its centre line).
    pub solid: Vec<[[f64; 3]; 3]>,
}

/// A structure's body, in project coordinates.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StructureBody {
    /// The structure's id.
    pub structure: String,
    /// Its members (a pole as one member).
    pub members: Vec<BodyMember>,
    /// The equipment fixed to it ([`crate::internal_equipment::place`]):
    /// the solids and rods of its pieces, each under its piece's name.
    pub equipment: Vec<BodyMember>,
}

impl StructureBody {
    /// The members, then the equipment, each with whether it is equipment.
    pub(crate) fn parts(&self) -> impl Iterator<Item = (&BodyMember, bool)> {
        (self.members.iter().map(|m| (m, false))).chain(self.equipment.iter().map(|e| (e, true)))
    }
}

/// The bodies of the structures of `line` at levels 2 and 3 as placed in
/// project coordinates (the type at the structure's feet,
/// `ohl_line::links::feet`, turned by its orientation), the way the
/// views draw them, `ohl internal` and OHL-Design's check take them (one
/// copy for both, code review 2026-10-26): each member's centre line and
/// its solid where its profile is known; a pole one member, `pole`, its
/// axis and its outline's solid. A structure choosing its legs one by one
/// takes its body with those legs when `bodies` holds it
/// ([`Bodies::get_placed`](ohl_structures_fe::drawn::Bodies::get_placed),
/// decided 2026-12-13, O30.4); without legs chosen, its type's. A
/// structure without a type or a body (level 1) is left out.
pub fn structure_bodies(
    line: &Line,
    bodies: &ohl_structures_fe::drawn::Bodies,
) -> Vec<StructureBody> {
    let mut out = Vec::new();
    for st in &line.structures {
        let Some(b) = st
            .structure_type
            .as_deref()
            .and_then(|t| bodies.get_placed(t, st.extension.as_deref(), &st.legs))
        else {
            continue;
        };
        let at = ohl_line::links::feet(st);
        let place =
            |p: &[f64; 3]| ohl_structures::structures::to_global(at, st.orientation_deg, *p);
        let mut members: Vec<BodyMember> = b
            .members
            .iter()
            .map(|m| BodyMember {
                id: m.id.clone(),
                line: m.points.iter().map(place).collect(),
                solid: m.solid.iter().map(|t| t.each_ref().map(place)).collect(),
            })
            .collect();
        if let Some(p) = &b.pole
            && let (Some(lo), Some(hi)) = (p.rings.first(), p.rings.last())
        {
            members.push(BodyMember {
                id: Some("pole".into()),
                line: vec![place(&[0.0, 0.0, lo.0]), place(&[0.0, 0.0, hi.0])],
                solid: p.solid.iter().map(|t| t.each_ref().map(place)).collect(),
            });
        }
        out.push(StructureBody {
            structure: st.id.clone(),
            members,
            equipment: Vec::new(),
        });
    }
    out
}

/// An electrified part measured.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    /// A span's conductor near the structure: the section and the span's
    /// index in it (from 0).
    Conductor {
        /// The section.
        section: String,
        /// The span's index in the section, from 0.
        span: usize,
    },
    /// A jumper (its id).
    Jumper(String),
    /// A jumper (its id) in its other stable shape in still air
    /// ([`JumperShape::other_still`]), nearer than the one it is solved in
    /// (2026-12-17).
    JumperOther(String),
    /// A string's wire point, by the string's label on the structure.
    StringEnd {
        /// The string's label.
        label: String,
    },
    /// An electrified shape on a string.
    Shape {
        /// The string's label.
        label: String,
        /// The shape's name.
        shape: String,
        /// Several strings in one assembly: which string's copy (from 0).
        copy: Option<usize>,
    },
}

/// "A1 clamp", "A1 horn (string 2)": a shape on a string.
fn shape_text(label: &str, shape: &str, copy: Option<usize>) -> String {
    match copy {
        Some(k) => format!("{label} {shape} (string {})", k + 1),
        None => format!("{label} {shape}"),
    }
}

impl std::fmt::Display for Part {
    /// "S1 span 2", "jumper J1", "jumper J1, other shape", "string A1 end".
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Conductor { section, span } => write!(f, "{section} span {}", span + 1),
            Self::Jumper(j) => write!(f, "jumper {j}"),
            Self::JumperOther(j) => write!(f, "jumper {j}, other shape"),
            Self::StringEnd { label } => write!(f, "string {label} end"),
            Self::Shape { label, shape, copy } => {
                write!(f, "string {}", shape_text(label, shape, *copy))
            }
        }
    }
}

/// One part at one structure in one case, under one rule.
#[derive(Debug, Clone, PartialEq)]
pub struct InternalRow {
    /// Index of the rule.
    pub rule: usize,
    /// The weather case.
    pub case: String,
    /// The structure.
    pub structure: String,
    /// The part.
    pub part: Part,
    /// The nearest member's id (none: a body polyline, or a grounded
    /// shape is nearer); of equipment its piece's name.
    pub member: Option<String>,
    /// The nearest is equipment fixed to the structure (2026-12-28).
    pub equipment: bool,
    /// The nearest grounded shape, when one is nearer than every member:
    /// "string A1 top horn".
    pub grounded: Option<String>,
    /// The smallest distance of the part's surface to the body, m
    /// (negative: into it).
    pub distance: f64,
    /// The required distance, m.
    pub required: f64,
    /// Whether it is to the nearest member's or shape's surface (else to
    /// the member's centre line: its size not counted, on the unsafe
    /// side).
    pub to_surface: bool,
    /// The point of the part (its axis) nearest the body, m.
    pub at: [f64; 3],
    /// The point of the member nearest it, m.
    pub on_member: [f64; 3],
    /// The parameter sets it is under, where the part or what it is nearest
    /// can be under several: the worst of them (2027-01-01). None: one set.
    pub under: Option<Under>,
}

impl InternalRow {
    /// The weather case, with the parameters the row is under: "ice, under
    /// route B's parameters".
    pub fn case_words(&self) -> String {
        match &self.under {
            Some(u) => format!("{}, {}", self.case, u.words),
            None => self.case.clone(),
        }
    }

    /// Whether the distance is at least the required one.
    pub fn pass(&self) -> bool {
        self.distance >= self.required
    }

    /// What it is nearest, in words: the member's id, "shape string A1
    /// horn", "pole", "equipment Antenna"; empty: a body polyline.
    pub fn against(&self) -> String {
        match (&self.grounded, &self.member) {
            (Some(g), _) => format!("shape {g}"),
            (None, Some(m)) => m.clone(),
            (None, None) => String::new(),
        }
    }
}

/// The result of a check.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InternalReport {
    /// Every part at every structure in every case of every rule, the
    /// smallest margin (distance − required) first.
    pub rows: Vec<InternalRow>,
    /// Structures not checked, and why.
    pub not_checked: Vec<(String, String)>,
    /// What else to know (members to their centre lines, voltages a rule
    /// has no distance for, rules not checked).
    pub notes: Vec<String>,
}

impl InternalReport {
    /// The rows below their required distance.
    pub fn failures(&self) -> impl Iterator<Item = &InternalRow> {
        self.rows.iter().filter(|r| !r.pass())
    }

    /// How much was not checked: the structures ([`Self::not_checked`])
    /// and what the notes say of it.
    pub fn left_out(&self) -> usize {
        self.not_checked.len() + crate::not_checked::left_out(&self.notes)
    }

    /// The results as CSV: a row each, then one (`status` "not checked") for
    /// each structure not checked and for each note of something not checked,
    /// with why in its first column (2027-01-01).
    pub fn csv(&self, rules: &[InternalRule]) -> String {
        use std::fmt::Write;
        let q = ohl_core::text::csv_field;
        let mut out = String::from(
            "rule,case,structure,part,member,distance_m,required_m,margin_m,to,status,x,y,z,member_x,member_y,member_z,parameters\n",
        );
        for r in &self.rows {
            let [distance, required, margin] = crate::written::cells(r.distance, Some(r.required));
            let _ = writeln!(
                out,
                "{},{},{},{},{},{distance},{required},{margin},{},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{}",
                q(&rules[r.rule].label()),
                q(&r.case),
                q(&r.structure),
                q(&r.part.to_string()),
                q(&r.against()),
                if r.to_surface {
                    "surface"
                } else {
                    "centre line"
                },
                if r.pass() { "pass" } else { "fail" },
                r.at[0],
                r.at[1],
                r.at[2],
                r.on_member[0],
                r.on_member[1],
                r.on_member[2],
                q(r.under.as_ref().map_or("", |u| &u.words)),
            );
        }
        let left_out = (self.not_checked.iter()).map(|(s, why)| (s.as_str(), why.as_str()));
        let notes = (self.notes.iter()).filter(|n| ohl_document::is_open(n));
        for (structure, why) in left_out.chain(notes.map(|n| ("", n.as_str()))) {
            let why = (why.strip_prefix(crate::not_checked::MARK))
                .map_or(why, |w| w.trim_start_matches(": "));
            let _ = writeln!(
                out,
                "{},,{},,,,,,,not checked,,,,,,,",
                q(&format!("not checked: {why}")),
                q(structure),
            );
        }
        out
    }
}

/// An axis-aligned box.
#[derive(Debug, Clone, Copy)]
struct Aabb {
    lo: P3,
    hi: P3,
}

impl Aabb {
    fn empty() -> Self {
        Self {
            lo: [f64::INFINITY; 3],
            hi: [f64::NEG_INFINITY; 3],
        }
    }

    fn add(&mut self, p: P3) {
        for (k, v) in p.into_iter().enumerate() {
            self.lo[k] = self.lo[k].min(v);
            self.hi[k] = self.hi[k].max(v);
        }
    }

    fn of(points: impl IntoIterator<Item = P3>) -> Self {
        let mut b = Self::empty();
        for p in points {
            b.add(p);
        }
        b
    }

    /// The smallest distance between two boxes (0 when they overlap).
    fn gap(&self, o: &Aabb) -> f64 {
        let mut s = 0.0;
        for k in 0..3 {
            let g = (self.lo[k] - o.hi[k]).max(o.lo[k] - self.hi[k]).max(0.0);
            s += g * g;
        }
        s.sqrt()
    }
}

/// A member ready to measure: its box, and each triangle's or segment's.
struct Prepared<'a> {
    member: &'a BodyMember,
    /// A piece of equipment.
    equipment: bool,
    bounds: Aabb,
    triangles: Vec<Aabb>,
    segments: Vec<Aabb>,
}

fn prepare(body: &StructureBody) -> Vec<Prepared<'_>> {
    (body.parts())
        .filter(|(m, _)| !m.line.is_empty() || !m.solid.is_empty())
        .map(|(m, equipment)| {
            let triangles: Vec<Aabb> = m.solid.iter().map(|t| Aabb::of(*t)).collect();
            let segments: Vec<Aabb> = if m.line.len() == 1 {
                vec![Aabb::of([m.line[0]])]
            } else {
                m.line.windows(2).map(|w| Aabb::of([w[0], w[1]])).collect()
            };
            let bounds = if m.solid.is_empty() {
                Aabb::of(m.line.iter().copied())
            } else {
                Aabb::of(m.solid.iter().flatten().copied())
            };
            Prepared {
                member: m,
                equipment,
                bounds,
                triangles,
                segments,
            }
        })
        .collect()
}

/// Whether a conductor's clamp at `clamp` checked out to `reach` (m, in
/// plan along the wire) leaves members of `members` (`bounds`: their box)
/// it can come nearer to than `required` (m) unchecked (decided
/// 2026-12-06): the wire beyond the reach lies at least the reach from
/// the clamp in plan, so a member point farther from the clamp than the
/// reach less the required distance can be nearer to it than required.
/// The farthest member point's distance from the clamp in plan, m, when
/// so (the corners of the box first, the members' points only when they
/// are beyond); else `None`.
fn reach_short(
    members: &[Prepared],
    bounds: &Aabb,
    clamp: P3,
    required: f64,
    reach: f64,
) -> Option<f64> {
    let plan = |p: &[f64; 3]| (p[0] - clamp[0]).hypot(p[1] - clamp[1]);
    let corners = [
        [bounds.lo[0], bounds.lo[1], 0.0],
        [bounds.lo[0], bounds.hi[1], 0.0],
        [bounds.hi[0], bounds.lo[1], 0.0],
        [bounds.hi[0], bounds.hi[1], 0.0],
    ];
    if corners.iter().map(plan).fold(0.0, f64::max) + required <= reach {
        return None;
    }
    let far = members
        .iter()
        .flat_map(|m| m.member.line.iter().chain(m.member.solid.iter().flatten()))
        .map(plan)
        .fold(0.0, f64::max);
    (far + required > reach).then_some(far)
}

/// What the results say when [`reach_short`] (decided 2026-12-06): the
/// structure, how far its members reach from a clamp in plan and the
/// reach that covers them (rounded up to 0.1 m).
fn reach_note(
    structure: &str,
    members: &[Prepared],
    far: f64,
    required: f64,
    rule: &InternalRule,
) -> String {
    let what = match members.iter().any(|m| m.equipment) {
        true => "members or equipment",
        false => "members",
    };
    let cover = ((far + required) * 10.0 - 1e-6).ceil() / 10.0;
    format!(
        "NOT ON THE SAFE SIDE: {structure}: {what} up to {far:.2} m from a conductor's clamp \
         in plan, which with the required {required:.2} m is more than the reach of \"{}\" \
         ({} m): the conductor beyond the reach is not checked, so it can come nearer to those \
         members than required without being reported; a reach of at least {cover:.1} m covers \
         them",
        rule.name, rule.reach
    )
}

/// The nearest approach of the polylines `wires` to the body `members`:
/// (distance between the axes, the point on the wire, the point on the
/// member, the member's index). A polyline of one point is that point.
fn nearest(wires: &[Vec<P3>], members: &[Prepared]) -> Option<(f64, P3, P3, usize)> {
    let mut best: Option<(f64, P3, P3, usize)> = None;
    for w in wires {
        if w.is_empty() {
            continue;
        }
        let segs: Vec<(P3, P3, Aabb)> = if w.len() == 1 {
            vec![(w[0], w[0], Aabb::of([w[0]]))]
        } else {
            w.windows(2)
                .map(|s| (s[0], s[1], Aabb::of([s[0], s[1]])))
                .collect()
        };
        let wb = Aabb::of(w.iter().copied());
        // Members by the gap of their boxes: none beyond the best so far
        // can be nearer.
        let mut order: Vec<(f64, usize)> = members
            .iter()
            .enumerate()
            .map(|(k, m)| (m.bounds.gap(&wb), k))
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (gap, k) in order {
            let limit = best.map_or(f64::INFINITY, |b| b.0);
            if gap >= limit {
                break;
            }
            let m = &members[k];
            for (p, q, sb) in &segs {
                let limit = best.map_or(f64::INFINITY, |b| b.0);
                if sb.gap(&m.bounds) >= limit {
                    continue;
                }
                let keep = |best: &mut Option<(f64, P3, P3, usize)>, a: P3, b: P3| {
                    let d = dist(a, b);
                    if best.is_none_or(|x| d < x.0) {
                        *best = Some((d, a, b, k));
                    }
                };
                if m.member.solid.is_empty() {
                    let line = &m.member.line;
                    if line.len() == 1 {
                        let (a, b) = closest_between_segments(*p, *q, line[0], line[0]);
                        keep(&mut best, a, b);
                    }
                    for (i, s) in line.windows(2).enumerate() {
                        if sb.gap(&m.segments[i]) >= best.map_or(f64::INFINITY, |b| b.0) {
                            continue;
                        }
                        let (a, b) = closest_between_segments(*p, *q, s[0], s[1]);
                        keep(&mut best, a, b);
                    }
                } else {
                    // An end inside the (closed) solid: into it, 0.
                    for e in [*p, *q] {
                        if m.bounds.gap(&Aabb::of([e])) == 0.0 && inside(e, &m.member.solid) {
                            keep(&mut best, e, e);
                        }
                    }
                    for (i, t) in m.member.solid.iter().enumerate() {
                        if sb.gap(&m.triangles[i]) >= best.map_or(f64::INFINITY, |b| b.0) {
                            continue;
                        }
                        let (a, b) = closest_segment_triangle(*p, *q, t[0], t[1], t[2]);
                        keep(&mut best, a, b);
                    }
                }
            }
        }
    }
    best
}

/// Whether `p` is inside the closed triangle mesh `solid` (a ray's
/// crossings counted: odd inside; a hollow member's inner faces count as
/// well, so its hole is outside).
fn inside(p: P3, solid: &[[[f64; 3]; 3]]) -> bool {
    // A direction unlikely to graze an edge of a drawn profile.
    let far = 1e4;
    let q = [
        p[0] + far * 0.573_576_436,
        p[1] + far * 0.469_471_563,
        p[2] + far * 0.671_558_955,
    ];
    solid
        .iter()
        .filter(|t| crate::geometry::segment_through_triangle(p, q, t[0], t[1], t[2]).is_some())
        .count()
        % 2
        == 1
}

/// The part of polyline `points` within `reach` (in plan, along it) of its
/// start (`from_start`) or of its end, in its own order.
fn near_end(points: &[P3], reach: f64, from_start: bool) -> Vec<P3> {
    let mut pts: Vec<P3> = points.to_vec();
    if !from_start {
        pts.reverse();
    }
    let mut out: Vec<P3> = Vec::new();
    let mut run = 0.0;
    for (k, p) in pts.iter().enumerate() {
        if k == 0 {
            out.push(*p);
            continue;
        }
        let a = pts[k - 1];
        let h = (p[0] - a[0]).hypot(p[1] - a[1]);
        if run + h >= reach {
            let t = if h > 0.0 { (reach - run) / h } else { 1.0 };
            out.push([0, 1, 2].map(|i| a[i] + (p[i] - a[i]) * t));
            break;
        }
        run += h;
        out.push(*p);
    }
    if !from_start {
        out.reverse();
    }
    out
}

/// A weather case as solved, for the check.
#[derive(Debug, Clone, Copy)]
pub struct SolvedCase<'a> {
    /// The case's name.
    pub name: &'a str,
    /// With wind (a wind pressure above 0): the rules' `distance_wind`.
    pub wind: bool,
    /// The line's sections solved in it.
    pub sections: &'a [SectionShape],
    /// Its jumpers solved in it.
    pub jumpers: &'a [JumperShape],
    /// The sections and jumpers that can be under other parameter sets, solved
    /// under those too ([`crate::internal_sets::Sets::solve`]); none: a line of
    /// one set (else the check says that it took one alone).
    pub sets: Option<&'a CaseSets<'a>>,
}

/// The volumes of a string of the line: its assembly's freedoms and
/// strings, its shapes with its own merged in.
#[derive(Debug, Clone, PartialEq)]
pub struct StringFit {
    /// The structure.
    pub structure: String,
    /// The string's label.
    pub label: String,
    /// Its volumes (the shapes merged:
    /// [`ohl_structures::StringVolumes::with_overrides`]).
    pub volumes: ohl_structures::StringVolumes,
    /// Its top and wire point in still air (as placed in the line), m.
    pub still: (P3, P3),
    /// Its structure's orientation, degrees.
    pub orientation_deg: f64,
}

/// The strings with volumes by structure and string label.
pub type FitIndex<'a> = std::collections::HashMap<(&'a str, &'a str), &'a StringFit>;

/// The strings of `line` (as resolved) with volumes: each string's
/// assembly's from `insulators`, its own shapes merged in. Strings
/// without any: left out.
pub fn string_fits(line: &Line, insulators: &ohl_structures::InsulatorLibrary) -> Vec<StringFit> {
    let mut out = Vec::new();
    for st in &line.structures {
        for x in &st.strings {
            let volumes = x
                .insulator
                .as_deref()
                .and_then(|id| insulators.get(id))
                .map(|a| a.volumes.clone())
                .unwrap_or_default();
            let shapes = volumes.with_overrides(&x.shapes);
            if shapes.is_empty() {
                continue;
            }
            let (Some(top), Some(wire)) = (st.node(&x.top), st.wire(&x.wire)) else {
                continue;
            };
            out.push(StringFit {
                structure: st.id.clone(),
                label: x.label.clone(),
                volumes: ohl_structures::StringVolumes { shapes, ..volumes },
                still: (top.position(), wire.position),
                orientation_deg: st.orientation_deg,
            });
        }
    }
    out
}

/// The conductor's direction in plan at point `p` of a solved section:
/// from its clamp before to the one after (at an end: from or to its
/// own); none: not known.
pub fn wire_direction(shape: &SectionShape, p: usize) -> Option<[f64; 2]> {
    let c = &shape.clamps;
    let here = c.get(p)?;
    let a = p.checked_sub(1).and_then(|k| c.get(k)).unwrap_or(here);
    let b = c.get(p + 1).unwrap_or(here);
    let d = [b[0] - a[0], b[1] - a[1]];
    (d[0].hypot(d[1]) > 1e-9).then_some(d)
}

/// The shapes on string `state` (at point `p` of the solved section
/// `shape`) by its volumes `fit`, placed ([`crate::volumes::place`]).
pub fn placed_shapes(
    fit: &StringFit,
    state: &ohl_line::solve::StringState,
    shape: &SectionShape,
    p: usize,
) -> Vec<crate::volumes::Placed> {
    let at = StringAt {
        top: state.top,
        bottom: state.bottom,
        still: fit.still,
        strain: state.strain,
        orientation_deg: fit.orientation_deg,
        wire_direction: wire_direction(shape, p),
    };
    crate::volumes::place(&fit.volumes, &fit.volumes.shapes, &at)
}

/// One part to measure at a structure: what it is, its voltage, its
/// polylines (subconductors) or its solids (a shape), and what is taken
/// off the distance between the axes (radius and polyline bound).
struct Piece {
    part: Part,
    kv: f64,
    wires: Vec<Vec<P3>>,
    /// A jumper's polylines in its other stable shape in still air
    /// ([`Part::JumperOther`]); none for the other parts.
    other: Vec<Vec<P3>>,
    solids: Vec<Convex>,
    allowance: f64,
    /// A conductor's clamp at the structure (its solved centre line's end
    /// there), for the reach's note ([`reach_short`]); none for the other
    /// parts.
    clamp: Option<P3>,
    /// A jumper in the wind that can rest in two shapes without it: how far
    /// apart, m ([`JumperShape::still_apart`]) — the wind from the other one
    /// is not solved.
    unseen: Option<f64>,
    state: State,
}

/// A jumper measured in both its stable shapes in still air: where it comes
/// nearest, and its distance in each, m.
struct TwoShapes<'a> {
    structure: &'a str,
    case: &'a str,
    /// In the shape taken (of lowest energy).
    taken: f64,
    /// In the other one.
    other: f64,
}

impl TwoShapes<'_> {
    fn nearer(&self) -> f64 {
        self.taken.min(self.other)
    }
}

/// The first 10 of `list`, then how many more.
pub(crate) fn first_ten(list: Vec<String>, between: &str) -> String {
    let more = list.len().saturating_sub(10);
    let mut text = list.into_iter().take(10).collect::<Vec<_>>().join(between);
    if more > 0 {
        text.push_str(&format!("{between}… and {more} more"));
    }
    text
}

/// What the results say of the jumpers measured in both their stable shapes
/// in still air (2026-12-17); none without one.
fn two_shapes_note(both: &BTreeMap<String, TwoShapes>) -> Option<String> {
    (!both.is_empty()).then(|| {
        let list = both
            .iter()
            .map(|(id, x)| {
                format!(
                    "{id} at {} in \"{}\": {:.2} m in the shape of lowest energy, {:.2} m in its \
                     other shape",
                    x.structure, x.case, x.taken, x.other
                )
            })
            .collect();
        format!(
            "{} jumper(s) can rest in two shapes without wind: both measured there, the smaller \
             distance given (\"other shape\" in the part's name: it is the other shape's, \
             which the views do not draw): {}",
            both.len(),
            first_ten(list, "; ")
        )
    })
}

/// What the results say of the jumpers measured in the wind that can rest in
/// two shapes without it (`unseen`: how far apart, m; 2026-12-17); none
/// without one.
fn unseen_note(unseen: &BTreeMap<String, f64>) -> Option<String> {
    (!unseen.is_empty()).then(|| {
        let list = unseen
            .iter()
            .map(|(id, apart)| format!("{id}, up to {apart:.2} m apart"))
            .collect();
        format!(
            "NOT ON THE SAFE SIDE: {} jumper(s) can rest in two shapes without wind ({}): in the \
             wind they are measured blown from the one of lowest energy alone. Left out: their \
             positions in the wind when they hang in the other shape — blown from there a jumper \
             can come nearer to the structure than shown. What makes it safe: one shape left (a \
             hinged clamp, another clamp angle or a smaller sag), the shape checked on site, or \
             those positions by hand",
            unseen.len(),
            first_ten(list, "; ")
        )
    })
}

/// A grounded shape at a structure: its name for the rows, its solid and
/// its box.
struct Grounded {
    name: String,
    convex: Convex,
    bounds: Aabb,
    state: State,
}

/// What a part is nearest.
#[derive(Clone, Copy)]
enum Target {
    /// A member (its index).
    Member(usize),
    /// A grounded shape (its index).
    Shape(usize),
}

/// The box of a convex solid.
fn aabb(c: &Convex) -> Aabb {
    let (lo, hi) = c.bounds();
    Aabb { lo, hi }
}

/// The nearest so far: distance, the point on the part, on the target,
/// the target.
type Best = Option<(f64, P3, P3, Target)>;

fn keep(best: &mut Best, d: f64, a: P3, b: P3, t: Target) {
    if best.is_none_or(|x| d < x.0) {
        *best = Some((d, a, b, t));
    }
}

fn limit(best: &Best) -> f64 {
    best.map_or(f64::INFINITY, |b| b.0)
}

/// The nearest approach of the solids `solids` to the members and the
/// grounded shapes: (distance between their surfaces — a member without
/// a solid: to its centre line —, the point on the solid, the point on
/// the target, the target).
fn nearest_solid(solids: &[Convex], members: &[Prepared], grounded: &[&Grounded]) -> Best {
    let mut best: Best = None;
    for c in solids {
        let cb = aabb(c);
        for (k, g) in grounded.iter().enumerate() {
            if cb.gap(&g.bounds) >= limit(&best) {
                continue;
            }
            let s = separation(c, &g.convex);
            keep(&mut best, s.distance, s.on_a, s.on_b, Target::Shape(k));
        }
        let mut order: Vec<(f64, usize)> = members
            .iter()
            .enumerate()
            .map(|(k, m)| (m.bounds.gap(&cb), k))
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (gap, k) in order {
            if gap >= limit(&best) {
                break;
            }
            let m = &members[k];
            if m.member.solid.is_empty() {
                let line = &m.member.line;
                if line.len() == 1 {
                    let s = separation(c, &Convex::Point(line[0]));
                    keep(&mut best, s.distance, s.on_a, s.on_b, Target::Member(k));
                }
                for (i, w) in line.windows(2).enumerate() {
                    if cb.gap(&m.segments[i]) >= limit(&best) {
                        continue;
                    }
                    let s = separation(c, &Convex::Segment(w[0], w[1]));
                    keep(&mut best, s.distance, s.on_a, s.on_b, Target::Member(k));
                }
            } else {
                // Its centre inside the (closed) solid: into it, 0.
                let centre = c.centre();
                if m.bounds.gap(&Aabb::of([centre])) == 0.0 && inside(centre, &m.member.solid) {
                    keep(&mut best, 0.0, centre, centre, Target::Member(k));
                }
                for (i, t) in m.member.solid.iter().enumerate() {
                    if cb.gap(&m.triangles[i]) >= limit(&best) {
                        continue;
                    }
                    let s = separation(c, &Convex::Triangle(*t));
                    keep(&mut best, s.distance, s.on_a, s.on_b, Target::Member(k));
                }
            }
        }
    }
    best
}

/// The nearest approach of the polylines `wires` to the grounded shapes:
/// (distance from the wire's axis to the shape's surface, the point on
/// the wire, on the shape, the shape).
fn nearest_grounded(wires: &[Vec<P3>], grounded: &[&Grounded]) -> Best {
    let mut best: Best = None;
    for w in wires {
        let segs: Vec<Convex> = if w.len() == 1 {
            vec![Convex::Point(w[0])]
        } else {
            w.windows(2).map(|s| Convex::Segment(s[0], s[1])).collect()
        };
        for seg in &segs {
            let sb = aabb(seg);
            for (k, g) in grounded.iter().enumerate() {
                if sb.gap(&g.bounds) >= limit(&best) {
                    continue;
                }
                let s = separation(seg, &g.convex);
                keep(&mut best, s.distance, s.on_a, s.on_b, Target::Shape(k));
            }
        }
    }
    best
}

/// Checks the electrified parts at each structure of `line` with a body in
/// `bodies` against that body and the grounded shapes on its strings, in
/// each weather case of `solved` that `rules` apply to and `filter` lets
/// through at the structure (and the part's section). `fits`: the strings
/// with volumes ([`string_fits`]); none: no shapes checked.
///
/// Expected cost: per structure and case, the parts near it against its
/// members and shapes, pruned by boxes — milliseconds per structure (a
/// shape against a triangle: a few dozen steps at most); one budget step
/// per structure in each case and rule (`budget`: the exit clause). Of a line
/// whose routes carry parameters, each part once per state it is solved in
/// ([`crate::internal_sets`]).
pub fn check(
    line: &Line,
    solved: &[SolvedCase],
    bodies: &[StructureBody],
    fits: &[StringFit],
    rules: &[InternalRule],
    filter: &ohl_weather::CaseFilter,
    budget: &ohl_core::budget::Budget,
) -> Result<InternalReport, String> {
    let at = bodies.iter().map(|b| b.structure.clone()).collect();
    let sets: Option<&Sets> = solved.iter().find_map(|c| c.sets).map(|s| s.of);
    let mut report = InternalReport {
        notes: crate::solve_notes::of(
            line,
            None,
            solved.iter().flat_map(|c| c.sections),
            crate::solve_notes::Check {
                structures: Some(&at),
                every_set: sets.is_some(),
                ..crate::solve_notes::Check::own(Own::StructureBody)
            },
        ),
        ..InternalReport::default()
    };
    let potentials = line.potentials().map_err(|e| e.to_string())?;
    let kv_of = |section: &str| -> Option<f64> {
        potentials
            .get(section)
            .copied()
            .flatten()
            .map(|p| p.nominal_kv)
    };
    // Each electrified section's insulation level: its system's (high
    // when the system gives none).
    let levels: BTreeMap<String, ohl_line::electrical::InsulationLevel> = line
        .section_phases()
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter_map(|(id, at)| at.map(|(k, _)| (id, line.systems[k].insulation())))
        .collect();
    report
        .notes
        .extend(no_rule_for_insulation(line, rules, &kv_of, &levels));
    // (The first body of a structure counts.)
    let mut body_of: HashMap<&str, &StructureBody> = HashMap::new();
    for b in bodies {
        body_of.entry(&b.structure).or_insert(b);
    }
    // The structures with a body, in the line's order.
    let mut checked: Vec<(&str, Vec<Prepared>)> = Vec::new();
    for st in &line.structures {
        match body_of.get(st.id.as_str()) {
            None => report
                .not_checked
                .push((st.id.clone(), "level 1: no body".into())),
            Some(b) => {
                let prepared = prepare(b);
                // (Equipment alone is no body.)
                if prepared.iter().all(|m| m.equipment) {
                    report
                        .not_checked
                        .push((st.id.clone(), "its body has no member".into()));
                    continue;
                }
                let members = prepared.iter().filter(|m| !m.equipment);
                let lines = (members.clone())
                    .filter(|m| m.member.solid.is_empty())
                    .count();
                if lines > 0 {
                    report.notes.push(format!(
                        "NOT ON THE SAFE SIDE: {}: {lines} of {} members measured to their \
                         centre lines, their size not counted, so the real distances can be \
                         smaller; give their sections a profile",
                        st.id,
                        members.count()
                    ));
                }
                checked.push((st.id.as_str(), prepared));
            }
        }
    }
    // Each structure's box of its members, for the reach's note.
    let boxes: Vec<Aabb> = checked
        .iter()
        .map(|(_, members)| {
            let mut b = Aabb::empty();
            for m in members {
                b.add(m.bounds.lo);
                b.add(m.bounds.hi);
            }
            b
        })
        .collect();
    // A reach shorter than a structure's members from a clamp: the
    // farthest and the required distance per rule and structure.
    // (By structure, in the line's order, and rule.)
    let mut short_reach: BTreeMap<(usize, usize), (f64, f64)> = BTreeMap::new();
    // The strings with volumes by structure and label.
    let by_string = fit_index(fits);
    if rules.iter().any(|r| r.shapes) && fits.is_empty() {
        report.notes.push(
            "no string carries volumes (shapes of its insulator assembly or its own): none checked"
                .into(),
        );
    }
    // The jumpers that can rest in two shapes without wind: measured in
    // both, and measured in the wind from one of them only.
    let mut two_shapes: BTreeMap<String, TwoShapes> = BTreeMap::new();
    let mut unseen: BTreeMap<String, f64> = BTreeMap::new();
    // What each case holds at each structure, found once (2026-12-29: every
    // structure went through every section).
    let index = LineIndex::of(line);
    // (Those of each other set: its version of the strings.)
    let again_fits: Vec<FitIndex> = (sets.into_iter())
        .flat_map(Sets::again)
        .map(|(_, fits)| fit_index(fits))
        .collect();
    let drawn_jumpers = sets.map(|s| s.drawn_jumpers(line)).unwrap_or_default();
    let of_cases: Vec<AtStructures> = solved
        .iter()
        .map(|c| AtStructures::of(line, &index, c, &by_string, &again_fits, &drawn_jumpers))
        .collect();
    let on_bodies: HashSet<&str> = checked.iter().map(|(id, _)| *id).collect();
    if let Some(sets) = sets {
        let of = (line.sections.iter())
            .filter(|s| kv_of(&s.id).is_some())
            .filter(|s| (s.points.iter()).any(|p| on_bodies.contains(p.structure.as_str())))
            .map(|s| s.id.as_str());
        report.notes.extend(sets.notes(line, of.collect()));
    }
    (report.notes).extend(crate::internal_sets::several_bodies_note(line, &on_bodies));
    let mut run = budget.start();
    for (k, rule) in rules.iter().enumerate() {
        if let Some(e) = rule.problem() {
            report.notes.push(crate::not_checked::note(
                "",
                crate::not_checked::Why::Other(e),
            ));
            continue;
        }
        // The parts the rule takes: of its voltages (in `pieces_at`) and
        // of systems of its insulation level, when it has that condition.
        let taken = |section: &str| -> Option<f64> {
            kv_of(section).filter(|_| {
                levels
                    .get(section)
                    .is_some_and(|l| rule.takes_insulation(*l))
            })
        };
        let mut any = false;
        let mut no_distance: BTreeSet<String> = BTreeSet::new();
        for (case, there) in solved.iter().zip(&of_cases) {
            if !rule.applies(case.name) {
                continue;
            }
            any = true;
            for (c, (structure, members)) in checked.iter().enumerate() {
                run.step()
                    .map_err(|e| format!("internal clearances: {e}"))?;
                let (pieces, grounded) =
                    pieces_at(line, structure, case, there, rule, filter, &taken);
                // Of a part in several states the row of the worst.
                let mut row_of: BTreeMap<Part, usize> = BTreeMap::new();
                // The structure's highest point (its members, its grounded
                // shapes): with each part's own, the height of the rule's
                // altitude term — never below what is measured.
                let structure_top = members
                    .iter()
                    .map(|m| m.bounds.hi[2])
                    .chain(grounded.iter().map(|g| g.bounds.hi[2]))
                    .fold(f64::NEG_INFINITY, f64::max);
                for piece in pieces {
                    let height = piece
                        .wires
                        .iter()
                        .chain(&piece.other)
                        .flatten()
                        .map(|p| p[2])
                        .chain(piece.solids.iter().map(|c| aabb(c).hi[2]))
                        .fold(structure_top, f64::max);
                    let required = match rule.required(piece.kv, case.wind, height) {
                        Ok(d) => d,
                        Err(e) => {
                            no_distance.insert(e);
                            continue;
                        }
                    };
                    if let Some(clamp) = piece.clamp
                        && let Some(far) =
                            reach_short(members, &boxes[c], clamp, required, rule.reach)
                    {
                        let x = short_reach.entry((c, k)).or_insert((far, required));
                        if x.0 + x.1 < far + required {
                            *x = (far, required);
                        }
                    }
                    let grounded: Vec<&Grounded> = (grounded.iter())
                        .filter(|g| piece.state.beside(&g.state))
                        .collect();
                    let to_wires = |wires: &[Vec<P3>]| {
                        let mut best = nearest(wires, members)
                            .map(|(d, a, b, m)| (d, a, b, Target::Member(m)));
                        if let Some((d, a, b, t)) = nearest_grounded(wires, &grounded) {
                            keep(&mut best, d, a, b, t);
                        }
                        best
                    };
                    let found = if piece.solids.is_empty() {
                        to_wires(&piece.wires)
                    } else {
                        nearest_solid(&piece.solids, members, &grounded)
                    };
                    let Some(mut found) = found else {
                        continue;
                    };
                    let mut part = piece.part;
                    // A jumper with a second stable shape in still air: the
                    // nearer of the two, both said.
                    if let (Part::Jumper(id), Some(other)) = (&part, to_wires(&piece.other)) {
                        let both = TwoShapes {
                            structure,
                            case: case.name,
                            taken: found.0 - piece.allowance,
                            other: other.0 - piece.allowance,
                        };
                        match two_shapes.get_mut(id) {
                            Some(x) if x.nearer() <= both.nearer() => {}
                            Some(x) => *x = both,
                            None => {
                                two_shapes.insert(id.clone(), both);
                            }
                        }
                        if other.0 < found.0 {
                            found = other;
                            part = Part::JumperOther(id.clone());
                        }
                    }
                    if let (Part::Jumper(id), Some(apart)) = (&part, piece.unseen) {
                        let x = unseen.entry(id.clone()).or_insert(0.0);
                        *x = x.max(apart);
                    }
                    let (d, at, on, target) = found;
                    let fitting = match target {
                        Target::Member(_) => None,
                        Target::Shape(g) => Some(&grounded[g].state),
                    };
                    let under = sets.and_then(|s| s.under(&piece.state, fitting));
                    let (member, equipment, shape, to_surface) = match target {
                        Target::Member(m) => {
                            let (m, equipment) = (members[m].member, members[m].equipment);
                            (m.id.clone(), equipment, None, !m.solid.is_empty())
                        }
                        Target::Shape(g) => (None, false, Some(grounded[g].name.clone()), true),
                    };
                    let row = InternalRow {
                        rule: k,
                        case: case.name.to_owned(),
                        structure: (*structure).to_owned(),
                        part,
                        member,
                        equipment,
                        grounded: shape,
                        distance: d - piece.allowance,
                        required,
                        to_surface,
                        at,
                        on_member: on,
                        under,
                    };
                    if sets.is_none() {
                        report.rows.push(row);
                        continue;
                    }
                    let of_part = match &row.part {
                        Part::JumperOther(id) => Part::Jumper(id.clone()),
                        other => other.clone(),
                    };
                    match row_of.get(&of_part).map(|&n| &mut report.rows[n]) {
                        Some(kept) => {
                            if row.distance - row.required < kept.distance - kept.required {
                                *kept = row;
                            }
                        }
                        None => {
                            row_of.insert(of_part, report.rows.len());
                            report.rows.push(row);
                        }
                    }
                }
            }
        }
        if !any {
            report.notes.push(crate::not_checked::note(
                &rule.name,
                crate::not_checked::Why::NoCase(rule.cases.clone()),
            ));
        }
        for e in no_distance {
            report.notes.push(format!(
                "{}: rule \"{}\": {e}; the parts of that voltage can be nearer to the \
                 structure than required: give the rule's distance for it",
                crate::not_checked::MARK,
                rule.name
            ));
        }
    }
    // The reach shorter than the members from a clamp (decided
    // 2026-12-06): per structure, in the line's order, and rule.
    for ((c, k), (far, required)) in short_reach {
        report.notes.push(reach_note(
            checked[c].0,
            &checked[c].1,
            far,
            required,
            &rules[k],
        ));
    }
    // The suspension strings the wire lifts (2026-12-17), one note.
    report.notes.extend(ohl_line::solve::lifted_notes(
        solved
            .iter()
            .filter(|c| rules.iter().any(|r| r.applies(c.name)))
            .map(|c| (c.name, c.sections)),
    ));
    report.notes.extend(two_shapes_note(&two_shapes));
    report.notes.extend(unseen_note(&unseen));
    // Strings without volumes: their live end a point, their fittings'
    // size not counted — said per structure, not on the safe side
    // (2026-11-08).
    if !rules.is_empty() {
        let mut bare: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for there in &of_cases {
            for (structure, _) in &checked {
                for held in there.points.get(structure).into_iter().flatten() {
                    for st in held.shape.strings.get(held.p).into_iter().flatten() {
                        if !held.fits.contains_key(&(*structure, st.label.as_str())) {
                            bare.entry(structure).or_default().insert(st.label.as_str());
                        }
                    }
                }
            }
        }
        for (structure, labels) in bare {
            let mut first: Vec<&str> = labels.iter().copied().take(10).collect();
            if labels.len() > 10 {
                first.push("…");
            }
            report.notes.push(format!(
                "NOT ON THE SAFE SIDE: {structure}: {} string(s) without volumes — their \
                 fittings' size (clamps, horns, yokes) not counted, the conductor measured \
                 from its clamp, so the real distances can be smaller; give their insulator \
                 assemblies shapes: {}",
                labels.len(),
                first.join(", ")
            ));
        }
    }
    report.rows.sort_by(|a, b| {
        (a.distance - a.required)
            .total_cmp(&(b.distance - b.required))
            .then_with(|| (&a.structure, &a.case, &a.part).cmp(&(&b.structure, &b.case, &b.part)))
    });
    Ok(report)
}

/// The strings `fits` by structure and label.
fn fit_index(fits: &[StringFit]) -> FitIndex<'_> {
    fits.iter()
        .map(|f| ((f.structure.as_str(), f.label.as_str()), f))
        .collect()
}

/// A section's point at a structure, in one of its states.
struct Held<'a> {
    /// The section as solved there.
    shape: &'a SectionShape,
    /// Its definition.
    section: &'a Section,
    /// The point's place in it.
    p: usize,
    /// The strings with volumes as they are in the state.
    fits: &'a FitIndex<'a>,
    /// Which solve it is of: 0 the one drawn, then the other sets'.
    solve: usize,
    state: State,
}

/// A jumper at a structure, in one of its states.
struct HeldJumper<'a> {
    shape: &'a JumperShape,
    jumper: &'a Jumper,
    /// The section it hangs on.
    section: &'a Section,
    state: State,
}

/// What a solved case holds at each structure, in the case's order.
struct AtStructures<'a> {
    /// The points of the sections there.
    points: HashMap<&'a str, Vec<Held<'a>>>,
    /// The jumpers with an end there.
    jumpers: HashMap<&'a str, Vec<HeldJumper<'a>>>,
}

impl<'a> AtStructures<'a> {
    /// One pass over the sections and the jumpers of `case`: as drawn (the
    /// strings' volumes `fits`), then in their other states (`again`, per set).
    fn of(
        line: &'a Line,
        index: &LineIndex,
        case: &SolvedCase<'a>,
        fits: &'a FitIndex<'a>,
        again: &'a [FitIndex<'a>],
        drawn_jumpers: &HashMap<String, State>,
    ) -> Self {
        let mut points: HashMap<&str, Vec<Held>> = HashMap::new();
        let mut add = |shape: &'a SectionShape, fits, solve, set: Option<usize>, shared| {
            let Some(section) = index.section(line, &shape.section) else {
                return;
            };
            for (p, sp) in section.points.iter().enumerate() {
                let there = points.entry(sp.structure.as_str()).or_default();
                there.push(Held {
                    shape,
                    section,
                    p,
                    fits,
                    solve,
                    state: State {
                        sections: (set.iter().map(|i| (section.id.clone(), *i))).collect(),
                        jumper: None,
                        shared,
                    },
                });
            }
        };
        let sets = case.sets;
        for shape in case.sections {
            let set = sets.map(|s| s.of.drawn(&shape.section));
            add(shape, fits, 0, set, false);
        }
        if let Some(sets) = sets {
            let solves = sets.of.again().zip(&sets.sections).zip(again);
            for (n, (((a, _), shapes), fits)) in solves.enumerate() {
                for shape in shapes {
                    let shared = a.only_shared(&shape.section);
                    add(shape, fits, n + 1, Some(a.set.set), shared);
                }
            }
        }
        let mut jumpers: HashMap<&str, Vec<HeldJumper>> = HashMap::new();
        let mut add = |shape: &'a JumperShape, state: State| {
            let Some(jumper) = index.jumper(line, &shape.jumper) else {
                return;
            };
            let Some(section) = index.jumper_section(line, jumper) else {
                return;
            };
            let (from, to) = (jumper.from.structure(), jumper.to.structure());
            for at in from.into_iter().chain(to.filter(|_| to != from)) {
                jumpers.entry(at).or_default().push(HeldJumper {
                    shape,
                    jumper,
                    section,
                    state: state.clone(),
                });
            }
        };
        for shape in case.jumpers {
            let state = drawn_jumpers.get(&shape.jumper);
            add(shape, state.cloned().unwrap_or_default());
        }
        for way in sets.iter().flat_map(|s| &s.jumpers) {
            if let Ok(shape) = &way.solved {
                let state = State {
                    sections: way.sections.clone(),
                    jumper: Some(way.own),
                    shared: false,
                };
                add(shape, state);
            }
        }
        Self { points, jumpers }
    }
}

/// The parts at `structure` in `case` that `rule` checks and `filter`
/// takes, and the grounded shapes there (of every string at the
/// structure, whatever its section's voltage).
fn pieces_at(
    line: &Line,
    structure: &str,
    case: &SolvedCase,
    there: &AtStructures,
    rule: &InternalRule,
    filter: &ohl_weather::CaseFilter,
    kv_of: &dyn Fn(&str) -> Option<f64>,
) -> (Vec<Piece>, Vec<Grounded>) {
    use ohl_structures::ElectricalState;
    let mut out = Vec::new();
    let mut grounded = Vec::new();
    let mut labels: BTreeSet<(usize, String)> = BTreeSet::new();
    let mut shaped: BTreeSet<(usize, String)> = BTreeSet::new();
    for held in there.points.get(structure).into_iter().flatten() {
        let (shape, section, p, fits) = (held.shape, held.section, held.p, held.fits);
        // Electrified sections of the rule's voltages that the overrides
        // take.
        let kv = kv_of(&section.id)
            .filter(|kv| rule.takes_voltage(*kv))
            .filter(|_| filter.takes(Some(structure), Some(&section.id), case.name));
        // The shapes on its strings here: the grounded ones targets
        // for every part, the electrified ones parts of the section.
        for st in shape.strings.get(p).into_iter().flatten() {
            let Some(fit) = fits
                .get(&(structure, st.label.as_str()))
                .filter(|_| rule.shapes)
            else {
                continue;
            };
            // A string shared by two sections (a TAK's): once.
            if !shaped.insert((held.solve, st.label.clone())) {
                continue;
            }
            for placed in placed_shapes(fit, st, shape, p) {
                match (placed.state, kv) {
                    (ElectricalState::Grounded, _) => grounded.push(Grounded {
                        name: format!(
                            "string {}",
                            shape_text(&st.label, &placed.name, placed.copy)
                        ),
                        bounds: aabb(&placed.convex),
                        convex: placed.convex,
                        state: held.state.clone(),
                    }),
                    (ElectricalState::Electrified, Some(kv)) => out.push(Piece {
                        part: Part::Shape {
                            label: st.label.clone(),
                            shape: placed.name.clone(),
                            copy: placed.copy,
                        },
                        kv,
                        wires: Vec::new(),
                        other: Vec::new(),
                        solids: vec![placed.convex],
                        allowance: 0.0,
                        clamp: None,
                        unseen: None,
                        state: held.state.clone(),
                    }),
                    _ => {}
                }
            }
        }
        let Some(kv) = kv else {
            continue;
        };
        if rule.conductors && !held.state.shared {
            // The span ending here (back) and the one starting here.
            let near = [
                (p.checked_sub(1), false),
                ((p + 1 < section.points.len()).then_some(p), true),
            ];
            for (span, from_start) in near {
                let Some(span) = span else { continue };
                let Some(s) = shape.spans.get(span) else {
                    continue;
                };
                let piece = near_end(&s.points, rule.reach, from_start);
                if piece.is_empty() {
                    continue;
                }
                out.push(Piece {
                    part: Part::Conductor {
                        section: section.id.clone(),
                        span,
                    },
                    kv,
                    wires: section.subconductor_polylines(&piece),
                    other: Vec::new(),
                    solids: Vec::new(),
                    allowance: s.surface_radius + s.polyline_error,
                    clamp: if from_start {
                        piece.first().copied()
                    } else {
                        piece.last().copied()
                    },
                    unseen: None,
                    state: held.state.clone(),
                });
            }
        }
        if rule.string_ends {
            for st in shape.strings.get(p).into_iter().flatten() {
                // Only a string with an electrified volume (decided
                // 2026-10-27): without one its wire point is the
                // conductor's clamp, measured with the conductor (to
                // its surface, nearer than the bare point).
                let electrified = fits.get(&(structure, st.label.as_str())).is_some_and(|f| {
                    f.volumes
                        .shapes
                        .iter()
                        .any(|x| x.state == ElectricalState::Electrified)
                });
                // A string shared by two sections (a TAK's): once.
                if electrified && labels.insert((held.solve, st.label.clone())) {
                    out.push(Piece {
                        part: Part::StringEnd {
                            label: st.label.clone(),
                        },
                        kv,
                        wires: vec![vec![st.bottom]],
                        other: Vec::new(),
                        solids: Vec::new(),
                        allowance: 0.0,
                        clamp: None,
                        unseen: None,
                        state: held.state.clone(),
                    });
                }
            }
        }
    }
    if rule.jumpers {
        for held in there.jumpers.get(structure).into_iter().flatten() {
            let (js, j, section) = (held.shape, held.jumper, held.section);
            let Some(kv) = kv_of(&section.id).filter(|kv| rule.takes_voltage(*kv)) else {
                continue;
            };
            if !filter.takes(Some(structure), Some(&section.id), case.name) {
                continue;
            }
            out.push(Piece {
                part: Part::Jumper(j.id.clone()),
                kv,
                wires: line.jumper_bundle(j).polylines(&js.points),
                other: js
                    .other_still
                    .as_ref()
                    .map(|q| line.jumper_bundle(j).polylines(q))
                    .unwrap_or_default(),
                solids: Vec::new(),
                allowance: js.surface_radius + js.polyline_error,
                clamp: None,
                unseen: js.still_apart.filter(|_| js.other_still.is_none()),
                state: held.state.clone(),
            });
        }
    }
    (out, grounded)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::rules::{PresetCheck, RuleSet};
    use ohl_core::budget::Budget;
    use ohl_core::units::Temperature;
    use ohl_weather::WeatherCase;

    fn example() -> (Line, ohl_cables::Library) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        (
            Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap(),
            ohl_cables::Library::load(&root.join("libraries/cables")).unwrap(),
        )
    }

    /// The case "still" (no wind) of `shapes` and `jumpers`.
    fn still_case<'a>(shapes: &'a [SectionShape], jumpers: &'a [JumperShape]) -> SolvedCase<'a> {
        SolvedCase {
            name: "still",
            wind: false,
            sections: shapes,
            jumpers,
            sets: None,
        }
    }

    fn solve(line: &Line, library: &ohl_cables::Library, case: &WeatherCase) -> Vec<SectionShape> {
        ohl_line::solve::solve_line(line, library, case)
            .into_iter()
            .map(Result::unwrap)
            .collect()
    }

    /// A box member (a solid of 12 triangles) from `lo` to `hi`.
    fn solid_box(lo: P3, hi: P3) -> Vec<[[f64; 3]; 3]> {
        let c = |i: usize| {
            [
                if i & 1 == 0 { lo[0] } else { hi[0] },
                if i & 2 == 0 { lo[1] } else { hi[1] },
                if i & 4 == 0 { lo[2] } else { hi[2] },
            ]
        };
        let faces = [
            [0, 1, 3, 2],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 3, 7, 5],
        ];
        faces
            .iter()
            .flat_map(|f| [[c(f[0]), c(f[1]), c(f[2])], [c(f[0]), c(f[2]), c(f[3])]])
            .collect()
    }

    /// A vertical member and a wire passing 3 m from it; a box member and
    /// a wire 2 m from its face: the exact distances, to the line and to
    /// the surface.
    #[test]
    fn nearest_on_a_synthetic_body() {
        let body = StructureBody {
            structure: "T".into(),
            equipment: Vec::new(),
            members: vec![
                BodyMember {
                    id: Some("leg".into()),
                    line: vec![[0.0, 0.0, 0.0], [0.0, 0.0, 30.0]],
                    solid: Vec::new(),
                },
                BodyMember {
                    id: Some("box".into()),
                    line: vec![[10.0, -0.5, 19.5], [10.0, 0.5, 20.5]],
                    solid: solid_box([9.5, -0.5, 19.5], [10.5, 0.5, 20.5]),
                },
            ],
        };
        let prepared = prepare(&body);
        // Horizontal wire across y at x = 3, z = 15: 3 m from the leg.
        let wire = vec![vec![
            [3.0, -10.0, 15.0],
            [3.0, 0.0, 15.0],
            [3.0, 10.0, 15.0],
        ]];
        let (d, at, on, k) = nearest(&wire, &prepared).unwrap();
        assert!((d - 3.0).abs() < 1e-12, "{d}");
        assert_eq!(k, 0);
        assert!((at[0] - 3.0).abs() < 1e-12 && at[1].abs() < 1e-12);
        assert!((on[2] - 15.0).abs() < 1e-12);
        // A wire along y at x = 10, z = 22.5: 2 m above the box's top
        // face (its centre line 2.5 m below: the surface is nearer).
        let wire = vec![vec![[10.0, -5.0, 22.5], [10.0, 5.0, 22.5]]];
        let (d, _, on, k) = nearest(&wire, &prepared).unwrap();
        assert_eq!(k, 1);
        assert!((d - 2.0).abs() < 1e-12, "{d}");
        assert!((on[2] - 20.5).abs() < 1e-12);
        // Through the box: 0.
        let wire = vec![vec![[8.0, 0.0, 20.0], [12.0, 0.0, 20.0]]];
        assert!(nearest(&wire, &prepared).unwrap().0 < 1e-12);
        // A point inside the box, and a wire ending in it: 0.
        assert!(nearest(&[vec![[10.0, 0.1, 20.2]]], &prepared).unwrap().0 < 1e-12);
        let wire = vec![vec![[10.1, 0.0, 20.0], [10.2, 0.0, 30.0]]];
        assert!(nearest(&wire, &prepared).unwrap().0 < 1e-12);
        // A point (a string end) beside the box's side, 1.5 m off.
        let (d, _, _, _) = nearest(&[vec![[12.0, 0.0, 20.0]]], &prepared).unwrap();
        assert!((d - 1.5).abs() < 1e-12, "{d}");
        // The reach: 20 m in plan from the clamp, in the wire's order.
        let pts: Vec<P3> = (0..=10).map(|i| [i as f64 * 5.0, 0.0, 0.0]).collect();
        let a = near_end(&pts, 12.0, true);
        assert_eq!(a.last().unwrap(), &[12.0, 0.0, 0.0]);
        let b = near_end(&pts, 12.0, false);
        assert_eq!(b.first().unwrap(), &[38.0, 0.0, 0.0]);
        assert_eq!(b.last().unwrap(), &[50.0, 0.0, 0.0]);
    }

    /// The insulation condition of a rule (decided 2026-11-11): a rule
    /// with `insulation = "low"` / `"high"` takes only the parts of the
    /// systems of that level (a system that gives none is high); a rule
    /// without it takes every part, as before. Every rule that takes a
    /// part gives its row, as before (no precedence among them). A
    /// circuit that only rules of the other level would take is not
    /// skipped silently. The file keeps the condition, at version 2.
    #[test]
    fn a_rule_by_the_systems_insulation_level() {
        use ohl_line::electrical::InsulationLevel;
        let (mut line, library) = example();
        let still = WeatherCase::still("still", Temperature::from_celsius(10.0));
        let shapes = solve(&line, &library, &still);
        // A member 2 m beside every string's wire point of the first
        // structure holding strings (INVENTED geometry).
        let sid = line
            .sections
            .iter()
            .zip(&shapes)
            .flat_map(|(s, sh)| s.points.iter().zip(&sh.strings))
            .find(|(_, st)| !st.is_empty())
            .map(|(p, _)| p.structure.clone())
            .unwrap();
        let members: Vec<BodyMember> = line
            .sections
            .iter()
            .zip(&shapes)
            .flat_map(|(s, sh)| s.points.iter().zip(&sh.strings))
            .filter(|(p, _)| p.structure == sid)
            .flat_map(|(_, st)| st.iter().map(|x| x.bottom))
            .enumerate()
            .map(|(k, b)| BodyMember {
                id: Some(format!("m{k}")),
                line: vec![
                    [b[0] + 2.0, b[1], b[2] - 5.0],
                    [b[0] + 2.0, b[1], b[2] + 5.0],
                ],
                solid: Vec::new(),
            })
            .collect();
        let bodies = vec![StructureBody {
            structure: sid.clone(),
            equipment: Vec::new(),
            members,
        }];
        let jumpers: Vec<JumperShape> = Vec::new();
        let run = |line: &Line, rules: &[InternalRule]| {
            check(
                line,
                &[still_case(&shapes, &jumpers)],
                &bodies,
                &[],
                rules,
                &Default::default(),
                &Budget::new().max_iterations(1000),
            )
            .unwrap()
        };
        let rule = |name: &str, d: f64, insulation| InternalRule {
            distance: Requirement::Fixed(d),
            insulation,
            ..InternalRule::blank(name)
        };
        let any = [rule("any", 1.0, None)];
        let both = [
            rule("row", 1.0, Some(InsulationLevel::Low)),
            rule("row", 3.0, Some(InsulationLevel::High)),
        ];
        let unchecked = |r: &InternalReport| -> Vec<String> {
            r.notes
                .iter()
                .filter(|n| {
                    n.starts_with("NOT CHECKED, NOT ON THE SAFE SIDE: no internal rule for ")
                })
                .cloned()
                .collect()
        };
        // The section of a row's part.
        let section_of = |row: &InternalRow| match &row.part {
            Part::Conductor { section, .. } => section.clone(),
            other => panic!("{other:?}"),
        };
        // No system gives a level: every one is high — the high row for
        // every part, the low row for none; the parts those of a rule
        // without the condition.
        assert!(line.systems.iter().all(|s| s.insulation_level.is_none()));
        let plain = run(&line, &any);
        assert!(!plain.rows.is_empty());
        let r = run(&line, &both);
        assert_eq!(r.rows.len(), plain.rows.len());
        assert!(r.rows.iter().all(|x| x.rule == 1 && x.required == 3.0));
        assert!(unchecked(&r).is_empty() && unchecked(&plain).is_empty());
        for (a, b) in r.rows.iter().zip(&plain.rows) {
            assert_eq!((a.distance, &a.part), (b.distance, &b.part));
        }
        // The first system low: its sections' parts by the low row, the
        // others' by the high row; none twice, none left out.
        let low_system = line.systems[0].id.clone();
        line.systems[0].insulation_level = Some(InsulationLevel::Low);
        let low_sections: Vec<String> = line
            .sections
            .iter()
            .filter(|s| s.system.as_deref() == Some(low_system.as_str()))
            .map(|s| s.id.clone())
            .collect();
        let r = run(&line, &both);
        assert_eq!(r.rows.len(), plain.rows.len());
        let mut by_level = [0usize; 2];
        for x in &r.rows {
            let low = low_sections.contains(&section_of(x));
            assert_eq!(x.rule, usize::from(!low), "{:?}", x.part);
            assert_eq!(x.required, if low { 1.0 } else { 3.0 });
            by_level[x.rule] += 1;
        }
        assert!(
            by_level[0] > 0,
            "the example's first system has wires at {sid}"
        );
        assert!(unchecked(&r).is_empty());
        // A rule without the condition beside them: it takes every part
        // too (each matching rule gives its row, as before).
        let three = [both[0].clone(), both[1].clone(), any[0].clone()];
        let r3 = run(&line, &three);
        assert_eq!(r3.rows.len(), 2 * plain.rows.len());
        assert_eq!(
            r3.rows.iter().filter(|x| x.rule == 2).count(),
            plain.rows.len()
        );
        // Only the low row given: the circuits of the high systems are not
        // checked, and said — once per circuit; the low system's are.
        let only_low = [both[0].clone()];
        let r = run(&line, &only_low);
        assert_eq!(r.rows.len(), by_level[0]);
        let said = unchecked(&r);
        let high_circuits: BTreeSet<String> = line
            .sections
            .iter()
            .filter(|s| s.system.as_deref().is_some_and(|id| id != low_system))
            .map(|s| {
                if s.circuit_name.is_empty() {
                    format!("section {}", s.id)
                } else {
                    s.circuit_name.clone()
                }
            })
            .collect();
        assert_eq!(said.len(), high_circuits.len(), "{said:?}");
        for c in &high_circuits {
            assert!(
                said.iter().any(|n| n.starts_with(&format!(
                    "NOT CHECKED, NOT ON THE SAFE SIDE: no internal rule for {c} (insulation high)"
                ))),
                "{c}: {said:?}"
            );
        }
        // A rule for another voltage only: no part of any circuit is
        // checked, and each is said (2026-12-24: before, nothing was).
        let elsewhere = [InternalRule {
            voltages: vec![12.5],
            ..rule("other voltage", 1.0, None)
        }];
        let none = run(&line, &elsewhere);
        assert!(none.rows.is_empty());
        let elsewhere = none.notes.iter().filter(|n| {
            n.starts_with("NOT CHECKED, NOT ON THE SAFE SIDE: no internal rule takes the ")
        });
        assert!(elsewhere.count() >= high_circuits.len(), "{:?}", none.notes);
        // The structures rigid in the solve: said once, whatever the rules;
        // with the level the line asks for.
        let count = |notes: &[String]| {
            let rigid = notes.iter().filter(|n| n.contains("structures rigid"));
            rigid.count()
        };
        assert_eq!((count(&none.notes), count(&r.notes)), (1, 1));
        let mut asks = line.clone();
        assert!(
            !crate::solve_notes::rigid_in(&asks, Own::StructureBody).contains("the line asks for")
        );
        asks.solver.structures = ohl_line::StructuresInSolve::Linear;
        assert!(
            crate::solve_notes::rigid_in(&asks, Own::StructureBody)
                .contains("(calculation level 3)")
        );
        // Earthed wires have no system: not parts, not named.
        assert!(line.sections.iter().any(|s| s.system.is_none()));
        assert!(!said.iter().any(|n| n.contains("insulation low")));
        // The results name the row applied.
        assert_eq!(both[0].label(), "row (insulation low)");
        assert_eq!(any[0].label(), "any");
        assert!(both[1].describe_parts().ends_with("insulation high only"));
        assert!(r.csv(&only_low).contains("\nrow (insulation low),still,"));
        // The rule file: the key optional, version 2 only with it, read
        // back the same; another value refused.
        let set = |rules: &[InternalRule]| RuleSet {
            internal_rules: rules.to_vec(),
            ..RuleSet::ground(7.0)
        };
        let with = set(&both);
        assert_eq!(with.written_version(), 2);
        let text = with.to_toml();
        assert!(
            text.contains("insulation = \"low\"\n") && text.contains("insulation = \"high\"\n")
        );
        assert_eq!(RuleSet::parse(&text).unwrap(), with);
        let without = set(&any);
        assert_eq!(without.written_version(), 1);
        let text = without.to_toml();
        assert!(!text.contains("insulation"));
        let back = RuleSet::parse(&text).unwrap();
        assert_eq!(back.internal_rules[0].insulation, None);
        assert_eq!(back, without);
        let e = RuleSet::parse(
            "[[internal_rule]]\nname = \"x\"\ndistance = 1.0\ninsulation = \"medium\"\n",
        )
        .unwrap_err();
        assert!(e.contains("use low or high"), "{e}");
    }

    /// A body around the example line's first structure with a body: the
    /// structure's own position, a vertical member 2 m beside each wire
    /// point there (INVENTED geometry): every part found, the string ends
    /// 2 m off (no radius), the conductors at most that less their
    /// radius; the other structures listed as level 1; the overrides take
    /// a structure out of a case; a required distance by voltage.
    #[test]
    fn the_example_line() {
        let (line, library) = example();
        let still = WeatherCase::still("still", Temperature::from_celsius(10.0));
        let shapes = solve(&line, &library, &still);
        // The first structure holding strings, and every string's wire
        // point there (of every section).
        let (sid, _): (String, Vec<P3>) = line
            .sections
            .iter()
            .zip(&shapes)
            .flat_map(|(s, sh)| {
                s.points
                    .iter()
                    .zip(&sh.strings)
                    .map(|(p, st)| (p.structure.clone(), st.iter().map(|x| x.bottom).collect()))
            })
            .find(|(_, b): &(String, Vec<P3>)| !b.is_empty())
            .unwrap();
        let bottoms: Vec<P3> = line
            .sections
            .iter()
            .zip(&shapes)
            .flat_map(|(s, sh)| s.points.iter().zip(&sh.strings))
            .filter(|(p, _)| p.structure == sid)
            .flat_map(|(_, st)| st.iter().map(|x| x.bottom))
            .collect();
        let members: Vec<BodyMember> = bottoms
            .iter()
            .enumerate()
            .map(|(k, b)| BodyMember {
                id: Some(format!("m{k}")),
                line: vec![
                    [b[0] + 2.0, b[1], b[2] - 5.0],
                    [b[0] + 2.0, b[1], b[2] + 5.0],
                ],
                solid: Vec::new(),
            })
            .collect();
        let bodies = vec![StructureBody {
            structure: sid.clone(),
            equipment: Vec::new(),
            members,
        }];
        let rules = vec![InternalRule {
            distance: Requirement::Fixed(1.0),
            ..InternalRule::blank("invented 1 m")
        }];
        let jumpers: Vec<JumperShape> = Vec::new();
        let r = check(
            &line,
            &[still_case(&shapes, &jumpers)],
            &bodies,
            &[],
            &rules,
            &Default::default(),
            &Budget::new().max_iterations(1000),
        )
        .unwrap();
        assert!(r.rows.iter().all(|x| x.structure == sid));
        // No volumes on the strings: their ends are left to the
        // conductors (decided 2026-10-27).
        assert!(
            !r.rows
                .iter()
                .any(|x| matches!(x.part, Part::StringEnd { .. }))
        );
        let wires: Vec<&InternalRow> = r
            .rows
            .iter()
            .filter(|x| matches!(x.part, Part::Conductor { .. }))
            .collect();
        assert!(!wires.is_empty());
        assert!(wires.iter().all(|x| x.distance < 2.0));
        // The worst first; centre lines said.
        assert!(
            r.rows
                .windows(2)
                .all(|w| w[0].distance - w[0].required <= w[1].distance - w[1].required)
        );
        assert!(r.notes.iter().any(|n| n.starts_with(&format!(
            "NOT ON THE SAFE SIDE: {sid}: {0} of {0} members measured to their centre lines, \
             their size not counted, so the real distances can be smaller; give their sections \
             a profile",
            bodies[0].members.len()
        ))));
        // Its strings without volumes said, not on the safe side.
        assert!(
            r.notes
                .iter()
                .any(|n| n.starts_with(&format!("NOT ON THE SAFE SIDE: {sid}: "))
                    && n.contains("string(s) without volumes")),
            "{:?}",
            r.notes
        );
        // Every other structure: level 1.
        assert_eq!(r.not_checked.len(), line.structures.len() - 1);
        assert!(
            r.not_checked
                .iter()
                .all(|(s, why)| *s != sid && why.contains("level 1"))
        );
        assert!(r.csv(&rules).starts_with("rule,case,structure,part"));
        // The structure override: the structure in a group without the
        // case: nothing checked there.
        let groups = vec![ohl_weather::CaseGroup {
            name: "g".into(),
            description: String::new(),
            cases: vec!["other".into()],
            ..Default::default()
        }];
        let names = vec!["g".to_owned()];
        let filter = ohl_weather::CaseFilter {
            structures: Some(ohl_weather::OwnCases::new(
                [(sid.as_str(), names.as_slice())],
                &groups,
            )),
            sections: None,
        };
        let none = check(
            &line,
            &[still_case(&shapes, &jumpers)],
            &bodies,
            &[],
            &rules,
            &filter,
            &Budget::new(),
        )
        .unwrap();
        assert!(none.rows.is_empty());
        // A rule of other voltages: nothing; one by voltage below the
        // line's: noted, not checked.
        let other = InternalRule {
            voltages: vec![1.0],
            ..rules[0].clone()
        };
        let low = InternalRule {
            distance: Requirement::ByVoltage(vec![(0.5, 1.0)]),
            ..rules[0].clone()
        };
        let r = check(
            &line,
            &[still_case(&shapes, &jumpers)],
            &bodies,
            &[],
            &[other, low],
            &Default::default(),
            &Budget::new(),
        )
        .unwrap();
        assert!(r.rows.is_empty());
        assert!(
            r.notes.iter().any(|n| n.contains("no required clearance")),
            "{:?}",
            r.notes
        );
        // The exit clause: a budget of no step stops it.
        let e = check(
            &line,
            &[still_case(&shapes, &jumpers)],
            &bodies,
            &[],
            &rules,
            &Default::default(),
            &Budget::new().max_iterations(0),
        )
        .unwrap_err();
        assert!(e.contains("internal clearances"), "{e}");
    }

    /// The example line's jumper (at T3) solved in `case`, and solved as the
    /// desktop application keeps it.
    fn solve_jumper(
        line: &Line,
        library: &ohl_cables::Library,
        case: &WeatherCase,
        shapes: &[SectionShape],
    ) -> Vec<JumperShape> {
        let jumpers: Vec<JumperShape> =
            ohl_line::jumper::solve_jumpers(line, library, case, shapes)
                .into_iter()
                .map(Result::unwrap)
                .collect();
        let kept = ohl_line::incremental::SolvedLine::solve(line, library, case);
        assert_eq!(kept.jumper_shapes(line), jumpers);
        jumpers
    }

    /// T3 with one member, an upright post of 0.2 m square and 1 m high
    /// whose middle is `at`.
    fn post_at(at: P3) -> Vec<StructureBody> {
        let (lo, hi) = (
            [at[0] - 0.1, at[1] - 0.1, at[2] - 0.5],
            [at[0] + 0.1, at[1] + 0.1, at[2] + 0.5],
        );
        vec![StructureBody {
            structure: "T3".into(),
            equipment: Vec::new(),
            members: vec![BodyMember {
                id: Some("post".into()),
                line: vec![[at[0], at[1], lo[2]], [at[0], at[1], hi[2]]],
                solid: solid_box(lo, hi),
            }],
        }]
    }

    /// The jumpers alone of `case` checked against `bodies` (1 m).
    fn check_jumpers(
        line: &Line,
        case: &SolvedCase,
        bodies: &[StructureBody],
    ) -> (InternalReport, Vec<crate::internal_view::InternalView>) {
        let rules = [InternalRule {
            distance: Requirement::Fixed(1.0),
            conductors: false,
            string_ends: false,
            shapes: false,
            ..InternalRule::blank("invented 1 m")
        }];
        let r = check(
            line,
            &[*case],
            bodies,
            &[],
            &rules,
            &Default::default(),
            &Budget::new().max_iterations(100),
        )
        .unwrap();
        let views = crate::internal_view::views(&r, &[*case], bodies);
        (r, views)
    }

    /// An INVENTED stiff jumper that can rest in two shapes without wind,
    /// metres apart (2026-12-17): measured in both in still air, the nearer
    /// given and named, its view drawing it; in the wind in the one solved,
    /// said as not on the safe side.
    #[test]
    fn a_jumper_with_two_still_shapes_is_measured_in_both() {
        let (mut line, library) = example();
        let j = &mut line.jumpers[0];
        (j.sag, j.length) = (None, Some(18.0));
        j.bending_stiffness = Some(900.0);
        j.angle_from_deg = Some(-80.0);
        let id = j.id.clone();
        let still = WeatherCase::still("still", Temperature::from_celsius(10.0));
        let shapes = solve(&line, &library, &still);
        let jumpers = solve_jumper(&line, &library, &still, &shapes);
        let taken = &jumpers[0];
        let other = taken.other_still.as_ref().expect("two shapes");
        assert_eq!(taken.still_apart, taken.other_still_apart());
        assert!(taken.still_apart.is_some_and(|d| d > 5.0));
        // A post 1 m beyond the middle of the loop, seen from the other
        // loop's middle.
        let beyond = |of: &[P3], from: &[P3]| {
            let (m, f) = (of[of.len() / 2], from[from.len() / 2]);
            let out = [m[0] - f[0], m[1] - f[1]];
            let n = out[0].hypot(out[1]);
            [m[0] + out[0] / n, m[1] + out[1] / n, m[2]]
        };
        let by_hand = |points: &[P3], bodies: &[StructureBody]| {
            let wires = line.jumper_bundle(&line.jumpers[0]).polylines(points);
            nearest(&wires, &prepare(&bodies[0])).unwrap().0
                - taken.surface_radius
                - taken.polyline_error
        };
        let case = still_case(&shapes, &jumpers);
        let name = format!("jumper {id}, other shape");
        for (bodies, nearer_is_other) in [
            (post_at(beyond(other, &taken.points)), true),
            (post_at(beyond(&taken.points, other)), false),
        ] {
            let (r, views) = check_jumpers(&line, &case, &bodies);
            let (mine, its) = (by_hand(&taken.points, &bodies), by_hand(other, &bodies));
            assert_eq!(its < mine, nearer_is_other);
            assert_eq!(r.rows.len(), 1);
            let row = &r.rows[0];
            assert_eq!(row.distance, mine.min(its));
            assert!(row.distance < 1.0, "{}", row.distance);
            assert_eq!(row.part.to_string() == name, nearer_is_other, "{row:?}");
            let said: Vec<&String> = r
                .notes
                .iter()
                .filter(|n| n.contains("two shapes without wind"))
                .collect();
            assert_eq!(said.len(), 1, "{said:?}");
            assert!(
                said[0].starts_with("1 jumper(s) can rest in two shapes without wind: both")
                    && said[0].contains(&format!(
                        "{id} at T3 in \"still\": {mine:.2} m in the shape of lowest energy, \
                         {its:.2} m in its other shape"
                    )),
                "{said:?}"
            );
            // The view: the part's own wire passes its nearest point.
            assert_eq!(views.len(), 1);
            let own: Vec<P3> = views[0]
                .wires
                .iter()
                .filter(|(_, mine)| *mine)
                .flat_map(|(w, _)| w.clone())
                .collect();
            let nearest_drawn = own
                .windows(2)
                .map(|w| {
                    let (q, _) = crate::geometry::closest_on_segment(row.at, w[0], w[1]);
                    crate::geometry::distance(row.at, q)
                })
                .fold(f64::INFINITY, f64::min);
            assert!(nearest_drawn < 1e-6, "{nearest_drawn}");
        }
        // In the wind: the shape solved alone, the other said.
        let mut wind = still.clone();
        wind.name = "wind".into();
        wind.wind_pressure = ohl_core::units::Stress::from_pascals(300.0);
        let shapes = solve(&line, &library, &wind);
        let jumpers = solve_jumper(&line, &library, &wind, &shapes);
        assert_eq!(jumpers[0].other_still, None);
        assert!(jumpers[0].still_apart.is_some_and(|d| d > 5.0));
        let windy = |jumpers| SolvedCase {
            name: "wind",
            wind: true,
            sections: &shapes,
            jumpers,
            sets: None,
        };
        let bodies = post_at(beyond(&jumpers[0].points, other));
        let (r, _) = check_jumpers(&line, &windy(&jumpers), &bodies);
        assert_eq!(r.rows.len(), 1);
        assert_eq!(r.rows[0].part, Part::Jumper(id.clone()));
        let said: Vec<&String> = r
            .notes
            .iter()
            .filter(|n| n.contains("two shapes without wind"))
            .collect();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].starts_with("NOT ON THE SAFE SIDE: 1 jumper(s)")
                && said[0].contains("Left out: their positions in the wind"),
            "{said:?}"
        );
        // Its row is what it is without the other shape known.
        let mut alone = jumpers.clone();
        alone[0].still_apart = None;
        let (before, _) = check_jumpers(&line, &windy(&alone), &bodies);
        assert_eq!(before.rows, r.rows);
        assert_eq!(before.notes.len() + 1, r.notes.len());
    }

    /// The example's own jumper, which has one shape: its distance bit for
    /// bit the one of its wire, nothing said.
    #[test]
    fn a_jumper_with_one_still_shape_is_measured_as_before() {
        let (line, library) = example();
        let still = WeatherCase::still("still", Temperature::from_celsius(10.0));
        let shapes = solve(&line, &library, &still);
        let jumpers = solve_jumper(&line, &library, &still, &shapes);
        let js = &jumpers[0];
        assert_eq!((&js.other_still, js.still_apart), (&None, None));
        let m = js.points[js.points.len() / 2];
        let bodies = post_at([m[0] + 1.0, m[1], m[2]]);
        let (r, _) = check_jumpers(&line, &still_case(&shapes, &jumpers), &bodies);
        let wires = line.jumper_bundle(&line.jumpers[0]).polylines(&js.points);
        let (d, at, on, _) = nearest(&wires, &prepare(&bodies[0])).unwrap();
        assert_eq!(r.rows.len(), 1);
        let row = &r.rows[0];
        assert_eq!(row.part, Part::Jumper(js.jumper.clone()));
        assert_eq!(
            row.distance.to_bits(),
            (d - (js.surface_radius + js.polyline_error)).to_bits()
        );
        assert_eq!((row.at, row.on_member), (at, on));
        assert!(!r.notes.iter().any(|n| n.contains("two shapes")));
    }

    /// The reach shorter than the body (decided 2026-12-06): members up to
    /// about 10 m from a clamp in plan (INVENTED geometry) and a required
    /// 1 m — the note at a reach just below the farthest member point from
    /// a clamp plus 1 m, none at that reach exactly, nor at the default
    /// 20 m.
    #[test]
    fn the_reach_shorter_than_the_body() {
        let (line, library) = example();
        let still = WeatherCase::still("still", Temperature::from_celsius(10.0));
        let shapes = solve(&line, &library, &still);
        let potentials = line.potentials().unwrap();
        // The first structure holding strings, and its electrified
        // conductors' clamps (each span's end there).
        let sid = line
            .sections
            .iter()
            .zip(&shapes)
            .flat_map(|(s, sh)| s.points.iter().zip(&sh.strings))
            .find(|(_, st)| !st.is_empty())
            .unwrap()
            .0
            .structure
            .clone();
        let mut clamps: Vec<P3> = Vec::new();
        for (s, sh) in line.sections.iter().zip(&shapes) {
            if potentials.get(&s.id).copied().flatten().is_none() {
                continue;
            }
            for (p, sp) in s.points.iter().enumerate() {
                if sp.structure != sid {
                    continue;
                }
                if let Some(span) = p.checked_sub(1).and_then(|k| sh.spans.get(k)) {
                    clamps.push(*span.points.last().unwrap());
                }
                if p + 1 < s.points.len()
                    && let Some(span) = sh.spans.get(p)
                {
                    clamps.push(span.points[0]);
                }
            }
        }
        assert!(!clamps.is_empty());
        let c = clamps[0];
        let members = vec![
            BodyMember {
                id: Some("leg".into()),
                line: vec![[c[0], c[1], c[2] - 30.0], [c[0], c[1], c[2] - 3.0]],
                solid: Vec::new(),
            },
            BodyMember {
                id: Some("brace".into()),
                line: vec![
                    [c[0] + 6.0, c[1] + 8.0, c[2] - 20.0],
                    [c[0] + 6.0, c[1] + 8.0, c[2] - 10.0],
                ],
                solid: Vec::new(),
            },
        ];
        let far = clamps
            .iter()
            .flat_map(|k| {
                members
                    .iter()
                    .flat_map(|m| &m.line)
                    .map(move |p| (p[0] - k[0]).hypot(p[1] - k[1]))
            })
            .fold(0.0, f64::max);
        assert!(far >= 10.0 && far + 1.0 < DEFAULT_REACH, "{far}");
        let bodies = vec![StructureBody {
            structure: sid.clone(),
            equipment: Vec::new(),
            members,
        }];
        let jumpers: Vec<JumperShape> = Vec::new();
        let notes = |reach: f64| -> Vec<String> {
            let rules = vec![InternalRule {
                distance: Requirement::Fixed(1.0),
                reach,
                ..InternalRule::blank("invented 1 m")
            }];
            check(
                &line,
                &[still_case(&shapes, &jumpers)],
                &bodies,
                &[],
                &rules,
                &Default::default(),
                &Budget::new().max_iterations(1000),
            )
            .unwrap()
            .notes
            .into_iter()
            .filter(|n| n.contains("from a conductor's clamp"))
            .collect()
        };
        // Exactly covered, and the default: no note.
        assert!(notes(far + 1.0).is_empty());
        assert!(notes(DEFAULT_REACH).is_empty());
        // Just short: said once, with the structure, how far and the reach
        // that covers it.
        let short = notes(far + 1.0 - 0.01);
        assert_eq!(short.len(), 1, "{short:?}");
        let cover = ((far + 1.0) * 10.0 - 1e-6).ceil() / 10.0;
        assert!(
            short[0].starts_with(&format!(
                "NOT ON THE SAFE SIDE: {sid}: members up to {far:.2} m from a conductor's clamp \
                 in plan, which with the required 1.00 m is more than the reach of \
                 \"invented 1 m\""
            )) && short[0].ends_with(&format!("a reach of at least {cover:.1} m covers them")),
            "{short:?}"
        );
    }

    /// The example's INVENTED insulators with volumes.
    pub(crate) fn example_insulators() -> ohl_structures::InsulatorLibrary {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line");
        ohl_structures::InsulatorLibrary::load_dir(&root.join("Insulators")).unwrap()
    }

    /// The typed example line resolved with its structure types and the
    /// example's INVENTED insulators with volumes (examples/synthetic-line/
    /// Insulators); T2's right string S1 labelled with the single string,
    /// its left one S11 with the double string.
    pub(crate) fn typed_with_volumes() -> (Line, ohl_cables::Library, Vec<StringFit>) {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line");
        let line = Line::load(&root.join("synthetic-line-typed.ohl.json")).unwrap();
        let structures =
            ohl_structures::StructureLibrary::load_dir(&root.join("Structures")).unwrap();
        let insulators =
            ohl_structures::InsulatorLibrary::load_dir(&root.join("Insulators")).unwrap();
        let mut line = line.resolve(&structures, &insulators).unwrap();
        let t2 = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
        for x in &mut t2.strings {
            x.insulator = Some(
                if x.label == "S1" {
                    "invented-i-volumes"
                } else {
                    "invented-ii-volumes"
                }
                .into(),
            );
            // (As the resolve does for an assembly of the library.)
            let assembly = x.insulator.as_deref().and_then(|i| insulators.get(i));
            x.stiffness = assembly.map(|a| a.axial_stiffness.si());
        }
        let fits = string_fits(&line, &insulators);
        let library = ohl_cables::Library::load(&root.join("../../libraries/cables")).unwrap();
        (line, library, fits)
    }

    /// The volumes on the strings at T2 of the typed example (INVENTED
    /// sizes, an INVENTED body: an arm through each string's top
    /// and a mast at its centre): each electrified shape a row, the line-side
    /// horn nearest the tower-side horn 2.85 m off (the horns' ends 3.15 m
    /// and 0.3 m below the top, the same offset), the conductors' nearest
    /// the tower-side horn; the double string's yoke once, its top
    /// fittings twice; a shape overridden as insulated left out; the
    /// distance with wind in a case with wind.
    #[test]
    fn the_volumes_on_the_strings() {
        let (mut line, library, fits) = typed_with_volumes();
        assert_eq!(fits.len(), 2, "{fits:?}");
        let t2 = line.structure("T2").unwrap();
        let tops: Vec<P3> = t2
            .strings
            .iter()
            .map(|x| t2.node(&x.top).unwrap().position())
            .collect();
        let mut members: Vec<BodyMember> = tops
            .iter()
            .enumerate()
            .map(|(k, t)| BodyMember {
                id: Some(format!("arm{k}")),
                line: vec![[t[0] - 1.0, t[1], t[2]], [t[0] + 1.0, t[1], t[2]]],
                solid: Vec::new(),
            })
            .collect();
        members.push(BodyMember {
            id: Some("mast".into()),
            line: vec![
                [t2.position[0], t2.position[1], t2.position[2]],
                [t2.position[0], t2.position[1], t2.position[2] + 40.0],
            ],
            solid: Vec::new(),
        });
        let bodies = vec![StructureBody {
            structure: "T2".into(),
            equipment: Vec::new(),
            members,
        }];
        let still = WeatherCase::still("still", Temperature::from_celsius(10.0));
        let shapes = solve(&line, &library, &still);
        let jumpers: Vec<JumperShape> = Vec::new();
        let rules = vec![InternalRule {
            distance: Requirement::Fixed(1.0),
            distance_wind: Some(Requirement::Fixed(0.4)),
            ..InternalRule::blank("invented")
        }];
        let run = |line: &Line, fits: &[StringFit], cases: &[SolvedCase]| {
            check(
                line,
                cases,
                &bodies,
                fits,
                &rules,
                &Default::default(),
                &Budget::new(),
            )
            .unwrap()
        };
        let r = run(&line, &fits, &[still_case(&shapes, &jumpers)]);
        let row = |part: &str| {
            r.rows
                .iter()
                .find(|x| x.part.to_string() == part)
                .unwrap_or_else(|| {
                    panic!(
                        "{part}: {:?}",
                        r.rows
                            .iter()
                            .map(|x| x.part.to_string())
                            .collect::<Vec<_>>()
                    )
                })
        };
        let horn = row("string S1 line-side horn");
        assert_eq!(horn.grounded.as_deref(), Some("string S1 tower-side horn"));
        assert!((horn.distance - 2.85).abs() < 1e-6, "{horn:?}");
        assert!(horn.to_surface && horn.member.is_none());
        assert_eq!(horn.against(), "shape string S1 tower-side horn");
        row("string S1 corona ring");
        row("string S1 clamp");
        // A string with electrified volumes keeps its end.
        row("string S1 end");
        // The insulated shape is no part; the double string's yoke once.
        assert!(
            !r.rows
                .iter()
                .any(|x| x.part.to_string().contains("insulator"))
        );
        let yoke = row("string S11 yoke");
        assert!(yoke.distance > 0.0 && yoke.distance < 3.5, "{yoke:?}");
        // The conductors at S1: nearest the tower-side horn (its lower
        // end 0.3 m below the top, 0.25 m across: ~3.2 m above the wire).
        let wire = r
            .rows
            .iter()
            .find(|x| {
                matches!(x.part, Part::Conductor { .. })
                    && x.grounded.as_deref() == Some("string S1 tower-side horn")
            })
            .expect("a conductor nearest the horn");
        assert!(wire.distance > 3.0 && wire.distance < 3.25, "{wire:?}");
        assert_eq!(wire.required, 1.0);
        assert!(r.csv(&rules).contains("shape string S1 tower-side horn"));
        // S11's two top fittings are targets, each its own.
        assert!(r.rows.iter().any(|x| {
            x.grounded
                .as_deref()
                .is_some_and(|g| g.starts_with("string S11 top fitting (string"))
        }));
        // The horn overridden as insulated at T2's S1: not checked.
        let mut own = fits[0]
            .volumes
            .shapes
            .iter()
            .find(|s| s.name == "line-side horn")
            .unwrap()
            .clone();
        own.state = ohl_structures::ElectricalState::Insulated;
        let t2 = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
        t2.strings
            .iter_mut()
            .find(|x| x.label == "S1")
            .unwrap()
            .shapes = vec![own];
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line");
        let insulators =
            ohl_structures::InsulatorLibrary::load_dir(&root.join("Insulators")).unwrap();
        let overridden = string_fits(&line, &insulators);
        let r2 = run(&line, &overridden, &[still_case(&shapes, &jumpers)]);
        assert!(
            !r2.rows
                .iter()
                .any(|x| x.part.to_string() == "string S1 line-side horn")
        );
        assert!(
            r2.rows
                .iter()
                .any(|x| x.part.to_string() == "string S1 clamp")
        );
        // Without shapes in the rule: the first part's rows only.
        let r3 = check(
            &line,
            &[still_case(&shapes, &jumpers)],
            &bodies,
            &overridden,
            &[InternalRule {
                shapes: false,
                ..rules[0].clone()
            }],
            &Default::default(),
            &Budget::new(),
        )
        .unwrap();
        assert!(
            r3.rows
                .iter()
                .all(|x| !matches!(x.part, Part::Shape { .. }) && x.grounded.is_none())
        );
        // A case with wind (INVENTED 300 Pa): its required distance.
        let mut windy = WeatherCase::still("wind", Temperature::from_celsius(10.0));
        windy.wind_pressure = ohl_core::units::Stress::from_si(300.0);
        let blown = solve(&line, &library, &windy);
        let r4 = run(
            &line,
            &overridden,
            &[SolvedCase {
                name: "wind",
                wind: true,
                sections: &blown,
                jumpers: &jumpers,
                sets: None,
            }],
        );
        assert!(!r4.rows.is_empty());
        assert!(r4.rows.iter().all(|x| x.required == 0.4));
        // No string with volumes: said.
        let r5 = run(&line, &[], &[still_case(&shapes, &jumpers)]);
        assert!(
            r5.notes
                .iter()
                .any(|n| n.contains("no string carries volumes"))
        );
        // A grading ring of its own at T2's S1 (a torus, 2026-10-31;
        // INVENTED: 1 m across, a tube of 0.1 m, its centre 0.3 m below the
        // top; the tower-side horn overridden as insulated): the arm
        // through the string's top passes about 0.3 m over its circle,
        // 0.25 m from its surface (a little less: the string leans in still
        // air; by its chords at most 0.5 mm less, never more) — too close
        // for the rule's 1 m.
        let mut ring = ohl_structures::StringShape::new(
            "grading ring",
            ohl_structures::ShapeKind::Torus,
            ohl_structures::ElectricalState::Electrified,
        );
        ring.at = ohl_structures::Along::Metres(0.3);
        ring.diameter = 1.0;
        ring.tube = 0.1;
        // The tower-side horn (nearer) left out there.
        let mut horn = fits[0]
            .volumes
            .shapes
            .iter()
            .find(|s| s.name == "tower-side horn")
            .unwrap()
            .clone();
        horn.state = ohl_structures::ElectricalState::Insulated;
        let t2 = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
        t2.strings
            .iter_mut()
            .find(|x| x.label == "S1")
            .unwrap()
            .shapes
            .extend([horn, ring]);
        let ringed = string_fits(&line, &insulators);
        let r6 = run(&line, &ringed, &[still_case(&shapes, &jumpers)]);
        let ring_row = r6
            .rows
            .iter()
            .find(|x| x.part.to_string() == "string S1 grading ring")
            .expect("the ring checked");
        assert!(
            ring_row
                .member
                .as_deref()
                .is_some_and(|m| m.starts_with("arm")),
            "{ring_row:?}"
        );
        assert!(
            ring_row.distance <= 0.25 + 1e-6 && ring_row.distance > 0.23,
            "{ring_row:?}"
        );
        assert!(ring_row.distance < ring_row.required);
    }

    /// The legs chosen one by one (decided 2026-12-13, O30.4): two
    /// structures of the example's type-02 (given a set of leg extensions
    /// +0.5 and +1.0 m, invented), the first choosing leg A +1.0, the
    /// second none. A wire point 0.5 m below the first's lowered foot
    /// (INVENTED) is found 0.5 m from its body with the legs, not the
    /// 1.5 m or so of the type's legs as drawn; the second's body is the
    /// same with or without the bodies of the legs chosen made.
    #[test]
    fn a_structure_with_its_legs_chosen() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let ex = root.join("examples/synthetic-line/Structures");
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-clearance-legs-{}", std::process::id())),
        );
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        for e in std::fs::read_dir(&ex).unwrap() {
            let p = e.unwrap().path();
            std::fs::copy(&p, dir.join(p.file_name().unwrap())).unwrap();
        }
        let text = std::fs::read_to_string(ex.join("type-02.ohls")).unwrap();
        let set = "[[leg_extension]]\nname = \"+0.5\"\ndz = \"0.5 m\"\n\n\
                   [[leg_extension]]\nname = \"+1.0\"\ndz = \"1 m\"\n\n[[node]]";
        let text = text
            .replacen("version = 8\n", "version = 40\n", 1)
            .replacen("[[node]]", set, 1);
        std::fs::write(dir.join("type-02.ohls"), text).unwrap();
        let types = ohl_structures::StructureLibrary::load_dir(&dir).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        let sections =
            ohl_sections::SectionLibrary::load(&root.join("libraries/sections")).unwrap();

        let (mut line, _) = example();
        line.structures.truncate(2);
        for st in &mut line.structures {
            st.structure_type = Some("type-02".into());
            st.extension = None;
            st.legs.clear();
        }
        let plain = ohl_structures_fe::drawn::Bodies::load(&types, &sections);
        let without = structure_bodies(&line, &plain);
        let legs: ohl_structures::LegChoice = [("A".to_owned(), "+1.0".to_owned())].into();
        line.structures[0].legs = legs.clone();
        let key = ("type-02".to_owned(), None, legs);
        let with_legs = plain.with_legs(&types, &sections, [&key]);
        let before = structure_bodies(&line, &plain);
        let after = structure_bodies(&line, &with_legs);
        assert_eq!((before.len(), after.len()), (2, 2));
        // Without the bodies of the legs chosen: the type's, as before.
        assert_eq!(before, without);
        // The second, choosing none: the same body either way.
        assert_eq!(after[1], without[1]);
        // The first: its lowered foot 1 m below the type's lowest point.
        let lowest = |b: &StructureBody| {
            b.members
                .iter()
                .flat_map(|m| m.line.iter().copied())
                .min_by(|a, b| a[2].total_cmp(&b[2]))
                .unwrap()
        };
        assert!((lowest(&without[0])[2] - lowest(&after[0])[2] - 1.0).abs() < 1e-9);
        let foot = lowest(&after[0]);
        let wire = vec![vec![[foot[0], foot[1], foot[2] - 0.5]]];
        let (near, ..) = nearest(&wire, &prepare(&after[0])).unwrap();
        let (far, ..) = nearest(&wire, &prepare(&without[0])).unwrap();
        assert!(near <= 0.5 + 1e-9, "{near}");
        assert!(far > 1.2, "{far}");
        // As many members: the leg moved, none added.
        assert_eq!(after[0].members.len(), without[0].members.len());
    }

    /// Internal rules in a rule file read and write back; defaults (every
    /// part, 20 m); bad values refused.
    #[test]
    fn internal_rules_in_a_rule_file() {
        let text = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"i\"\n\
            [[internal_rule]]\nname = \"all\"\ndistance = \"1.5 m\"\n\
            [[internal_rule]]\nname = \"wind\"\ncases = [\"wind*\"]\nvoltages = [220.0]\n\
            distance = { by_voltage = [[150.0, \"1 m\"], [245.0, \"2 m\"]] }\n\
            distance_wind = \"0.8 m\"\njumpers = false\nshapes = false\nreach = \"12 m\"\n";
        let set = RuleSet::parse(text).unwrap();
        assert_eq!(set.internal_rules.len(), 2);
        let (a, b) = (&set.internal_rules[0], &set.internal_rules[1]);
        assert_eq!(
            a,
            &InternalRule {
                distance: Requirement::Fixed(1.5),
                ..InternalRule::blank("all")
            }
        );
        assert!(b.conductors && !b.jumpers && b.string_ends && !b.shapes);
        // With wind its own distance (decided 2026-10-19), else the one by
        // voltage; the first rule the same in both.
        assert_eq!(b.required(220.0, true, 0.0).unwrap(), 0.8);
        assert_eq!(b.required(220.0, false, 0.0).unwrap(), 2.0);
        assert_eq!(a.required(220.0, true, 0.0).unwrap(), 1.5);
        // The altitude term (2026-11-09): +14 % per 1000 m above 1000 m,
        // read, written back and applied at the height given.
        let mut h = b.clone();
        h.altitude = Some(crate::rules::Altitude {
            from: 1000.0,
            per_1000_m: 0.14,
        });
        let text = format!(
            "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"x\"\n{}",
            h.to_toml()
        );
        let back = crate::rules::RuleSet::parse(&text)
            .unwrap()
            .internal_rules
            .remove(0);
        assert_eq!(back, h);
        assert!((h.required(220.0, false, 1500.0).unwrap() - 2.0 * 1.07).abs() < 1e-12);
        assert!((h.required(220.0, true, 2000.0).unwrap() - 0.8 * 1.14).abs() < 1e-12);
        assert_eq!(h.required(220.0, false, 600.0).unwrap(), 2.0);
        assert!(a.shapes && a.distance_wind.is_none());
        assert_eq!(b.reach, 12.0);
        assert_eq!(b.distance.at(220.0).unwrap(), 2.0);
        assert!(b.takes_voltage(220.0) && !b.takes_voltage(380.0));
        assert!(b.applies("wind 500") && !b.applies("still"));
        assert!(set.is_for(PresetCheck::Internal));
        assert!(!set.is_for(PresetCheck::Strings));
        let back = RuleSet::parse(&set.to_toml()).unwrap();
        assert_eq!(back.internal_rules, set.internal_rules);
        for bad in [
            "",
            "distance = \"1 m\"\nreach = \"0 m\"",
            "distance = \"1 m\"\nconductors = false\njumpers = false\nstring_ends = false\nshapes = false",
            "distance = \"1 m\"\ndistance_wind = \"-1 m\"",
            "distance = \"1 m\"\nsize = 2",
        ] {
            let e = RuleSet::parse(&format!(
                "format = \"ohl-clearance-rules\"\nversion = 1\n[[internal_rule]]\nname = \"x\"\n{bad}\n"
            ));
            assert!(e.is_err(), "{bad}");
        }
    }
}
