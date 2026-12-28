// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The recipes: `[[load_case]]` with its parts (`[[load_case.line]]`,
//! `[load_case.structure]`, [`crate::parts`]) and its loads in the older
//! form (`[[load_case.load]]`), in a structure file or a structure
//! load-case file.

use std::collections::BTreeSet;
use std::path::Path;

use ohl_core::units::{Force, Stress};
use ohl_structures::StructureType;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::parts::{BodyWindLoad, LineForces, OwnLoads, PART_BLOCK};
use crate::pulls::WirePull;

/// `format` of a structure load-case file.
pub const STRUCTURE_LOAD_CASE_FILE_FORMAT: &str = "ohl-structure-load-cases";
/// Newest format version read. Version 5 (2026-12-22) adds one wire's
/// share and direction of its pull (`[[load_case.pull]]`,
/// [`WirePull`]) and a wind on the body whose pressure includes the
/// body's shape (`includes_shape`, `lee`, `above` of
/// `[[load_case.structure.wind]]`). Version 4 (decided 2026-11-10) adds the
/// shares of the back and ahead spans' pull a case's line forces take
/// (`back`, `ahead` of `[[load_case.line]]`, percent) and the line
/// quantities of those pulls (`pull_back_transverse`, …). Version 3 adds a case's two parts
/// (decided 2026-10-25): line forces (`[[load_case.line]]`) and loads on the
/// structure itself (`[load_case.structure]`). Version 2 adds the line
/// quantities `structure_wind` and `structure_wind_factored` (a surface
/// load taking the line case's wind on the structure body). A file is
/// written at the lowest version its cases need ([`written_version`]).
pub const STRUCTURE_LOAD_CASE_FILE_VERSION: u32 = 5;
/// File extension of structure load-case files.
pub const STRUCTURE_LOAD_CASE_FILE_EXTENSION: &str = "ohlslc";
/// The case today's `[[load]]` (nodal forces) is read as.
pub const MODEL_CASE: &str = "model";

fn one() -> f64 {
    1.0
}

fn is_one(x: &f64) -> bool {
    *x == 1.0
}

/// A value the line gives at a point of the placed structure, in one of
/// the line's load cases. Forces in the structure's axes (transverse to
/// the right, longitudinal ahead, vertical down), N — except the two
/// structure wind pressures (Pa), which act on members as a surface load
/// ([`LineQuantity::is_pressure`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LineQuantity {
    /// The wires' and strings' force across the line, unfactored.
    Transverse,
    /// Along the line, unfactored.
    Longitudinal,
    /// Down, unfactored.
    Vertical,
    /// Across the line, factored by the line's load case.
    TransverseFactored,
    /// Along the line, factored.
    LongitudinalFactored,
    /// Down, factored.
    VerticalFactored,
    /// The wire tension in the back span.
    TensionBack,
    /// The wire tension in the ahead span.
    TensionAhead,
    /// The larger of the two.
    TensionMax,
    /// The wind on the wires, across the line.
    WireWind,
    /// The ice on the wires, down.
    Ice,
    /// The wind pressure on the structure's own body in the line's case,
    /// Pa, unfactored (the case's `[case.structure]` pressure, else its
    /// weather case's): a surface load on members, blowing as the line
    /// case's wind unless a direction is given.
    StructureWind,
    /// The same times the case's structure wind factor (its
    /// `[case.structure]` factor, else its transverse factor): the
    /// pressure the line's own structure checks put on the body.
    StructureWindFactored,
    /// The horizontal pull of the wires' back spans on the point, along
    /// each span, its part across the line (to the right), unfactored
    /// (line-values file version 6, 2026-11-10): a share of `transverse`,
    /// not a force added to it. "Back": the span before the point in its
    /// section's order of points; a section starting there has none (0).
    PullBackTransverse,
    /// The same, its part along the line (ahead positive: a back span on
    /// a straight line pulls back, negative).
    PullBackLongitudinal,
    /// The pull of the ahead spans (the span after the point in its
    /// section's order), its part across the line.
    PullAheadTransverse,
    /// The same, its part along the line.
    PullAheadLongitudinal,
}

