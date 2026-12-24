// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a structure puts on its foundations (`ohl-support-loads`, JSON):
//! per load case the force and the moment of every foot, all of one solve.
//!
//! **Whole load cases, never single actions added up** (decided
//! 2026-12-22): a structure with second-order effects and members that
//! only take tension answers a combination differently than its parts. A
//! norm plugin names the cases its checks need, with their factors; the
//! structure is solved for them.
//!
//! **Never an envelope**: the feet of a case belong together, and the
//! largest value of each component hides a pull the other way. A case
//! solved in two ways (with and without the joint options) is two cases
//! here, told apart by [`CaseLoads::solve`].
//!
//! **Nothing lost silently**: a case the structure could not be solved for
//! stays in the file with why ([`SupportLoads::failed`]), and a case with
//! loads missing says which ([`CaseLoads::incomplete`]). A result over the
//! cases of either is not complete.

use serde::{Deserialize, Serialize};

/// `format` of a file of support loads.
pub const LOADS_FILE_FORMAT: &str = "ohl-support-loads";
/// Newest format version read.
pub const LOADS_FILE_VERSION: u32 = 1;

/// The loads of one structure on its foundations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupportLoads {
    /// `"ohl-support-loads"`.
    pub format: String,
    /// Format version.
    pub version: u32,
    /// The program that wrote it.
    pub software: String,
    /// The structure: its id in the line, or its type's.
    pub structure: String,
    /// Its feet.
    pub feet: Vec<Foot>,
    /// The load cases, factored as the structure was solved for them.
    pub cases: Vec<CaseLoads>,
    /// The cases without a result, with why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed: Vec<FailedCase>,
    /// What applies to every case.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// A load case the structure was not solved for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FailedCase {
    /// Its name.
    pub case: String,
    /// Why.
    pub why: String,
}

/// A foot of the structure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Foot {
    /// Its joint.
    pub id: String,
    /// Where it stands, m, structure axes (x right of the line, y ahead, z
    /// up).
    pub position: [f64; 3],
    /// A pole's diameter at its ground line, m.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diameter: Option<f64>,
    /// A pole's bending stiffness E·I at its ground line, N·m².
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bending_stiffness: Option<f64>,
}

/// A load case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseLoads {
    /// Its name.
    pub case: String,
    /// Which of several solves of it ("without the joint options"); empty:
    /// the only one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub solve: String,
    /// The clause of an ordinance or standard the case stands for, in the
    /// words of whoever made it; empty: none given. Nothing is read from
    /// it here: it goes to the results and to a norm plugin.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub clause: String,
    /// The one factor a design code put on every load when it made the case,
    /// **taken off here**: `feet` and `of_weight` are without it. None: not
    /// known which factor is in the loads, or whether one is. Whether it
    /// belongs on a foundation is for a norm to say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_factor: Option<f64>,
    /// Per foot, in the order of [`SupportLoads::feet`].
    pub feet: Vec<FootLoad>,
    /// What of `feet` is from the structure's own weight, per foot in the
    /// same order; empty: not known. For norms that put another factor on
    /// that weight than on the rest ([`CaseLoads::factored`]). The wires'
    /// weight is not in it, nor ice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub of_weight: Vec<FootLoad>,
    /// The loads missing in it (the structure's load without a value, …):
    /// the forces on the feet are too low by them. Empty: complete.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub incomplete: Vec<String>,
    /// What the solve says of itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// Of a structure solved on footings that beams tie and that give: what
    /// each stood on. The frame then has these loads on that ground alone.
    /// None: feet that do not move, or no beams.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stands: Option<StandsOn>,
}

/// What footings tied by beams stand on in one solve: per foot, in the order
/// of [`SupportLoads::feet`], whether what gives does so as much as it can
/// (true) or as little.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandsOn {
    /// The ground under the footing when it settles or rises.
    pub settles: Vec<bool>,
    /// … when it tilts.
    pub tilts: Vec<bool>,
    /// … when it is pushed sideways.
    pub shifts: Vec<bool>,
    /// The ground under the halves of the beams at it.
    pub beams: Vec<bool>,
    /// The beams are cracked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cracked: bool,
}

/// What the solves of a structure on giving feet begin with in the loads.
pub const ON_GIVING: &str = "on giving feet";

impl FailedCase {
    /// Whether it is what came of a load case on giving feet: the reason is
    /// its result then, and on feet that do not move it is solved.
    pub fn on_giving(&self) -> bool {
        self.case.contains(ON_GIVING)
    }

