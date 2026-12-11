// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The electrical model of a line, kept apart from the physical wires.
//!
//! - A [`System`] is a group of phases (AC) or poles (DC) with its nominal
//!   voltage: a three-phase system L1/L2/L3, a two-phase railway system
//!   (16.7 Hz, phases at 0° and 180°), a DC bipole (+/−). Systems are
//!   listed once in the line file (`systems`).
//! - A **conductor path** is a set of sections joined electrically: by
//!   jumpers, or by sharing an attachment point ([`conductor_paths`]).
//! - A path is assigned to one phase of one system by giving `system` on
//!   any of its sections — the section's `phase_label` names the phase.
//!   The other sections of the path follow; contradicting assignments are
//!   errors. Paths without a system are earthed (earth wires, OPGW).
//!
//! Each section then has a [`Potential`]: the system's nominal voltage and
//! its phase's voltage to earth as a phasor (AC) or a signed value (DC),
//! from which the voltage between any two conductors follows
//! ([`Potential::between`]).
//!
//! Voltages:
//!
//! - AC: `voltage_kv` is the nominal voltage between phases (rms). With
//!   `n` phases evenly spread, the voltage to earth is
//!   `U / (2·sin(π/n))` — `U/√3` for three phases, `U/2` for two; a single
//!   phase (to earth) has `U`. Angles default to `0, −360/n, −2·360/n, …`
//!   (two phases: 0°, 180°) and can be set per phase.
//! - DC: `voltage_kv` is the pole voltage to earth; poles have a polarity
//!   (+1, −1, 0 for a metallic return), by default +1, −1, 0.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Line, LineError, SectionPoint};

#[doc(hidden)]
pub mod searched;

/// AC or DC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SystemKind {
    /// Alternating current.
    #[default]
    Ac,
    /// Direct current.
    Dc,
}

/// A phase (AC) or pole (DC) of a system.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemPhase {
    /// Label, matched with the sections' `phase_label` (e.g. `L1`, `UU`,
    /// `+`).
    pub label: String,
    /// AC: phase angle, degrees (default: evenly spread from 0°).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle_deg: Option<f64>,
    /// DC: polarity +1, −1, or 0 for a metallic return (default: +1, −1,
    /// 0 in order).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polarity: Option<i8>,
    /// Line code when wires are drawn by system: `-` a solid line, else
    /// its dots and dashes repeated (e.g. `.-`, `--.`); default from
    /// [`DEFAULT_LINE_CODES`] by its place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

/// Default line codes of a system's phases, by place (repeating): solid,
/// ·–, ·––.
pub const DEFAULT_LINE_CODES: [&str; 3] = ["-", ".-", ".--"];

/// Whether `code` is a line code: dots and dashes only.
pub fn is_line_code(code: &str) -> bool {
    !code.is_empty() && code.chars().all(|c| c == '.' || c == '-')
}

/// A system's insulation level (decided 2026-11-11): `high` unless given.
/// No check of the core reads it today; a design-code plugin may (e.g. a
/// rule table with a low and a high row per voltage). No standard's
/// values are attached to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InsulationLevel {
    /// Low.
    Low,
    /// High (the default when none is given).
    #[default]
    High,
}

impl InsulationLevel {
    /// `low` or `high`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::High => "high",
        }
    }

    /// Reads `low` or `high`.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "low" => Some(Self::Low),
            "high" => Some(Self::High),
            _ => None,
        }
    }
}

/// An electrical system.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct System {
    /// What it is, in words (free text).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Unique id, referenced by sections.
    pub id: String,
    /// Name, e.g. `380 kV Alpha–Beta 1`.
    #[serde(default)]
    pub name: String,
    /// Who owns it (free text; the phase plan's table of circuits).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub owner: String,
    /// Its number in the owner's register (free text, e.g. a circuit
    /// number; the phase plan's table of circuits).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub number: String,
    /// AC (default) or DC.
    #[serde(default)]
    pub kind: SystemKind,
    /// Nominal voltage, kV: AC between phases (rms), DC pole to earth.
    pub voltage_kv: f64,
    /// Highest operating voltage, kV (as the nominal: AC between phases,
    /// rms; DC pole to earth), when the line file gives one (line file
    /// version 15, decided 2026-11-11): the user's value, never filled in
    /// by the program — at least the nominal. Used by the electric field
    /// and the conductor surface gradient, where the nominal voltage is
    /// taken — and said not to be on the safe side — without it. None:
    /// not given (nothing changes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highest_voltage_kv: Option<f64>,
    /// Insulation level, when the line file gives one (line file version
    /// 15, decided 2026-11-11); none: [`InsulationLevel::High`]
    /// ([`System::insulation`]). Not read by any check of the core. A
    /// plugin's own column of the same name is another thing: it lives
    /// in [`System::fields`] under `plugin.column`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insulation_level: Option<InsulationLevel>,
    /// AC frequency, Hz (e.g. 50, 16.7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frequency_hz: Option<f64>,
    /// Operating current, A rms in each phase (DC: each pole), when the
    /// line file gives one (line file version 13, 2026-11-04; roadmap
    /// "Operating data per system"): the default current of its circuits
    /// in the Thermal rating (the temperature at a current, the clearance
    /// at that temperature) and the Magnetic field, where a value given
    /// there overrides it. Shared by the subconductors of a bundle. None:
    /// not given (nothing changes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_a: Option<f64>,
    /// Phases (AC) or poles (DC).
    pub phases: Vec<SystemPhase>,
    /// Display colour (`#rrggbb`) when wires are coloured by system;
    /// default from [`SYSTEM_COLORS`] by its place in the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Values of columns added by plugins, by `plugin.column`
    /// ([`crate::Fields`]).
    #[serde(default, skip_serializing_if = "crate::Fields::is_empty")]
    pub fields: crate::Fields,
}