impl LineQuantity {
    /// Every quantity.
    pub const ALL: [Self; 17] = [
        Self::Transverse,
        Self::Longitudinal,
        Self::Vertical,
        Self::TransverseFactored,
        Self::LongitudinalFactored,
        Self::VerticalFactored,
        Self::TensionBack,
        Self::TensionAhead,
        Self::TensionMax,
        Self::WireWind,
        Self::Ice,
        Self::StructureWind,
        Self::StructureWindFactored,
        Self::PullBackTransverse,
        Self::PullBackLongitudinal,
        Self::PullAheadTransverse,
        Self::PullAheadLongitudinal,
    ];

    /// The spans' pulls a line forces' `back` share scales: transverse,
    /// longitudinal.
    pub const PULL_BACK: [Self; 2] = [Self::PullBackTransverse, Self::PullBackLongitudinal];
    /// The spans' pulls a line forces' `ahead` share scales.
    pub const PULL_AHEAD: [Self; 2] = [Self::PullAheadTransverse, Self::PullAheadLongitudinal];

    /// The name in files.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Transverse => "transverse",
            Self::Longitudinal => "longitudinal",
            Self::Vertical => "vertical",
            Self::TransverseFactored => "transverse_factored",
            Self::LongitudinalFactored => "longitudinal_factored",
            Self::VerticalFactored => "vertical_factored",
            Self::TensionBack => "tension_back",
            Self::TensionAhead => "tension_ahead",
            Self::TensionMax => "tension_max",
            Self::WireWind => "wire_wind",
            Self::Ice => "ice",
            Self::StructureWind => "structure_wind",
            Self::StructureWindFactored => "structure_wind_factored",
            Self::PullBackTransverse => "pull_back_transverse",
            Self::PullBackLongitudinal => "pull_back_longitudinal",
            Self::PullAheadTransverse => "pull_ahead_transverse",
            Self::PullAheadLongitudinal => "pull_ahead_longitudinal",
        }
    }

    /// From its name in files.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|q| q.as_str() == name)
    }

    /// A pressure on the structure body (Pa, a surface load on members),
    /// not a force at a point.
    pub fn is_pressure(self) -> bool {
        matches!(self, Self::StructureWind | Self::StructureWindFactored)
    }

    /// The horizontal pull of the back or ahead spans (line-values file
    /// version 6; a structure load-case file naming one is version 4).
    pub fn is_span_pull(self) -> bool {
        matches!(
            self,
            Self::PullBackTransverse
                | Self::PullBackLongitudinal
                | Self::PullAheadTransverse
                | Self::PullAheadLongitudinal
        )
    }

    /// A wire tension (acts along the line, towards its span).
    pub fn is_tension(self) -> bool {
        matches!(
            self,
            Self::TensionBack | Self::TensionAhead | Self::TensionMax
        )
    }

    /// Where it acts without a direction: its own axis of the table
    /// (0 transverse, 1 longitudinal, 2 vertical down), signed as given.
    pub(crate) fn axis(self) -> usize {
        match self {
            Self::Transverse
            | Self::TransverseFactored
            | Self::WireWind
            | Self::StructureWind
            | Self::StructureWindFactored
            | Self::PullBackTransverse
            | Self::PullAheadTransverse => 0,
            Self::Longitudinal
            | Self::LongitudinalFactored
            | Self::TensionBack
            | Self::TensionAhead
            | Self::TensionMax
            | Self::PullBackLongitudinal
            | Self::PullAheadLongitudinal => 1,
            Self::Vertical | Self::VerticalFactored | Self::Ice => 2,
        }
    }
}

/// A direction in the structure's axes (x right of the line, y ahead,
/// z up). Written `x`, `-x`, `y`, `-y`, `z`, `-z`; read also as `right`,
/// `left`, `ahead`, `back`, `up`, `down` (and `+x`…).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub enum Direction {
    /// +x, to the right of the line.
    Right,
    /// −x.
    Left,
    /// +y, ahead.
    Ahead,
    /// −y.
    Back,
    /// +z.
    Up,
    /// −z.
    Down,
}

impl Direction {
    /// The name in files.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Right => "x",
            Self::Left => "-x",
            Self::Ahead => "y",
            Self::Back => "-y",
            Self::Up => "z",
            Self::Down => "-z",
        }
    }

    /// The unit vector in the table's axes (transverse, longitudinal,
    /// vertical down).
    pub fn table_vector(self) -> [f64; 3] {
        match self {
            Self::Right => [1.0, 0.0, 0.0],
            Self::Left => [-1.0, 0.0, 0.0],
            Self::Ahead => [0.0, 1.0, 0.0],
            Self::Back => [0.0, -1.0, 0.0],
            Self::Up => [0.0, 0.0, -1.0],
            Self::Down => [0.0, 0.0, 1.0],
        }
    }
}

