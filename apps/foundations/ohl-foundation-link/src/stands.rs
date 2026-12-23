// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a structure stands on, beside feet that do not move (2026-12-23, in
//! active development): feet that were measured to have moved
//! ([`FootMovements`], a file of its own for a structure that is in no
//! line). Its load cases are solved with the movement and without.

use ohl_foundation_model::problem::Problem;
use ohl_structure_loads::PlacedFeet;
use serde::{Deserialize, Serialize};

/// `format` of a file of foot movements.
pub const MOVEMENTS_FILE_FORMAT: &str = "ohl-foot-movements";
/// Newest format version read.
pub const MOVEMENTS_FILE_VERSION: u32 = 1;

/// What the measured movements are counted from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Since {
    /// From where the feet stood when the structure was erected: they strain
    /// it.
    #[default]
    Erection,
    /// From where they were meant to stand, and they stood off that before
    /// the structure was bolted together: it was fitted to them, and is not
    /// strained.
    Bolting,
    /// From a first survey some time after: what they moved before is not
    /// known.
    FirstSurvey,
}

/// The measured movements of the feet of a structure that is in no line
/// (TOML, `.ohlfm`): of a place, not of a foundation type.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FootMovements {
    /// `"ohl-foot-movements"`.
    pub format: String,
    /// Format version.
    pub version: u32,
    /// Whose feet, in words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub structure: String,
    /// What they are counted from.
    #[serde(default)]
    pub since: Since,
    /// The load case the structure stood under when they were measured
    /// (none: its own weight alone).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surveyed_under: Option<String>,
    /// The movements, as a line keeps them (`foot_movements`): m and
    /// degrees, x right of the line, y ahead, z up; of each foot's steel, or
    /// of the point in `measured_at`.
    pub movements: PlacedFeet,
    /// The feet measured on their concrete, and where (a foot not here:
    /// measured on the steel).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub measured_at: Vec<MeasuredAt>,
}

/// The point measured on a foot's concrete.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeasuredAt {
    /// The foot, as the movements name it.
    pub joint: String,
    /// From the foot's joint, m: x right of the line, y ahead, z up.
    pub point: [f64; 3],
}

impl FootMovements {
    /// None measured yet.
    pub fn new(structure: &str) -> Self {
        Self {
            format: MOVEMENTS_FILE_FORMAT.into(),
            version: MOVEMENTS_FILE_VERSION,
            structure: structure.into(),
            ..Self::default()
        }
    }

    /// Parses and checks a file.
    pub fn parse(text: &str) -> Result<Self, String> {
        let m: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        ohl_core::files::check_header(
            Some(&m.format),
            Some(m.version),
            MOVEMENTS_FILE_FORMAT,
            MOVEMENTS_FILE_VERSION,
            "foot movements",
        )?;
        m.check()?;
        Ok(m)
    }

    /// Whether nothing in it is a problem.
    pub fn check(&self) -> Result<(), String> {
        (self.problems().first()).map_or(Ok(()), |p| Err(p.to_string()))
    }

    /// All its values that cannot be: every value has to be a number, every
    /// foot given once, and every point measured one of a foot that moved.
    pub fn problems(&self) -> Vec<Problem> {
        let mut out = Vec::new();
        let mut say = |at: String, of: String, text: &str| {
            out.push(Problem {
                at,
                with: Vec::new(),
                of,
                text: text.to_owned(),
            });
        };
        let feet = &self.movements.feet;
        if feet.is_empty() {
            say("movements.feet".into(), String::new(), "no foot has moved");
        }
        for (k, f) in feet.iter().enumerate() {
            let way = |key: &str| format!("movements.feet.{k}.{key}");
            let of = format!("foot {}", f.joint);
            if f.joint.trim().is_empty() {
                say(way("joint"), String::new(), "a foot without a name");
            } else if feet[..k].iter().any(|g| g.joint == f.joint) {
                say(way("joint"), of.clone(), "given twice");
            }
            for (key, all) in [
                ("translation", &f.translation[..]),
                ("tilt_deg", &f.tilt_deg[..]),
            ] {
                if !all.iter().all(|v| v.is_finite()) {
                    say(way(key), of.clone(), "not a number");
                }
            }
        }
        for (k, m) in self.measured_at.iter().enumerate() {
            let way = |key: &str| format!("measured_at.{k}.{key}");
            let of = format!("the point measured on foot {}", m.joint);
            if m.joint == ohl_structure_link::giving::ALL_FEET {
                say(
                    way("joint"),
                    of.clone(),
                    "a point is of one foot, not of all",
                );
            } else if !feet.iter().any(|f| f.joint == m.joint) {
                say(
                    way("joint"),
                    of.clone(),
                    "no movement of this foot is given",
                );
            } else if self.measured_at[..k].iter().any(|n| n.joint == m.joint) {
                say(way("joint"), of.clone(), "given twice");
            }
            if !m.point.iter().all(|v| v.is_finite()) {
                say(way("point"), of, "not a number");
            }
        }
        out
    }