/// Default system colours, by the system's place in the line (repeating).
pub const SYSTEM_COLORS: [&str; 8] = [
    "#e4572e", "#4c9be8", "#f2c14e", "#76b041", "#a05cc8", "#17bebb", "#ff8fab", "#c9a227",
];

impl System {
    /// Its insulation level: as given, else high.
    pub fn insulation(&self) -> InsulationLevel {
        self.insulation_level.unwrap_or_default()
    }

    /// The line code of phase `k` (its own, else by its place).
    pub fn line_code(&self, k: usize) -> String {
        self.phases
            .get(k)
            .and_then(|p| p.code.clone())
            .unwrap_or_else(|| DEFAULT_LINE_CODES[k % DEFAULT_LINE_CODES.len()].to_owned())
    }

    /// Voltage of phase `k` to earth: (re, im) kV rms for AC, (signed
    /// value, 0) kV for DC.
    pub fn to_earth(&self, k: usize) -> [f64; 2] {
        let n = self.phases.len().max(1);
        let phase = &self.phases[k];
        match self.kind {
            SystemKind::Ac => {
                let e = if n == 1 {
                    self.voltage_kv
                } else {
                    self.voltage_kv / (2.0 * (std::f64::consts::PI / n as f64).sin())
                };
                let angle = phase
                    .angle_deg
                    .unwrap_or(-(k as f64) * 360.0 / n as f64)
                    .to_radians();
                [e * angle.cos(), e * angle.sin()]
            }
            SystemKind::Dc => {
                let p = phase.polarity.unwrap_or(match k {
                    0 => 1,
                    1 => -1,
                    _ => 0,
                });
                [f64::from(p) * self.voltage_kv, 0.0]
            }
        }
    }

    fn validate(&self) -> Result<(), String> {
        let id = &self.id;
        if !(self.voltage_kv.is_finite() && self.voltage_kv > 0.0) {
            return Err(format!("system {id}: voltage must be a number of kV > 0"));
        }
        if self.phases.is_empty() {
            return Err(format!("system {id}: needs at least one phase or pole"));
        }
        if let Some(u) = self
            .highest_voltage_kv
            .filter(|u| !(u.is_finite() && *u >= self.voltage_kv))
        {
            return Err(format!(
                "system {id}: highest operating voltage {u} kV must be a number of kV at least \
                 the nominal {} kV",
                self.voltage_kv
            ));
        }
        if let Some(i) = self.current_a.filter(|i| !(i.is_finite() && *i >= 0.0)) {
            return Err(format!(
                "system {id}: operating current {i} A must be a number of A ≥ 0"
            ));
        }
        if let Some(c) = self.color.as_deref().filter(|c| !crate::is_hex_color(c)) {
            return Err(format!("system {id}: colour \"{c}\" is not #rrggbb"));
        }
        if let Some(p) = self
            .phases
            .iter()
            .find(|p| p.code.as_deref().is_some_and(|c| !is_line_code(c)))
        {
            return Err(format!(
                "system {id}: phase {}: line code \"{}\" is not dots and dashes (e.g. - .- .--)",
                p.label,
                p.code.as_deref().unwrap_or("")
            ));
        }
        let mut seen = BTreeMap::new();
        for p in &self.phases {
            if seen.insert(p.label.as_str(), ()).is_some() {
                return Err(format!("system {id}: duplicate phase {}", p.label));
            }
            match self.kind {
                SystemKind::Ac if p.polarity.is_some() => {
                    return Err(format!(
                        "system {id}: phase {}: polarity is for DC poles (AC phases have angle_deg)",
                        p.label
                    ));
                }
                SystemKind::Dc if p.angle_deg.is_some() => {
                    return Err(format!(
                        "system {id}: pole {}: angle_deg is for AC phases (DC poles have polarity)",
                        p.label
                    ));
                }
                _ => {}
            }
            if p.polarity.is_some_and(|x| !(-1..=1).contains(&x)) {
                return Err(format!(
                    "system {id}: pole {}: polarity is +1, -1 or 0",
                    p.label
                ));
            }
            if p.angle_deg.is_some_and(|a| !a.is_finite()) {
                return Err(format!(
                    "system {id}: phase {}: angle must be a number",
                    p.label
                ));
            }
        }
        match (self.kind, self.frequency_hz) {
            (SystemKind::Dc, Some(_)) => Err(format!("system {id}: DC has no frequency")),
            (_, Some(f)) if !(f.is_finite() && f > 0.0) => {
                Err(format!("system {id}: frequency must be > 0 Hz"))
            }
            _ => Ok(()),
        }
    }
}

/// The soil resistivity taken when the line gives none, Ω·m: the value the
/// IEEE distribution test feeders assume for their line impedances
/// (IEEE PES Distribution System Analysis Subcommittee, "Radial
/// Distribution Test Feeders", 2000, section III: "The impedance matrix
/// assumes a resistivity of 100 Ohm-meters"). **An assumption**: soils
/// range from a few Ω·m (wet clay, sea water) to thousands (rock); the
/// calculations say when they take it.
pub const DEFAULT_SOIL_RESISTIVITY_OHM_M: f64 = 100.0;

/// The earthing (footing) resistance taken for a structure without one,
/// Ω: a common design target for the towers of transmission lines (e.g.
/// IEEE Std 1243-1997, *Guide for improving the lightning performance of
/// transmission lines*, which works with footing resistances of the order
/// of 10 Ω). **An assumption**: measured values range from under 1 Ω to
/// hundreds; the calculations say when they take it.
pub const DEFAULT_EARTHING_RESISTANCE_OHM: f64 = 10.0;

/// How the earth return of the series impedances is computed (the line's
/// electrical settings, [`ElectricalSettings::earth_return`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EarthReturn {
    /// Carson's correction terms by his infinite series (asymptotic
    /// expansion for large arguments), the default: Carson's integral for a
    /// homogeneous earth to well below 0.1 %.
    #[default]
    CarsonSeries,
    /// The complex depth of Dubanton and Deri et al.: the earth replaced by
    /// a perfect conductor at a complex depth; a closed form within a few
    /// per cent of Carson's integral.
    ComplexDepth,
    /// Carson's series cut after its first terms (the "modified Carson"
    /// equations of distribution textbooks): independent of the
    /// conductors' heights; for comparison with programs that use it.
    CarsonFirstTerms,
}