impl TryFrom<String> for Direction {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        Ok(match s.trim() {
            "x" | "+x" | "right" => Self::Right,
            "-x" | "left" => Self::Left,
            "y" | "+y" | "ahead" => Self::Ahead,
            "-y" | "back" => Self::Back,
            "z" | "+z" | "up" => Self::Up,
            "-z" | "down" => Self::Down,
            other => {
                return Err(format!(
                    "direction \"{other}\": x, -x, y, -y, z or -z (structure axes: x right, y ahead, z up)"
                ));
            }
        })
    }
}

impl From<Direction> for String {
    fn from(d: Direction) -> Self {
        d.as_str().to_owned()
    }
}

/// A side of the structure along the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// Towards the ahead span (+y).
    Ahead,
    /// Towards the back span (−y).
    Back,
}

impl Side {
    /// The name in files.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ahead => "ahead",
            Self::Back => "back",
        }
    }

    /// The direction it points to.
    pub fn direction(self) -> Direction {
        match self {
            Self::Ahead => Direction::Ahead,
            Self::Back => Direction::Back,
        }
    }
}

/// Which points or members: `"all"`, or a list of labels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    /// Every one.
    All,
    /// These, by label (points) or id (members).
    These(Vec<String>),
}

impl<'de> Deserialize<'de> for Pick {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Given {
            Text(String),
            List(Vec<String>),
        }
        match Given::deserialize(d)? {
            Given::Text(t) if t == "all" => Ok(Self::All),
            Given::Text(t) => Err(serde::de::Error::custom(format!(
                "\"{t}\": give \"all\" or a list of labels"
            ))),
            Given::List(v) => Ok(Self::These(v)),
        }
    }
}

impl Serialize for Pick {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::All => s.serialize_str("all"),
            Self::These(v) => v.serialize(s),
        }
    }
}

/// A share: a number (0.4) or a percentage (`"40 %"`).
fn de_share<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Given {
        Number(f64),
        Text(String),
    }
    Ok(match Option::<Given>::deserialize(d)? {
        None => None,
        Some(Given::Number(x)) => Some(x),
        Some(Given::Text(t)) => Some(parse_share(&t).map_err(serde::de::Error::custom)?),
    })
}

/// `"40 %"` or `"0.4"` as 0.4.
pub(crate) fn parse_share(t: &str) -> Result<f64, String> {
    let t = t.trim();
    let bad = || format!("share \"{t}\": a number (0.4) or a percentage (\"40 %\")");
    match t.strip_suffix('%') {
        Some(p) => p
            .trim()
            .parse::<f64>()
            .map(|x| x / 100.0)
            .map_err(|_| bad()),
        None => t.parse().map_err(|_| bad()),
    }
}

fn ser_force<S: Serializer>(v: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
    match v {
        Some(x) => s.serialize_str(&format!("{x} N")),
        None => s.serialize_none(),
    }
}

fn ser_pressure<S: Serializer>(v: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
    match v {
        Some(x) => s.serialize_str(&format!("{x} Pa")),
        None => s.serialize_none(),
    }
}

/// One load of a load case: what, how, where.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LoadRecipe {
    /// What: a value the line gives…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<LineQuantity>,
    /// …or a force of the case itself, N (needs a direction)…
    #[serde(
        default,
        deserialize_with = "ohl_core::units::si::de_opt::<_, Force>",
        serialize_with = "ser_force",
        skip_serializing_if = "Option::is_none"
    )]
    pub value: Option<f64>,
    /// …or a pressure on the members' area, Pa (a surface load; needs
    /// members and a direction). (A pressure the line gives is a `what`:
    /// `structure_wind`, `structure_wind_factored`.)
    #[serde(
        default,
        deserialize_with = "ohl_core::units::si::de_opt::<_, Stress>",
        serialize_with = "ser_pressure",
        skip_serializing_if = "Option::is_none"
    )]
    pub pressure: Option<f64>,
    /// The line's load case giving the value (default: the case's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_case: Option<String>,
    /// Factor.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub factor: f64,
    /// One-sided share (0.4 or `"40 %"`), acting on `side` only.
    #[serde(
        default,
        deserialize_with = "de_share",
        skip_serializing_if = "Option::is_none"
    )]
    pub one_sided: Option<f64>,
    /// The side it acts on: points whose strain strings point to the other
    /// side are left out; a tension acts towards it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<Side>,
    /// Direction (default: the value's own axis; a tension towards its
    /// span or `side`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<Direction>,
    /// Points or wire points, by label, or `"all"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Pick>,
    /// Or the points carrying these sets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sets: Vec<u32>,
    /// Or the points carrying these phases (phase labels of the line).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phases: Vec<String>,
    /// Members, by id, or `"all"` (surface loads).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub members: Option<Pick>,
    /// A note (free text).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