    /// In a line, as a program prints it.
    pub fn line(&self) -> String {
        let what = if self.on_giving() {
            "OPEN"
        } else {
            "NOT SOLVED"
        };
        format!("{what}: {}: {}", self.case, self.why)
    }
}

impl CaseLoads {
    /// "wind (without the joint options)".
    pub fn title(&self) -> String {
        if self.solve.is_empty() {
            self.case.clone()
        } else {
            format!("{} ({})", self.case, self.solve)
        }
    }

    /// The loads on the feet with `factor` on all but the structure's own
    /// weight and `weight_factor` on that:
    ///
    /// \\( F = f \, (F_{all} - F_{weight}) + f_w \, F_{weight} \\)
    ///
    /// Exact for a structure that answers in proportion to its loads. The
    /// error: the two factors differ and what is from the weight is not
    /// known; one is never taken for the other.
    pub fn factored(&self, factor: f64, weight_factor: f64) -> Result<Vec<FootLoad>, String> {
        let times = |f: &FootLoad, k: f64| FootLoad {
            force: f.force.map(|v| k * v),
            moment: f.moment.map(|v| k * v),
        };
        if factor == weight_factor {
            return Ok(self.feet.iter().map(|f| times(f, factor)).collect());
        }
        if self.of_weight.len() != self.feet.len() {
            return Err(format!(
                "load case \"{}\": a factor of {weight_factor} is asked on the structure's own \
                 weight and {factor} on the rest, and the loads do not say what part of them is \
                 from that weight (`of_weight`). Write them again from the structure with this \
                 version of `ohl-foundation loads`, or give load cases that hold the factors",
                self.title()
            ));
        }
        let of = |all: [f64; 3], weight: [f64; 3]| {
            [0, 1, 2].map(|k| factor * (all[k] - weight[k]) + weight_factor * weight[k])
        };
        Ok((self.feet.iter().zip(&self.of_weight))
            .map(|(f, w)| FootLoad {
                force: of(f.force, w.force),
                moment: of(f.moment, w.moment),
            })
            .collect())
    }

    /// The sum of the forces on the feet, N.
    pub fn sum(&self) -> [f64; 3] {
        self.feet.iter().fold([0.0; 3], |mut s, f| {
            for (s, f) in s.iter_mut().zip(f.force) {
                *s += f;
            }
            s
        })
    }
}

/// What acts **on the foundation** at a foot (the reaction on the
/// structure, turned round), structure axes.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FootLoad {
    /// Force, N.
    pub force: [f64; 3],
    /// Moment, N·m.
    pub moment: [f64; 3],
}

impl FootLoad {
    /// From the support's reaction, the force and moment on the structure.
    pub fn from_reaction(force: [f64; 3], moment: [f64; 3]) -> Self {
        // (0 − x, not −x: no "−0" in the file.)
        Self {
            force: force.map(|f| 0.0 - f),
            moment: moment.map(|m| 0.0 - m),
        }
    }

    /// The push down, N (0 when it pulls up).
    pub fn compression(&self) -> f64 {
        (-self.force[2]).max(0.0)
    }

    /// The pull up, N (0 when it pushes down).
    pub fn uplift(&self) -> f64 {
        self.force[2].max(0.0)
    }

    /// The horizontal force, N.
    pub fn horizontal(&self) -> f64 {
        self.force[0].hypot(self.force[1])
    }

    /// The overturning moment at `depth` m below the foot, N·m about x and
    /// y: the foot's own and the horizontal force's.
    pub fn moment_at(&self, depth: f64) -> [f64; 2] {
        // r × F with r = (0, 0, depth) from the point below up to the foot.
        [
            self.moment[0] - depth * self.force[1],
            self.moment[1] + depth * self.force[0],
        ]
    }

    /// Both together.
    #[must_use]
    pub fn and(&self, other: &Self) -> Self {
        Self {
            force: [0, 1, 2].map(|i| self.force[i] + other.force[i]),
            moment: [0, 1, 2].map(|i| self.moment[i] + other.moment[i]),
        }
    }
}

impl SupportLoads {
    /// Parses and checks a file.
    pub fn parse(text: &str) -> Result<Self, String> {
        let l: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        ohl_core::files::check_header(
            Some(&l.format),
            Some(l.version),
            LOADS_FILE_FORMAT,
            LOADS_FILE_VERSION,
            "support loads",
        )?;
        l.check()?;
        Ok(l)
    }