impl EarthReturn {
    /// Every choice.
    pub const ALL: [Self; 3] = [
        Self::CarsonSeries,
        Self::ComplexDepth,
        Self::CarsonFirstTerms,
    ];

    /// The default.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// As written in files and on the command line.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CarsonSeries => "carson_series",
            Self::ComplexDepth => "complex_depth",
            Self::CarsonFirstTerms => "carson_first_terms",
        }
    }

    /// From its written name.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|j| j.as_str() == text)
    }

    /// In words, for report headers.
    pub fn describe(self) -> &'static str {
        match self {
            Self::CarsonSeries => "Carson's series (homogeneous earth)",
            Self::ComplexDepth => "complex depth (Deri et al. 1981)",
            Self::CarsonFirstTerms => "Carson's first terms (modified Carson)",
        }
    }
}

/// The height of a wire in a span that the line parameters take (the
/// line's electrical settings, [`ElectricalSettings::mean_height`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeanHeight {
    /// The exact average of the solved wire's height above the ground under
    /// it along the span (the default).
    #[default]
    Solved,
    /// The textbook approximation: the mean of the attachment heights
    /// above the ground minus two thirds of the sag (exact for a parabola
    /// over level ground).
    TwoThirdsSag,
}

impl MeanHeight {
    /// Every choice.
    pub const ALL: [Self; 2] = [Self::Solved, Self::TwoThirdsSag];

    /// The default.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// As written in files and on the command line.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Solved => "solved",
            Self::TwoThirdsSag => "two_thirds_sag",
        }
    }

    /// From its written name (`mean` is taken for the two-thirds rule, as
    /// the command line offers it).
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "mean" => Some(Self::TwoThirdsSag),
            t => Self::ALL.into_iter().find(|j| j.as_str() == t),
        }
    }

    /// In words, for report headers.
    pub fn describe(self) -> &'static str {
        match self {
            Self::Solved => "average of the solved wire over the span",
            Self::TwoThirdsSag => "attachment height minus 2/3 of the sag",
        }
    }
}

/// The line's electrical settings (Checks › Electrical; line file
/// version 11 when not the defaults): what the line parameters need
/// besides the wires and systems.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElectricalSettings {
    /// Soil resistivity, Ω·m (homogeneous earth along the line); none:
    /// [`DEFAULT_SOIL_RESISTIVITY_OHM_M`], said in every result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soil_resistivity_ohm_m: Option<f64>,
    /// The earth return method.
    #[serde(default, skip_serializing_if = "EarthReturn::is_default")]
    pub earth_return: EarthReturn,
    /// The wires' height in a span.
    #[serde(default, skip_serializing_if = "MeanHeight::is_default")]
    pub mean_height: MeanHeight,
    /// The structures' earthing resistance, Ω, where a structure gives
    /// none (2026-10-29); none: [`DEFAULT_EARTHING_RESISTANCE_OHM`], said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earthing_resistance_ohm: Option<f64>,
}

impl ElectricalSettings {
    /// The defaults.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The soil resistivity to use, Ω·m, and whether it is the assumed
    /// default.
    pub fn soil_resistivity(&self) -> (f64, bool) {
        match self.soil_resistivity_ohm_m {
            Some(r) => (r, false),
            None => (DEFAULT_SOIL_RESISTIVITY_OHM_M, true),
        }
    }

    /// The structures' earthing resistance to use where they give none,
    /// Ω, and whether it is the assumed default.
    pub fn earthing_resistance(&self) -> (f64, bool) {
        match self.earthing_resistance_ohm {
            Some(r) => (r, false),
            None => (DEFAULT_EARTHING_RESISTANCE_OHM, true),
        }
    }

    /// Refuses a resistivity or resistance that is not a positive number.
    pub fn validate(&self) -> Result<(), String> {
        match self.soil_resistivity_ohm_m {
            Some(r) if !(r.is_finite() && r > 0.0) => {
                return Err("electrical: soil resistivity must be a number of Ω·m > 0".into());
            }
            _ => {}
        }
        match self.earthing_resistance_ohm {
            Some(r) if !(r.is_finite() && r > 0.0) => {
                Err("electrical: earthing resistance must be a number of Ω > 0".into())
            }
            _ => Ok(()),
        }
    }
}

/// The electrical state of a conductor: what clearance rules use.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Potential {
    /// The system's nominal voltage, kV.
    pub nominal_kv: f64,
    /// AC or DC.
    pub kind: SystemKind,
    /// AC frequency, Hz, if given.
    pub frequency_hz: Option<f64>,
    /// Voltage to earth: phasor (re, im) kV rms for AC; (signed kV, 0) for
    /// DC.
    pub to_earth: [f64; 2],
}

impl Potential {
    /// Voltage to earth, kV (magnitude).
    pub fn to_earth_kv(&self) -> f64 {
        self.to_earth[0].hypot(self.to_earth[1])
    }

    /// Voltage between two conductors, kV (earthed: `None`).
    ///
    /// - AC of the same frequency (or frequencies not given): magnitude of
    ///   the phasor difference — `U` between two phases of a system, 0
    ///   between the same phase of two parallel systems.
    /// - DC: difference of the pole voltages.
    /// - AC of different frequencies, or AC with DC: the sum of the
    ///   voltages to earth (their peaks can meet).
    pub fn between(a: Option<&Self>, b: Option<&Self>) -> f64 {
        match (a, b) {
            (None, None) => 0.0,
            (Some(p), None) | (None, Some(p)) => p.to_earth_kv(),
            (Some(a), Some(b)) => {
                let synchronous = a.kind == b.kind
                    && match (a.frequency_hz, b.frequency_hz) {
                        (Some(x), Some(y)) => (x - y).abs() < 1e-9,
                        _ => true,
                    };
                if synchronous {
                    (a.to_earth[0] - b.to_earth[0]).hypot(a.to_earth[1] - b.to_earth[1])
                } else {
                    a.to_earth_kv() + b.to_earth_kv()
                }
            }
        }
    }
}