impl Default for LoadRecipe {
    fn default() -> Self {
        Self {
            what: None,
            value: None,
            pressure: None,
            line_case: None,
            factor: 1.0,
            one_sided: None,
            side: None,
            direction: None,
            points: None,
            sets: Vec::new(),
            phases: Vec::new(),
            members: None,
            note: String::new(),
        }
    }
}

impl LoadRecipe {
    /// Checks that it says one what, a where, and a direction where one
    /// is needed.
    pub fn check(&self) -> Result<(), String> {
        let whats = [
            self.what.is_some(),
            self.value.is_some(),
            self.pressure.is_some(),
        ];
        if whats.iter().filter(|x| **x).count() != 1 {
            return Err("give one of what, value or pressure".into());
        }
        let on_points = self.points.is_some() || !self.sets.is_empty() || !self.phases.is_empty();
        let line_pressure = self.what.is_some_and(LineQuantity::is_pressure);
        match (
            self.pressure.is_some() || line_pressure,
            self.members.is_some(),
        ) {
            (true, false) if line_pressure => {
                return Err(format!(
                    "{} is a pressure: it needs members (a surface load)",
                    self.what.map_or("", LineQuantity::as_str)
                ));
            }
            (true, false) => return Err("a pressure needs members".into()),
            (false, true) => {
                return Err("members take a pressure or structure_wind (a surface load)".into());
            }
            (true, true) if on_points || self.side.is_some() => {
                return Err(
                    "a surface load is on members, not points, sets, phases or a side".into(),
                );
            }
            (false, false) if !on_points => {
                return Err("say where: points (\"all\" or labels), sets or phases".into());
            }
            _ => {}
        }
        if (self.value.is_some() || self.pressure.is_some()) && self.direction.is_none() {
            return Err("a value or pressure needs a direction".into());
        }
        if self.what == Some(LineQuantity::TensionMax)
            && self.direction.is_none()
            && self.side.is_none()
        {
            return Err("tension_max needs a direction or a side".into());
        }
        if !self.factor.is_finite() {
            return Err(format!("factor {}", self.factor));
        }
        if let Some(s) = self.one_sided {
            if !(s > 0.0 && s <= 1.0) {
                return Err(format!("one_sided {s}: above 0, at most 1 (100 %)"));
            }
            if self.side.is_none() {
                return Err("one_sided needs a side".into());
            }
        }
        for (what, v) in [("value", self.value), ("pressure", self.pressure)] {
            if v.is_some_and(|v| !v.is_finite()) {
                return Err(format!("{what} not a number"));
            }
        }
        Ok(())
    }

    /// Factor × one-sided share.
    pub fn scale(&self) -> f64 {
        self.factor * self.one_sided.unwrap_or(1.0)
    }
}

/// A load case of a structure: its strength factor and its parts — line
/// forces ([`LineForces`]), loads on the structure itself ([`OwnLoads`])
/// — and its loads in the older form ([`LoadRecipe`]: what, how, where)
/// with the older factor on the structure's self-weight.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LoadCaseRecipe {
    /// Unique name.
    pub name: String,
    /// What it stands for (several lines).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The line's load case giving the older loads' line values (a load
    /// may name another).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_case: Option<String>,
    /// Strength (resistance) factor of the checks.
    #[serde(default = "one")]
    pub strength: f64,
    /// Factor on the structure's self-weight (0: none), the older form:
    /// `[load_case.structure] self_weight`, when given, is the case's
    /// ([`LoadCaseRecipe::self_weight_factor`]; this one must then be 1).
    #[serde(default = "one")]
    pub self_weight: f64,
    /// Line forces (part 1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub line: Vec<LineForces>,
    /// The wires whose pull is not taken whole along the wire (version 5).
    #[serde(rename = "pull", default, skip_serializing_if = "Vec::is_empty")]
    pub pulls: Vec<WirePull>,
    /// Loads on the structure itself (part 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structure: Option<OwnLoads>,
    /// The wires not strung yet and whether their strings hang there, of a
    /// case a design code's plugin made for a building stage (2026-12-28).
    /// Never in a load case's file: one written by hand turns points off
    /// ([`LineForces::off`]). None: not said, the strings count as hung.
    #[serde(skip)]
    pub unstrung: Option<Unstrung>,
    /// The loads in the older form.
    #[serde(rename = "load", default, skip_serializing_if = "Vec::is_empty")]
    pub loads: Vec<LoadRecipe>,
}