    /// The file's text.
    pub fn to_toml(&self) -> Result<String, String> {
        self.check()?;
        toml::to_string_pretty(self).map_err(|e| e.to_string())
    }

    /// The movements of the steel feet that strain the structure; none:
    /// nothing does. The foot stands off the point measured by −r, and moves
    /// with it as one stiff body: t + θ × (−r).
    pub fn of_the_steel(&self) -> Option<PlacedFeet> {
        if self.since == Since::Bolting {
            return None;
        }
        let mut out = self.movements.clone();
        for f in &mut out.feet {
            if let Some(m) = self.measured_at.iter().find(|m| m.joint == f.joint) {
                let back = m.point.map(|v| 0.0 - v);
                f.translation = ohl_structure_link::giving::one_body(f.displacement(), back);
            }
        }
        out.feet.retain(|f| f.displacement() != [0.0; 6]);
        (!out.feet.is_empty()).then_some(out)
    }

    /// What has to be said of them.
    pub(crate) fn notes(&self) -> Vec<String> {
        let mut out = Vec::new();
        match self.since {
            Since::Erection => {}
            Since::Bolting => out.push(FITTED.to_owned()),
            Since::FirstSurvey => out.push(BEFORE.to_owned()),
        }
        if !self.measured_at.is_empty() && self.since != Since::Bolting {
            out.push(ON_CONCRETE.to_owned());
        }
        out
    }
}

const FITTED: &str = "the feet stood off their places before the structure was bolted together: it \
     was fitted to them, and those movements put no force in it; they are not in its loads";

const BEFORE: &str = "NOT ON THE SAFE SIDE: the feet's movements are counted from a first survey. \
     Left out: what they moved between the erection and that survey. Why it can be unsafe: it \
     strains the structure as much as what was measured. What makes it safe: the feet's places \
     against each other as built, from the drawings or by measuring the members' lengths";

const ON_CONCRETE: &str = "NOT ON THE SAFE SIDE: feet measured on their concrete: the steel is \
     taken to have moved with it as one stiff body. Left out: a leg that slips in its concrete. \
     Why it can be unsafe: that foot then stands somewhere else. What makes it safe: measuring on \
     the steel";

/// Said with measured movements, whoever measured them.
pub const RESISTANCE_LEFT: &str = "NOT ON THE SAFE SIDE: the foundation is calculated with the full \
     strength of its ground though it has moved. Left out: what a slip took of it. Why it can be \
     unsafe: ground that has slipped or been loosened can hold less a second time. What makes it \
     safe: a strength found after the movement, or a load test on the moved foundation";

/// The same, wherever movements are given.
pub const CREEP: &str = "Creeping ground: only the measured movement is in. It can go on after the \
     survey.";

/// Said where a structure stands on feet that move.
pub const WIRES: &str = "NOT ON THE SAFE SIDE: the wires' loads are those on a structure that has \
     not moved. Left out: what its lean and settlement do to the wires. A dead end that leans the \
     way its wires pull slackens them, and its own load gets smaller; a structure between two \
     spans slackens the wires on one side and tightens them on the other; one that leans against \
     the pull tightens them. In every case the sag changes, so clearances to the ground and to the \
     sides can get worse, and the neighbouring structures take over what this one gives up. What \
     makes it safe: the line solved again with this structure on its moved feet";

/// What a structure stands on, beside feet that do not move.
#[derive(Clone, Copy, Default)]
pub struct Stands<'a> {
    /// Its feet as measured, for a structure in no line (one in a line has
    /// them there).
    pub moved: Option<&'a FootMovements>,
}

/// The names of a case's solves with and without the measured movements.
pub(crate) const ON_MOVED: &str = "on its moved feet";
/// The second.
pub(crate) const NOT_MOVED: &str = "without the foot movements";