/// The conductor paths of a line: sections joined by jumpers or by sharing
/// an attachment point, as lists of section ids (in line order).
pub fn conductor_paths(line: &Line) -> Vec<Vec<String>> {
    let n = line.sections.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut union = |a: usize, b: usize| {
        let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
        if ra != rb {
            parent[ra.max(rb)] = ra.min(rb);
        }
    };
    // Sections at each attachment point.
    let mut at: BTreeMap<(&str, u32), Vec<usize>> = BTreeMap::new();
    for (k, s) in line.sections.iter().enumerate() {
        for p in &s.points {
            at.entry((p.structure.as_str(), p.set)).or_default().push(k);
        }
    }
    for list in at.values() {
        for w in list.windows(2) {
            union(w[0], w[1]);
        }
    }
    // Each section's place by its id (the first of an id, as a search
    // finds it; O17's question 29).
    let mut place: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for (k, s) in line.sections.iter().enumerate() {
        place.entry(s.id.as_str()).or_insert(k);
    }
    for j in &line.jumpers {
        // Each end's section: at its section point, or that a tap hangs on
        // (a tap joins the jumper to its wire).
        let end = |e: &crate::JumperEnd| match e {
            crate::JumperEnd::Wire(p) => at
                .get(&(p.structure.as_str(), p.set))
                .and_then(|v| v.first().copied()),
            crate::JumperEnd::Tap { tap } => line
                .tap_section(tap, 0)
                .and_then(|s| place.get(s.id.as_str()).copied()),
        };
        if let (Some(a), Some(b)) = (end(&j.from), end(&j.to)) {
            union(a, b);
        }
    }
    let mut groups: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for k in 0..n {
        let r = find(&mut parent, k);
        groups
            .entry(r)
            .or_default()
            .push(line.sections[k].id.clone());
    }
    groups.into_values().collect()
}

/// An electrical circuit: one conductor path (its sections joined by
/// jumpers or a shared attachment), with a direction: each of its ends is
/// a start or an end (power flows in at its starts, out at its ends; at
/// least one of each). As the line has them; the number of circuits
/// follows from the connections.
#[derive(Debug, Clone, PartialEq)]
pub struct Circuit {
    /// Its sections, from its start.
    pub sections: Vec<String>,
    /// Its jumpers, from its start.
    pub jumpers: Vec<String>,
    /// Its ends that are starts, along the line.
    pub starts: Vec<SectionPoint>,
    /// Its other ends, in order along it from its starts (a circuit with
    /// taps has several; none for a closed loop).
    pub ends: Vec<SectionPoint>,
    /// Its starts were chosen ([`Line::circuit_starts`]); else it runs
    /// along the line, from its end that comes first.
    pub chosen: bool,
    /// Every attachment of it, from its starts outwards (the jumpers turned
    /// to point along it follow this order).
    pub order: Vec<SectionPoint>,
}

/// The line's electrical circuits ([`Circuit`]), in the order of their
/// first sections in the line.
///
/// Expected cost: linear in the sections' points and the jumpers (the
/// sections found by their ids and the jumpers by their ends through
/// indices made once: O17's question 29, 2026-12-11 — before, every
/// section was searched for by its id and every jumper gone through for
/// each conductor path, 25–31 s on a synthetic country of 12 000 pylons),
/// plus a place along the line for each circuit end (through the line's
/// lookups, [`crate::lookups::indexed`]).
pub fn circuits(line: &Line) -> Vec<Circuit> {
    crate::lookups::indexed(line, None, || circuits_indexed(line))
}