/// Wire sets that are not strung yet in a load case.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Unstrung {
    /// The sets.
    pub sets: Vec<u32>,
    /// Whether their strings, counterweights and posts hang there already.
    pub hung: bool,
}

impl LoadCaseRecipe {
    /// A case without loads.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            description: String::new(),
            line_case: None,
            strength: 1.0,
            self_weight: 1.0,
            line: Vec::new(),
            pulls: Vec::new(),
            structure: None,
            unstrung: None,
            loads: Vec::new(),
        }
    }

    /// The factor on the structure's self-weight: `[load_case.structure]
    /// self_weight` when given, else the case's `self_weight` (default 1).
    pub fn self_weight_factor(&self) -> f64 {
        self.structure
            .as_ref()
            .and_then(|s| s.self_weight)
            .unwrap_or(self.self_weight)
    }

    /// It uses the parts of version 3 (line forces, loads on the
    /// structure itself).
    pub fn has_parts(&self) -> bool {
        !self.line.is_empty() || self.structure.is_some()
    }

    /// It needs version 4: line forces taking a share of the back or
    /// ahead spans' pull, or an older load taking one of those pulls.
    pub fn uses_span_pulls(&self) -> bool {
        self.line.iter().any(LineForces::uses_span_shares)
            || self
                .loads
                .iter()
                .any(|l| l.what.is_some_and(LineQuantity::is_span_pull))
    }

    /// It needs version 5: a wire's own share or direction of its pull,
    /// or a wind on the body whose pressure includes the body's shape.
    pub fn uses_wire_pulls_or_shape(&self) -> bool {
        !self.pulls.is_empty()
            || self
                .structure
                .iter()
                .flat_map(|s| &s.wind)
                .any(BodyWindLoad::is_of_version_5)
    }

    /// The case as the TOML text of its `[[load_case]]` table (its keys at
    /// the top: `name`, `[[line]]`, `[structure]`, `[[load]]`, …), loads on
    /// the structure itself with nothing in them left out — what an edit
    /// writes into the file, key by key.
    pub fn to_toml(&self) -> String {
        let mut c = self.clone();
        if c.structure.as_ref().is_some_and(OwnLoads::is_empty) {
            c.structure = None;
        }
        toml::to_string(&c).expect("recipes are plain tables")
    }

    /// Checks the factors, the parts and every load.
    pub fn check(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("a load case without a name".into());
        }
        if !(self.strength.is_finite() && self.strength > 0.0) {
            return Err(format!(
                "load case {}: strength {} (above 0)",
                self.name, self.strength
            ));
        }
        if !(self.self_weight.is_finite() && self.self_weight >= 0.0) {
            return Err(format!(
                "load case {}: self_weight {} (0 or more)",
                self.name, self.self_weight
            ));
        }
        if self
            .structure
            .as_ref()
            .is_some_and(|s| s.self_weight.is_some())
            && self.self_weight != 1.0
        {
            return Err(format!(
                "load case {}: the self weight is given twice (self_weight = {} on the case and \
                 in [load_case.structure]): give it in [load_case.structure] only",
                self.name, self.self_weight
            ));
        }
        for (part, n) in [("load", self.loads.len()), ("line", self.line.len())] {
            if n >= PART_BLOCK {
                return Err(format!(
                    "load case {}: at most {} {part} tables",
                    self.name,
                    PART_BLOCK - 1
                ));
            }
        }
        for (k, l) in self.line.iter().enumerate() {
            l.check()
                .map_err(|e| format!("load case {}, line {}: {e}", self.name, k + 1))?;
        }
        crate::pulls::check(&self.pulls, &self.line)
            .map_err(|e| format!("load case {}: {e}", self.name))?;
        if let Some(s) = &self.structure {
            s.check()
                .map_err(|e| format!("load case {}: {e}", self.name))?;
        }
        for (k, l) in self.loads.iter().enumerate() {
            l.check()
                .map_err(|e| format!("load case {}, load {}: {e}", self.name, k + 1))?;
        }
        Ok(())
    }
}