    /// Whether every case has every foot, once, with finite values.
    pub fn check(&self) -> Result<(), String> {
        if self.feet.is_empty() {
            return Err(format!("structure {}: no foot", self.structure));
        }
        for (k, f) in self.feet.iter().enumerate() {
            if self.feet[..k].iter().any(|g| g.id == f.id) {
                return Err(format!("foot {} is given twice", f.id));
            }
            if !f.position.iter().all(|v| v.is_finite()) {
                return Err(format!("foot {}: position not a number", f.id));
            }
            if f.diameter.is_some_and(|d| !(d.is_finite() && d > 0.0)) {
                return Err(format!("foot {}: diameter is not above 0", f.id));
            }
            if (f.bending_stiffness).is_some_and(|v| !(v.is_finite() && v > 0.0)) {
                return Err(format!("foot {}: bending stiffness is not above 0", f.id));
            }
        }
        if self.cases.is_empty() && self.failed.is_empty() {
            return Err(format!("structure {}: no load case", self.structure));
        }
        for (k, c) in self.cases.iter().enumerate() {
            if let Some(f) = self.failed.iter().find(|f| f.case == c.case) {
                return Err(format!(
                    "load case \"{}\" has loads and is among the failed ones",
                    f.case
                ));
            }
            let whole = |s: &StandsOn| {
                ([&s.settles, &s.tilts, &s.shifts, &s.beams].iter())
                    .all(|v| v.len() == self.feet.len())
            };
            if !c.stands.as_ref().is_none_or(whole) {
                return Err(format!(
                    "load case \"{}\": stands does not say of all {} feet what they stand on",
                    c.case,
                    self.feet.len()
                ));
            }
            if self.cases[..k]
                .iter()
                .any(|d| (&d.case, &d.solve) == (&c.case, &c.solve))
            {
                return Err(format!("load case \"{}\" is given twice", c.case));
            }
            if c.own_factor.is_some_and(|f| !(f.is_finite() && f > 0.0)) {
                return Err(format!(
                    "load case \"{}\": own_factor is not above 0",
                    c.case
                ));
            }
            if c.feet.len() != self.feet.len() {
                return Err(format!(
                    "load case \"{}\": {} feet of {}",
                    c.case,
                    c.feet.len(),
                    self.feet.len()
                ));
            }
            if !c.of_weight.is_empty() && c.of_weight.len() != self.feet.len() {
                return Err(format!(
                    "load case \"{}\": of_weight has {} feet of {}",
                    c.case,
                    c.of_weight.len(),
                    self.feet.len()
                ));
            }
            if !(c.feet.iter())
                .chain(&c.of_weight)
                .all(|f| f.force.iter().chain(&f.moment).all(|v| v.is_finite()))
            {
                return Err(format!("load case \"{}\": not a number", c.case));
            }
        }
        Ok(())
    }