/// [`circuits`] with the line's lookups open.
fn circuits_indexed(line: &Line) -> Vec<Circuit> {
    use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
    #[derive(Clone)]
    enum Edge {
        Section(String),
        Jumper(String),
    }
    // The sections by id (the first of an id, as a search finds it), the
    // jumpers joining two wire points by their `from` point (in the line's
    // order), the chosen starts.
    let mut by_id: HashMap<&str, &crate::Section> = HashMap::new();
    for s in &line.sections {
        by_id.entry(s.id.as_str()).or_insert(s);
    }
    let mut from_at: HashMap<&SectionPoint, Vec<usize>> = HashMap::new();
    for (k, j) in line.jumpers.iter().enumerate() {
        if let (Some(from), Some(_)) = (j.from.point(), j.to.point()) {
            from_at.entry(from).or_default().push(k);
        }
    }
    let chosen_starts: HashSet<&SectionPoint> = line.circuit_starts.iter().collect();
    let mut out = Vec::new();
    for path in conductor_paths(line) {
        let sections: Vec<&crate::Section> = path
            .iter()
            .filter_map(|id| by_id.get(id.as_str()).copied())
            .collect();
        // Attachments and what joins them.
        let mut next: BTreeMap<SectionPoint, Vec<(SectionPoint, Edge)>> = BTreeMap::new();
        for s in &sections {
            for p in &s.points {
                next.entry(p.clone()).or_default();
            }
            for w in s.points.windows(2) {
                let e = Edge::Section(s.id.clone());
                next.entry(w[0].clone())
                    .or_default()
                    .push((w[1].clone(), e.clone()));
                next.entry(w[1].clone())
                    .or_default()
                    .push((w[0].clone(), e));
            }
        }
        // (A jumper on a tap branches off: not a link of the path.) Those
        // from a wire point of the path, in the line's order.
        let mut joining: Vec<usize> = next
            .keys()
            .filter_map(|p| from_at.get(p))
            .flatten()
            .copied()
            .collect();
        joining.sort_unstable();
        joining.dedup();
        for j in joining.into_iter().map(|k| &line.jumpers[k]) {
            let (Some(from), Some(to)) = (j.from.point(), j.to.point()) else {
                continue;
            };
            if next.contains_key(from) && next.contains_key(to) {
                let e = Edge::Jumper(j.id.clone());
                next.get_mut(from)
                    .expect("known")
                    .push((to.clone(), e.clone()));
                next.get_mut(to).expect("known").push((from.clone(), e));
            }
        }
        let ends: Vec<SectionPoint> = next
            .iter()
            .filter(|(_, n)| n.len() <= 1)
            .map(|(p, _)| p.clone())
            .collect();
        let Some(first) = sections.first().and_then(|s| s.points.first()).cloned() else {
            continue;
        };
        // The chosen starts (ends of it listed in the line), else the end
        // first along the line.
        let along = |p: &SectionPoint| {
            line.wire_point(p)
                .and_then(|w| line.place_along([w.position[0], w.position[1]]))
                .unwrap_or((usize::MAX, f64::INFINITY))
        };
        let by_place = |a: &SectionPoint, b: &SectionPoint| {
            let (x, y) = (along(a), along(b));
            x.0.cmp(&y.0).then(x.1.total_cmp(&y.1))
        };
        let mut starts: Vec<SectionPoint> = ends
            .iter()
            .filter(|p| chosen_starts.contains(p))
            .cloned()
            .collect();
        let chosen = !starts.is_empty();
        if !chosen {
            starts = vec![
                ends.iter()
                    .min_by(|a, b| by_place(a, b))
                    .cloned()
                    .unwrap_or(first),
            ];
        }
        starts.sort_by(by_place);
        // Breadth first from all its starts: the order of everything.
        let (mut order, mut secs, mut jumps) = (Vec::new(), Vec::new(), Vec::new());
        let mut seen: BTreeSet<SectionPoint> = starts.iter().cloned().collect();
        let mut queue: VecDeque<SectionPoint> = starts.iter().cloned().collect();
        while let Some(p) = queue.pop_front() {
            order.push(p.clone());
            for (q, e) in &next[&p] {
                match e {
                    Edge::Section(id) if !secs.contains(id) => secs.push(id.clone()),
                    Edge::Jumper(id) if !jumps.contains(id) => jumps.push(id.clone()),
                    _ => {}
                }
                if seen.insert(q.clone()) {
                    queue.push_back(q.clone());
                }
            }
        }
        let mut others: Vec<SectionPoint> = ends
            .iter()
            .filter(|p| !starts.contains(p))
            .cloned()
            .collect();
        others.sort_by_key(|p| order.iter().position(|q| q == p));
        out.push(Circuit {
            sections: secs,
            jumpers: jumps,
            starts,
            ends: others,
            chosen,
            order,
        });
    }
    out
}

/// The direction of the sections and jumpers in their circuits
/// ([`circuits`]), by id: `true` when it runs (its points in order, a
/// jumper from `from` to `to`) away from the circuit's starts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Directions {
    /// Sections.
    pub sections: BTreeMap<String, bool>,
    /// Jumpers.
    pub jumpers: BTreeMap<String, bool>,
}

/// The directions of a line's sections and jumpers ([`Directions`]).
///
/// Expected cost: [`circuits`]'s, the sections and jumpers found by their
/// ids and each attachment's place in its circuit through indices made
/// once (O17's question 29, 2026-12-11).
pub fn directions(line: &Line) -> Directions {
    use std::collections::HashMap;
    let mut out = Directions::default();
    // The first of an id, as a search finds it.
    let mut sections: HashMap<&str, &crate::Section> = HashMap::new();
    for s in &line.sections {
        sections.entry(s.id.as_str()).or_insert(s);
    }
    let mut jumpers: HashMap<&str, &crate::Jumper> = HashMap::new();
    for j in &line.jumpers {
        jumpers.entry(j.id.as_str()).or_insert(j);
    }
    for c in circuits(line) {
        // Each attachment's first place in the circuit's order.
        let mut at: HashMap<&SectionPoint, usize> = HashMap::new();
        for (k, p) in c.order.iter().enumerate() {
            at.entry(p).or_insert(k);
        }
        let place = |p: &SectionPoint| at.get(p).copied();
        for id in &c.sections {
            let Some(s) = sections.get(id.as_str()) else {
                continue;
            };
            if let (Some(a), Some(b)) = (
                s.points.first().and_then(place),
                s.points.last().and_then(place),
            ) {
                out.sections.insert(id.clone(), a <= b);
            }
        }
        for id in &c.jumpers {
            let Some(j) = jumpers.get(id.as_str()) else {
                continue;
            };
            if let (Some(a), Some(b)) =
                (j.from.point().and_then(place), j.to.point().and_then(place))
            {
                out.jumpers.insert(id.clone(), a <= b);
            }
        }
    }
    out
}

impl Line {
    /// The colour of system `k` (its own, else by its place).
    pub fn system_color(&self, k: usize) -> String {
        self.systems
            .get(k)
            .and_then(|s| s.color.clone())
            .unwrap_or_else(|| SYSTEM_COLORS[k % SYSTEM_COLORS.len()].to_owned())
    }