/// The version a structure load-case file holding `cases` is written at:
/// 5 when a case gives a wire's own pull or a body wind including the
/// shape, else 4 when a case takes a share of the spans' pull (`back`, `ahead`, or a
/// load of a `pull_…` quantity), else
/// 3 when a case has the parts (line forces, loads on the structure
/// itself), else 2 when a load takes a structure wind of the line, else 1.
pub fn written_version(cases: &[LoadCaseRecipe]) -> u32 {
    if cases.iter().any(LoadCaseRecipe::uses_wire_pulls_or_shape) {
        5
    } else if cases.iter().any(LoadCaseRecipe::uses_span_pulls) {
        4
    } else if cases.iter().any(LoadCaseRecipe::has_parts) {
        3
    } else if cases
        .iter()
        .flat_map(|c| &c.loads)
        .any(|l| l.what.is_some_and(LineQuantity::is_pressure))
    {
        2
    } else {
        1
    }
}

/// Checks a list of cases: each, and their names unique.
pub(crate) fn check_cases(cases: &[LoadCaseRecipe]) -> Result<(), String> {
    let mut names = BTreeSet::new();
    for c in cases {
        c.check()?;
        if !names.insert(c.name.as_str()) {
            return Err(format!("load case \"{}\" is defined twice", c.name));
        }
    }
    Ok(())
}

/// A structure load-case file (`.ohlslc`): the recipes on their own, for
/// export and import.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StructureLoadCases {
    /// `"ohl-structure-load-cases"` (optional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Format version (optional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    /// Name of the set.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The cases.
    #[serde(rename = "load_case", default)]
    pub cases: Vec<LoadCaseRecipe>,
}

impl StructureLoadCases {
    /// The cases, with this format's header at the lowest version they
    /// need ([`written_version`]; an older program still reads it).
    pub fn new(name: &str, cases: Vec<LoadCaseRecipe>) -> Self {
        Self {
            format: Some(STRUCTURE_LOAD_CASE_FILE_FORMAT.into()),
            version: Some(written_version(&cases)),
            name: name.to_owned(),
            cases,
        }
    }

    /// Parses and checks a file.
    pub fn parse(text: &str) -> Result<Self, String> {
        let set: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        ohl_core::files::check_header(
            set.format.as_deref(),
            set.version,
            STRUCTURE_LOAD_CASE_FILE_FORMAT,
            STRUCTURE_LOAD_CASE_FILE_VERSION,
            "structure load case",
        )?;
        check_cases(&set.cases)?;
        Ok(set)
    }

    /// Reads a file.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The file's text (values with their units).
    pub fn to_toml(&self) -> String {
        toml::to_string(self).expect("recipes are plain tables")
    }

    /// The `[[load_case]]` tables of a structure file, read and checked
    /// (a case named `model` is refused when the file also has `[[load]]`,
    /// which is read as that case).
    pub fn from_structure(structure: &StructureType) -> Result<Vec<LoadCaseRecipe>, String> {
        let cases = structure
            .load_cases
            .iter()
            .enumerate()
            .map(|(k, t)| {
                toml::Value::Table(t.clone())
                    .try_into::<LoadCaseRecipe>()
                    .map_err(|e| format!("load_case {}: {}", k + 1, e.to_string().trim()))
            })
            .collect::<Result<Vec<_>, String>>()?;
        check_cases(&cases)?;
        if !structure.loads.is_empty() && cases.iter().any(|c| c.name == MODEL_CASE) {
            return Err(format!(
                "load case \"{MODEL_CASE}\": the name of the [[load]] tables' case"
            ));
        }
        Ok(cases)
    }

    /// The cases as `[[load_case]]` tables, to keep in a structure file;
    /// for the tests.
    #[cfg(test)]
    pub fn to_tables(cases: &[LoadCaseRecipe]) -> Vec<toml::Table> {
        cases
            .iter()
            .map(|c| toml::Table::try_from(c).expect("recipes are plain tables"))
            .collect()
    }
}