    /// The file's text.
    pub fn to_json(&self) -> Result<String, String> {
        self.check()?;
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loads() -> SupportLoads {
        SupportLoads {
            format: LOADS_FILE_FORMAT.into(),
            version: LOADS_FILE_VERSION,
            software: "test".into(),
            structure: "T1".into(),
            feet: vec![Foot {
                id: "base".into(),
                position: [0.0; 3],
                diameter: Some(0.3),
                bending_stiffness: Some(4e6),
            }],
            cases: vec![CaseLoads {
                stands: None,
                case: "wind".into(),
                solve: String::new(),
                clause: "clause of the single-wire case (invented)".into(),
                own_factor: Some(1.3),
                feet: vec![FootLoad::from_reaction(
                    [-10e3, 0.0, 50e3],
                    [0.0, -100e3, 0.0],
                )],
                of_weight: Vec::new(),
                incomplete: Vec::new(),
                notes: Vec::new(),
            }],
            failed: Vec::new(),
            notes: Vec::new(),
        }
    }

    #[test]
    fn a_reaction_is_turned_round() {
        // A wind of 10 kN to the right, 10 m up: the support pushes back.
        let f = loads().cases[0].feet[0];
        assert_eq!(f.force, [10e3, 0.0, -50e3]);
        assert_eq!(f.compression(), 50e3);
        assert_eq!(f.uplift(), 0.0);
        assert_eq!(f.horizontal(), 10e3);
        // 2 m further down the arm is 12 m: 120 kN·m, the same way round.
        assert_eq!(f.moment_at(0.0), [0.0, 100e3]);
        assert_eq!(f.moment_at(2.0), [0.0, 120e3]);
        // And ahead: 10 kN at 10 m turns about −x.
        let a = FootLoad {
            force: [0.0, 10e3, 0.0],
            moment: [-100e3, 0.0, 0.0],
        };
        assert_eq!(a.moment_at(2.0), [-120e3, 0.0]);
    }

    /// A foot of a pylon pulled up by 80 kN after 20 kN of the structure's
    /// weight: 100 kN of pull from the rest. With 1.5 on the rest and 1 on
    /// the weight 150 − 20 = 130 kN, not 1.5 · 80 = 120 kN.
    #[test]
    fn the_weight_takes_its_own_factor() {
        let mut c = loads().cases[0].clone();
        c.feet[0] = FootLoad {
            force: [10e3, 0.0, 80e3],
            moment: [0.0, 30e3, 0.0],
        };
        let e = c.factored(1.5, 1.0).unwrap_err();
        assert!(e.contains("own weight") && e.contains("of_weight"), "{e}");
        assert_eq!(c.factored(1.5, 1.5).unwrap()[0].force, [15e3, 0.0, 120e3]);
        c.of_weight = vec![FootLoad {
            force: [2e3, 0.0, -20e3],
            moment: [0.0, 6e3, 0.0],
        }];
        let f = c.factored(1.5, 1.0).unwrap()[0];
        assert_eq!(f.force, [14e3, 0.0, 130e3]);
        assert_eq!(f.moment, [0.0, 42e3, 0.0]);
        // Both 1: as it stands, to the last bit.
        assert_eq!(c.factored(1.0, 1.0).unwrap(), c.feet);
        // Read as written, and never for some of the feet only.
        let mut l = loads();
        l.cases[0] = c;
        assert_eq!(SupportLoads::parse(&l.to_json().unwrap()).unwrap(), l);
        let more = l.cases[0].of_weight[0];
        l.cases[0].of_weight.push(more);
        assert!(l.check().unwrap_err().contains("of_weight has 2 feet of 1"));
        // What a foot stands on: said of every foot, and kept.
        let mut l = loads();
        l.cases[0].stands = Some(StandsOn::default());
        assert!(l.check().unwrap_err().contains("stands does not say"));
        l.cases[0].stands = Some(StandsOn {
            settles: vec![true],
            tilts: vec![false],
            shifts: vec![true],
            beams: vec![false],
            cracked: true,
        });
        assert_eq!(SupportLoads::parse(&l.to_json().unwrap()).unwrap(), l);
    }

    #[test]
    fn a_file_is_read_as_written_and_a_gap_is_refused() {
        let l = loads();
        let text = l.to_json().unwrap();
        assert!(!text.contains("-0.0"), "{text}");
        assert_eq!(SupportLoads::parse(&text).unwrap(), l);
        let mut soft = l.clone();
        soft.feet[0].bending_stiffness = Some(0.0);
        assert!(soft.check().unwrap_err().contains("bending stiffness"));
        let mut twice = l.clone();
        twice.cases.push(l.cases[0].clone());
        assert!(twice.check().unwrap_err().contains("given twice"));
        twice.cases[1].solve = "without the joint options".into();
        assert!(twice.check().is_ok());
        // A failed case stays in the file; never beside loads of its own.
        let mut failed = l.clone();
        failed.failed.push(FailedCase {
            case: "ice".into(),
            why: "did not solve".into(),
        });
        let read = SupportLoads::parse(&failed.to_json().unwrap()).unwrap();
        assert_eq!(read, failed);
        failed.failed[0].case = "wind".into();
        assert!(failed.check().unwrap_err().contains("among the failed"));
        let mut none = l.clone();
        none.cases.clear();
        assert!(none.check().unwrap_err().contains("no load case"));
        let mut zero = l.clone();
        zero.cases[0].own_factor = Some(0.0);
        assert!(zero.check().unwrap_err().contains("own_factor"));
        let mut gap = l.clone();
        gap.cases[0].feet.clear();
        assert!(gap.check().unwrap_err().contains("0 feet of 1"));
        let mut nan = l;
        nan.cases[0].feet[0].force[1] = f64::NAN;
        assert!(nan.to_json().unwrap_err().contains("not a number"));
        assert!(SupportLoads::parse(&text.replace("support-loads", "x")).is_err());
    }
}