    /// Systems whose circuits do not all run the same way: from other
    /// start structures, or to other end structures (one circuit's ends
    /// not among the other's: a branch adding an end is the same way). One
    /// warning each, naming every circuit's ends. Not an error: a system
    /// may be wired so on purpose.
    pub fn system_warnings(&self) -> Vec<String> {
        let Ok(phases) = self.section_phases() else {
            return Vec::new();
        };
        let structures = |ps: &[SectionPoint]| -> std::collections::BTreeSet<String> {
            ps.iter().map(|p| p.structure.clone()).collect()
        };
        type Ends = std::collections::BTreeSet<String>;
        let mut by_system: BTreeMap<usize, Vec<(String, Ends, Ends)>> = BTreeMap::new();
        for c in circuits(self) {
            let Some(Some((k, _))) = c.sections.first().and_then(|id| phases.get(id)) else {
                continue;
            };
            by_system.entry(*k).or_default().push((
                c.sections.join("+"),
                structures(&c.starts),
                structures(&c.ends),
            ));
        }
        let mut out = Vec::new();
        let names = |s: &Ends| s.iter().cloned().collect::<Vec<_>>().join(" ");
        for (k, list) in by_system {
            let (starts, ends) = (&list[0].1, &list[0].2);
            let same = list
                .iter()
                .all(|x| &x.1 == starts && (x.2.is_subset(ends) || x.2.is_superset(ends)));
            if same {
                continue;
            }
            out.push(format!(
                "system {}: its circuits do not run the same way — {}",
                self.systems[k].id,
                list.iter()
                    .map(|(c, a, b)| format!("{c} from {} to {}", names(a), names(b)))
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
        }
        out
    }

    /// The system and phase of every section (by id): given on the section
    /// or on another section of its conductor path; `None` for earthed
    /// sections. Errors on unknown systems or phases and on contradicting
    /// assignments within a path.
    pub fn section_phases(&self) -> Result<BTreeMap<String, Option<(usize, usize)>>, LineError> {
        let invalid = |m: String| LineError::Invalid(m);
        let mut ids = BTreeMap::new();
        for s in &self.systems {
            if ids.insert(s.id.as_str(), ()).is_some() {
                return Err(invalid(format!("duplicate system id {}", s.id)));
            }
            s.validate().map_err(invalid)?;
        }
        let by_id: BTreeMap<&str, &crate::Section> =
            self.sections.iter().map(|s| (s.id.as_str(), s)).collect();
        let mut out = BTreeMap::new();
        for path in conductor_paths(self) {
            let a = self.path_phase(path.iter().map(|id| (id.as_str(), by_id[id.as_str()])))?;
            for id in path {
                out.insert(id, a);
            }
        }
        Ok(out)
    }

    /// The system and phase of one conductor path (its sections in line
    /// order, by id): the first section giving a system gives it; an
    /// unknown system or phase, or a section of the path giving another
    /// one, is refused ([`Line::section_phases`]; the local validation
    /// checks so the paths an edit touches).
    pub(crate) fn path_phase<'s>(
        &self,
        path: impl Iterator<Item = (&'s str, &'s crate::Section)>,
    ) -> Result<Option<(usize, usize)>, LineError> {
        let invalid = |m: String| LineError::Invalid(m);
        {
            let mut assigned: Option<(usize, usize, String)> = None;
            for (id, s) in path {
                let Some(sys) = &s.system else { continue };
                let k = self
                    .systems
                    .iter()
                    .position(|x| &x.id == sys)
                    .ok_or_else(|| invalid(format!("section {id}: unknown system {sys}")))?;
                let p = self.systems[k]
                    .phases
                    .iter()
                    .position(|x| x.label == s.phase_label)
                    .ok_or_else(|| {
                        invalid(format!(
                            "section {id}: system {sys} has no phase \"{}\" (phase_label); it has {}",
                            s.phase_label,
                            self.systems[k]
                                .phases
                                .iter()
                                .map(|x| x.label.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ))
                    })?;
                match &assigned {
                    None => assigned = Some((k, p, id.to_owned())),
                    Some((k0, p0, first)) if (*k0, *p0) != (k, p) => {
                        return Err(invalid(format!(
                            "sections {first} and {id} are joined (jumpers or a shared attachment) but assigned to {} {} and {} {}",
                            self.systems[*k0].id,
                            self.systems[*k0].phases[*p0].label,
                            self.systems[k].id,
                            self.systems[k].phases[p].label
                        )));
                    }
                    Some(_) => {}
                }
            }
            Ok(assigned.map(|(k, p, _)| (k, p)))
        }
    }

    /// The operating current of every section whose system gives one
    /// ([`System::current_a`]), A rms per phase (by section id; earthed
    /// sections and systems without a current left out; none when the
    /// systems cannot be assigned).
    pub fn section_currents(&self) -> BTreeMap<String, f64> {
        let Ok(phases) = self.section_phases() else {
            return BTreeMap::new();
        };
        phases
            .into_iter()
            .filter_map(|(id, a)| {
                let (k, _) = a?;
                self.systems[k].current_a.map(|i| (id, i))
            })
            .collect()
    }

    /// The highest operating voltage of system `id`, kV (none: not given,
    /// or no such system).
    pub fn system_highest_voltage(&self, id: &str) -> Option<f64> {
        self.systems
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| s.highest_voltage_kv)
    }

    /// The operating current of system `id`, A (none: not given, or no
    /// such system).
    pub fn system_current(&self, id: &str) -> Option<f64> {
        self.systems
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| s.current_a)
    }

    /// The potential of every section (by id): `None` for earthed
    /// sections. See [`Line::section_phases`].
    pub fn potentials(&self) -> Result<BTreeMap<String, Option<Potential>>, LineError> {
        Ok(self
            .section_phases()?
            .into_iter()
            .map(|(id, a)| {
                let p = a.map(|(k, p)| {
                    let s = &self.systems[k];
                    Potential {
                        nominal_kv: s.voltage_kv,
                        kind: s.kind,
                        frequency_hz: s.frequency_hz,
                        to_earth: s.to_earth(p),
                    }
                });
                (id, p)
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {

    /// One circuit per conductor path. Unless chosen, it runs along the
    /// line (one start: its end first along the line); any of its ends can
    /// be a start (several feeds); its sections, jumpers and attachments
    /// come from its starts outwards.
    #[test]
    fn a_systems_circuits_run_the_same_way_or_are_warned_of() {
        let mut line = crate::tests::example();
        // S1 (with the branch S3 by its jumper) and S2: both from T1 (the
        // branch adds an end).
        assert!(
            line.system_warnings().is_empty(),
            "{:?}",
            line.system_warnings()
        );
        let d = directions(&line);
        assert!(d.sections["S1"]);
        assert!(d.sections["S2"]);
        // The branch's jumper runs from the branch's side at T3 back to S1.
        assert!(!d.jumpers["J-T3-branch"]);
        // S2 turned: from T5.
        line.circuit_starts = vec![line.sections[1].points.last().unwrap().clone()];
        let w = line.system_warnings();
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(
            w[0].contains("system ex220") && w[0].contains("S2 from T5 to T1"),
            "{w:?}"
        );
        assert!(!directions(&line).sections["S2"]);
    }

    #[test]
    fn circuits_follow_the_connections_and_their_starts() {
        let mut line = example();
        let paths = conductor_paths(&line);
        let all = circuits(&line);
        assert_eq!(all.len(), paths.len());
        // S1 and the branch S3 joined by the jumper at T3: three ends.
        let c = all
            .iter()
            .find(|c| c.sections.contains(&"S3".to_owned()))
            .unwrap();
        assert_eq!(c.sections, ["S1", "S3"]);
        assert_eq!(c.jumpers.len(), 1);
        assert_eq!(c.starts.len(), 1);
        assert_eq!(c.starts[0].structure, "T1", "the end first along the line");
        assert!(!c.chosen);
        let end_of = |id: &str| {
            line.sections
                .iter()
                .find(|s| s.id == id)
                .unwrap()
                .points
                .last()
                .unwrap()
                .clone()
        };
        let (s1_end, s3_end) = (end_of("S1"), end_of("S3"));
        assert_eq!(c.ends.len(), 2, "{:?}", c.ends);
        assert!(c.ends.contains(&s1_end) && c.ends.contains(&s3_end));
        // Fed from the branch's end too: two starts, one end.
        let t1 = c.starts[0].clone();
        line.circuit_starts = vec![t1.clone(), s3_end.clone()];
        let c = circuits(&line)
            .into_iter()
            .find(|c| c.sections.contains(&"S3".to_owned()))
            .unwrap();
        assert!(c.chosen);
        assert_eq!(c.starts.len(), 2);
        assert_eq!(c.ends, std::slice::from_ref(&s1_end));
        assert!(c.order.starts_with(&c.starts[..1]) || c.order[..2].contains(&s3_end));
        // Reversed: every role flips.
        line.circuit_starts = vec![s1_end.clone()];
        let c = circuits(&line)
            .into_iter()
            .find(|c| c.sections.contains(&"S3".to_owned()))
            .unwrap();
        assert_eq!(c.starts, [s1_end]);
        assert!(c.ends.contains(&t1) && c.ends.contains(&s3_end));
        assert_eq!(c.order.first(), Some(&c.starts[0]));
        // A start that is not one of its ends is not taken.
        line.circuit_starts = vec![line.sections[0].points[1].clone()];
        assert!(circuits(&line).iter().all(|c| !c.chosen));
    }

    /// O17's question 29: the circuits and directions found through
    /// indices are those searched for as before ([`searched`]), on the
    /// example lines: as they are, with chosen starts, with a jumper on a
    /// tap, with a second jumper of the same ends and a section of the
    /// same id as another (the first found both ways), and without
    /// jumpers.
    #[test]
    fn circuits_and_directions_found_as_searched() {
        let same = |line: &Line, what: &str| {
            assert_eq!(
                circuits(line),
                searched::circuits_searched(line),
                "circuits: {what}"
            );
            assert_eq!(
                directions(line),
                searched::directions_searched(line),
                "directions: {what}"
            );
            assert_eq!(
                conductor_paths(line),
                searched::conductor_paths_searched(line),
                "paths: {what}"
            );
        };
        for mut line in [example(), crate::tests::example()] {
            same(&line, "as it is");
            assert!(!circuits(&line).is_empty());
            let ends: Vec<SectionPoint> = circuits(&line)
                .iter()
                .flat_map(|c| c.ends.iter().cloned())
                .collect();
            line.circuit_starts = ends.iter().step_by(2).cloned().collect();
            same(&line, "chosen starts");
            if let Some(j) = line.jumpers.first().cloned() {
                let mut twin = j.clone();
                twin.id = "twin".into();
                line.jumpers.push(twin);
                same(&line, "a second jumper of the same ends");
                let mut tap = j.clone();
                tap.id = "tapped".into();
                tap.from = crate::JumperEnd::tap(crate::Tap::Span(crate::SpanPointRef {
                    section: line.sections[0].id.clone(),
                    point: "P".into(),
                }));
                line.jumpers.push(tap);
                same(&line, "a jumper on a tap");
            }
            let mut copy = line.sections[0].clone();
            copy.points.reverse();
            line.sections.push(copy);
            same(&line, "a section of the same id");
            line.jumpers.clear();
            same(&line, "no jumpers");
        }
    }
    use super::*;

    fn system(kind: SystemKind, kv: f64, labels: &[&str]) -> System {
        System {
            description: Default::default(),
            id: "s".into(),
            name: String::new(),
            owner: String::new(),
            number: String::new(),
            kind,
            voltage_kv: kv,
            highest_voltage_kv: None,
            insulation_level: None,
            frequency_hz: None,
            current_a: None,
            color: None,
            phases: labels
                .iter()
                .map(|l| SystemPhase {
                    label: (*l).into(),
                    angle_deg: None,
                    polarity: None,
                    code: None,
                })
                .collect(),
            fields: Default::default(),
        }
    }

    fn potential(s: &System, k: usize) -> Potential {
        Potential {
            nominal_kv: s.voltage_kv,
            kind: s.kind,
            frequency_hz: s.frequency_hz,
            to_earth: s.to_earth(k),
        }
    }

    #[test]
    fn voltages_between_conductors() {
        // Three-phase 380 kV: 219.4 kV to earth, 380 kV between phases.
        let three = system(SystemKind::Ac, 380.0, &["L1", "L2", "L3"]);
        let (l1, l2, l3) = (
            potential(&three, 0),
            potential(&three, 1),
            potential(&three, 2),
        );
        assert!((l1.to_earth_kv() - 380.0 / 3f64.sqrt()).abs() < 1e-9);
        for (a, b) in [(&l1, &l2), (&l2, &l3), (&l3, &l1)] {
            assert!((Potential::between(Some(a), Some(b)) - 380.0).abs() < 1e-9);
        }
        // The same phase of a parallel system: 0; to an earth wire: U/√3.
        assert!(Potential::between(Some(&l1), Some(&l1)).abs() < 1e-9);
        assert!((Potential::between(Some(&l2), None) - 219.39).abs() < 0.01);
        // Two-phase railway 132 kV (0°, 180°): 66 kV to earth, 132 between.
        let mut rail = system(SystemKind::Ac, 132.0, &["UU", "VV"]);
        rail.frequency_hz = Some(16.7);
        let (u, v) = (potential(&rail, 0), potential(&rail, 1));
        assert!((u.to_earth_kv() - 66.0).abs() < 1e-9);
        assert!((Potential::between(Some(&u), Some(&v)) - 132.0).abs() < 1e-9);
        // 16.7 Hz against 50 Hz: not synchronous, voltages to earth add.
        let mut l1_50 = l1;
        l1_50.frequency_hz = Some(50.0);
        let d = Potential::between(Some(&u), Some(&l1_50));
        assert!((d - (66.0 + 380.0 / 3f64.sqrt())).abs() < 1e-9);
        // A set angle: L2 at +120° instead of −120° gives the same 380 kV.
        let mut turned = three.clone();
        turned.phases[1].angle_deg = Some(120.0);
        let t2 = potential(&turned, 1);
        assert!((Potential::between(Some(&l1), Some(&t2)) - 380.0).abs() < 1e-9);
        // DC bipole ±500 kV: 1000 kV between the poles; metallic return 0.
        let dc = system(SystemKind::Dc, 500.0, &["+", "-", "MR"]);
        let (p, n, mr) = (potential(&dc, 0), potential(&dc, 1), potential(&dc, 2));
        assert_eq!(Potential::between(Some(&p), Some(&n)), 1000.0);
        assert_eq!(mr.to_earth_kv(), 0.0);
    }

    fn example() -> Line {
        Line::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/synthetic-line/synthetic-line.ohl.json"),
        )
        .unwrap()
    }

    #[test]
    fn conductor_paths_follow_jumpers() {
        let mut line = example();
        // The branch S3 is joined to S1 by the jumper at T3.
        let mut paths = conductor_paths(&line);
        paths.sort();
        assert_eq!(
            paths,
            [
                vec!["S1".to_owned(), "S3".to_owned()],
                vec!["S2".to_owned()]
            ]
        );
        // S3 names no system: it carries S1's phase L1 of ex220.
        let phases = line.section_phases().unwrap();
        assert_eq!(phases["S3"], phases["S1"]);
        assert_eq!(phases["S1"], Some((0, 0)));
        assert_eq!(phases["S2"], Some((0, 1)));
        let pot = line.potentials().unwrap();
        let between = Potential::between(pot["S1"].as_ref(), pot["S2"].as_ref());
        assert!((between - 220.0).abs() < 1e-9);
        // A contradiction on the path is an error naming both sections.
        line.sections[2].system = Some("ex220".into());
        line.sections[2].phase_label = "L2".into();
        let e = line.validate().unwrap_err().to_string();
        assert!(
            e.contains("S1") && e.contains("S3") && e.contains("joined"),
            "{e}"
        );
        // Unknown system or phase.
        line.sections[2].system = Some("nope".into());
        assert!(
            line.validate()
                .unwrap_err()
                .to_string()
                .contains("unknown system")
        );
        line.sections[2].system = None;
        line.sections[0].phase_label = "L9".into();
        assert!(
            line.validate()
                .unwrap_err()
                .to_string()
                .contains("no phase \"L9\"")
        );
        // Without the jumper, S3 is on its own path and earthed.
        let mut line = example();
        line.jumpers.clear();
        assert_eq!(line.section_phases().unwrap()["S3"], None);
    }

    #[test]
    fn systems_are_checked() {
        let mut s = system(SystemKind::Ac, 220.0, &["L1", "L1"]);
        assert!(s.validate().unwrap_err().contains("duplicate"));
        s = system(SystemKind::Dc, 500.0, &["+"]);
        s.frequency_hz = Some(50.0);
        assert!(s.validate().is_err());
        s = system(SystemKind::Ac, 220.0, &["L1"]);
        s.phases[0].polarity = Some(1);
        assert!(s.validate().is_err());
        s = system(SystemKind::Dc, 500.0, &["+"]);
        s.phases[0].polarity = Some(2);
        assert!(s.validate().is_err());
        assert!(system(SystemKind::Ac, 0.0, &["L1"]).validate().is_err());
        // An operating current: ≥ 0 A (0 is allowed: a circuit switched
        // off); negative or not a number refused.
        s = system(SystemKind::Ac, 220.0, &["L1", "L2", "L3"]);
        s.current_a = Some(0.0);
        assert!(s.validate().is_ok());
        s.current_a = Some(-5.0);
        assert!(s.validate().unwrap_err().contains("operating current"));
        s.current_a = Some(f64::NAN);
        assert!(s.validate().is_err());
    }

    #[test]
    fn each_section_takes_its_systems_current() {
        let mut line = example();
        // None given: no current anywhere.
        assert!(line.section_currents().is_empty());
        line.systems[0].current_a = Some(900.0);
        let c = line.section_currents();
        // S3 carries S1's phase through the jumper: the same system.
        assert_eq!(c.get("S1"), Some(&900.0));
        assert_eq!(c.get("S2"), Some(&900.0));
        assert_eq!(c.get("S3"), Some(&900.0));
        assert_eq!(line.system_current("ex220"), Some(900.0));
        assert_eq!(line.system_current("nope"), None);
    }
}
