// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Clearance rules (`*.ohlr`): what to check against, and the required
//! vertical and/or radial distances (DESIGN_GOALS §13).
//!
//! ```toml
//! format = "ohl-clearance-rules"
//! version = 1
//! name = "Example rules"
//!
//! [[rule]]
//! name = "Ground"
//! target = "ground"
//! vertical = "7 m"
//!
//! [[rule]]
//! name = "Vegetation"
//! target = "points"
//! roles = ["vegetation"]      # and/or classes = [42, 43]
//! vertical = "5 m"
//! radial = "4 m"
//!
//! [[rule]]
//! name = "Phase to phase"
//! target = "same_line"
//! radial = "3 m"
//!
//! [[rule]]
//! name = "Crossed lines"
//! target = "other_lines"
//! vertical = "4 m"
//! radial = "4 m"
//! ```
//!
//! - **vertical**: height of the wire above the target directly below it —
//!   the ground surface; points within `vertical_band` (horizontal) of the
//!   wire, since points are never exactly below it; wires crossing in plan.
//! - **radial**: shortest 3D distance between the wire and the target.
//! - Results are reported for targets within the required distance plus
//!   `search_margin` (default 5 m): smallest clearances, and violations.
//! - `same_line`: other wires of the same line, in the same span and other
//!   spans; wires of the same circuit and phase (its back and ahead spans,
//!   jumpers) are skipped unless `include_same_phase = true`.
//!   `circuits = "different"` checks only wires of different circuits
//!   (circuit-to-circuit, e.g. the two circuits of a double-circuit
//!   tower, or a phase and an earth wire), `"same"` only wires of the same
//!   circuit (phase-to-phase); default `"any"`.
//! - `cases = ["max temperature", "glaze*"]`: the weather cases the rule
//!   applies to (default: all).
//! - `case_pairs = [["glaze ice", "everyday"]]` (wire rules): the first
//!   wire in the first case, the second wire in the second — e.g. an iced
//!   upper wire sagging onto a lower wire without ice.
//! - Exclusion zones, where wires come close by design (at supports, down
//!   to cable terminations): `exclude_near_ends = "10 m"` leaves out the
//!   wire within that horizontal distance of its ends;
//!   `exclude_spans_at = ["con_*"]` leaves out spans ending at those
//!   structures.
//! - `voltages = [220]`: only the wires of these nominal voltages (kV; 0
//!   for earthed wires) are checked (default: all).
//! - `altitude = { from = "1000 m", per_1000_m = 0.14 }` (2026-11-09,
//!   optional): the distances grow by that share per 1000 m above `from`
//!   ([`Altitude`]; e.g. the Swiss LeV, Table 2.4.1), at the **highest
//!   point of the wire** checked (of the higher wire of a pair; the
//!   reaches at the highest wire point) — conservative; heights are the
//!   project's (its vertical datum). `[[internal_rule]]` takes it too, at
//!   the structure's and the part's highest point.
//! - `wires = "sections"` or `"jumpers"`: only the sections' spans, or only
//!   the jumpers, are checked (default `"both"`).
//! - Vertical zone: `vertical_band` is its half width across the line (to
//!   the ground: default 0, straight below the wire);
//!   `vertical_depth = "0.2 m"` cuts it along the line in slices of that
//!   depth, the wire taken at its lowest over each slice.
//! - `to_ground = true` / `false` (2026-11-11, optional; point rules
//!   with a vertical requirement; file version 2, written only when a rule
//!   gives it; **not given**: on when all the rule's classes are classes
//!   the terrain surface is built from, the class scheme's ground role —
//!   [`ToGround`], [`default_to_ground`]): **down to the ground** — each point stands for the whole
//!   height from the ground up to it (a building, a mast), so the zone is
//!   the band in plan from the ground to the point plus the vertical
//!   distance: a wire within the band at or below the point's height has
//!   the clearance 0 ([`Rule::to_ground`]). Without it a wire passing
//!   beside a tall object below its top is not found by the vertical
//!   measure, and the results say so ([`beside_notes`]).
//! - `[wind]` (`steps`, `step`, `sides`, `arc`): how the desktop clearance
//!   windows apply the wind ([`WindSteps`]), and `ohl zones`; `ohl line`
//!   ignores it. `arc = true` (2026-10-20) adds each span's swing arc;
//!   `band_margin = "0.15 m"` (2026-10-21, optional, written only when not
//!   the default [`crate::positions::BAND_MARGIN`]) is the spans' swing
//!   band margin; `jumper_band_margin = "0.3 m"` (2026-10-21, optional,
//!   written only when not the default
//!   [`crate::positions::JUMPER_BAND_MARGIN`], 0) the jumpers';
//!   `band_spacing = "200 Pa"` (2026-11-16, optional, written only when
//!   not the default [`crate::positions::BAND_SPACING`]; `"0 Pa"`: none)
//!   the bands' intermediate solved pressures from each side, at most
//!   this far apart; an older file's `band_levels = 4` (2026-11-16, a
//!   count a side with at least one every 200 Pa) is read as it asked
//!   ([`crate::positions::BandLevels::from_count`]) and written back so
//!   until the spacing is set.
//! - `[check]` (`circuits`, `method`, `search_distance`): what the
//!   desktop clearance windows solve and read ([`CheckScope`]): only the
//!   circuits named (by circuit name; default every circuit), every
//!   section by this calculation method (`"fe"` finite elements, `"rs"`
//!   ruling span; default each section's own), LiDAR points only within
//!   `search_distance` of the wires (default: as far as the rules reach);
//!   `local` (2026-11-03, default false): the check's **Use local
//!   conditions** ticked — the line solved again with its structures'
//!   local conditions on the spans (`ohl_line::local::localized`; the
//!   desktop windows; the command line does not apply it yet).
//!   `structure_override`, `section_override` (2026-10-25, the weather
//!   case group overrides it replaces) are still read and ignored; the
//!   rest `ohl zones` too; `ohl line` ignores it. `routes`, `alignments`
//!   (2026-10-27, ids, default none: the whole line): only the sections
//!   and jumpers on a route or an alignment named are solved and checked
//!   ([`CheckScope::wires_on`]; `ohl zones` too, `--route`/`--alignment`
//!   override them). `cases` (2026-10-28, names with `*` `?`, default
//!   none: every case of the rules): the weather cases the desktop
//!   Clearances window runs ([`CheckScope::takes_case`]); `ohl line` and
//!   `ohl zones` ignore it. `sections` (2026-10-28, ids, default none:
//!   every section): the sections the desktop wire tension, string and
//!   internal clearance checks take (with the circuits and routes).
//!   `wind_study_min` (2026-11-04, a pressure, default none) and
//!   `wind_study_cases` (names with `*` `?`, default none: every case of
//!   the rules with wind): the internal clearance check's wind study —
//!   with `local`, a structure's `local.wind_study` replaces the wind of
//!   those cases there, raised to the least (decided 2026-11-04: "make the
//!   wind study local"; before, the weather case groups' `structure_wind`
//!   and `structure_wind_min`).
//! - `[aviation]` (2026-12-12, optional; file version 3, written only
//!   when the set has it): the **aviation height limit** the structure
//!   heights report flags against ([`Aviation`]): `height_limit = "60 m"`
//!   (the height above the ground above which a structure or a wire is
//!   flagged for marking; not given: not checked, said) and `source` (where
//!   it comes from, as written: a law's article, a code's clause). An
//!   empty table is unchecked. The program assumes no number: a user or a
//!   design code's preset writes it.
//! - `[[departure_limit]]` (2026-12-25, optional; file version 4, written
//!   only when the set has one): the angles a clamp or a string's fitting
//!   allows the wire leaving it ([`crate::departure_limits`]), compared by
//!   the report of the departure angles; not given: not checked, said.
//!
//! ## Clearances by voltage
//!
//! `vertical` and `radial` are a distance, or depend on the nominal
//! voltage of the wire's system (kV; [`ohl_line::electrical`]; earthed
//! wires count as 0 kV):
//!
//! ```toml
//! [[rule]]
//! name = "Buildings"
//! target = "points"
//! roles = ["building"]
//! # Rows [up to kV, distance]: the first row whose voltage is not exceeded.
//! vertical = { by_voltage = [[0, "5 m"], [150, "6 m"], [245, "6.5 m"], [420, "7.5 m"]] }
//! # base + per_kv · (U − above_kv) above `above_kv`, else base.
//! radial = { base = "5 m", per_kv = "0.01 m", above_kv = 50 }
//! ```
//!
//! A voltage above the last row of a table is an error, reported before
//! any check runs ([`Rule::check_voltages`]). For wire rules (`same_line`,
//! `other_lines`) the voltage of a pair is the higher of the two systems'
//! nominal voltages (`pair_voltage = "higher"`, default), their sum
//! (`"sum"`), or the actual voltage between the two conductors from their
//! phase angles or DC polarities (`"difference"`: the full phase-to-phase
//! voltage between two phases of a system, 0 between the same phase of
//! parallel systems; see [`Potential::between`]).

use std::path::Path;

use ohl_core::units::{Length, Stress};
use ohl_line::condition::Method;
use ohl_line::electrical::Potential;
use serde::Deserialize;

/// File extension of rule sets.
pub const RULE_FILE_EXTENSION: &str = "ohlr";
/// Format identifier.
pub const RULE_FILE_FORMAT: &str = "ohl-clearance-rules";
/// Newest format version read: 4 (2026-12-25) adds the
/// `[[departure_limit]]` tables ([`crate::departure_limits`]), written only
/// when a set has one. 3 (2026-12-12) adds the `[aviation]`
/// table ([`Aviation`]), written only when a set has it. 2 (2026-11-11)
/// adds a rule's `to_ground`
/// and a tension rule's limit as a catenary constant or a tension in
/// place of the factor of the RTS (`catenary_constant`, `tension`;
/// roadmap O22 item 3) and an internal rule's `insulation` condition
/// (decided 2026-11-11) — and since 2026-12-06 a string rule's
/// `strength_factor` (an older program reading version 2 refuses the
/// unknown key) — written only when the set has one of them
/// ([`RuleSet::written_version`]) — an older program then says "newer"
/// instead of checking without it.
pub const RULE_FILE_VERSION: u32 = 4;
/// The version of a rule file with `[aviation]` and without
/// `[[departure_limit]]`.
pub const BEFORE_DEPARTURE_LIMIT_VERSION: u32 = 3;
/// The version of a rule file with a rule's `to_ground` (or such a
/// tension, internal or string rule) and without `[aviation]`.
pub const BEFORE_AVIATION_VERSION: u32 = 2;
/// The version of a rule file without `to_ground` and without such a
/// tension rule.
pub const BEFORE_TO_GROUND_VERSION: u32 = 1;

/// What a rule checks against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The ground surface.
    Ground,
    /// Points of these classes, or of classes with these roles.
    Points {
        /// Class numbers.
        classes: Vec<u8>,
        /// Class roles (resolved with a class scheme).
        roles: Vec<String>,
    },
    /// Other wires of the same line.
    SameLine {
        /// Also check wires of the same circuit and phase.
        include_same_phase: bool,
    },
    /// Wires of other lines.
    OtherLines,
}

/// A required clearance: a distance, or one depending on the voltage.
#[derive(Debug, Clone, PartialEq)]
pub enum Requirement {
    /// The same for every voltage, m.
    Fixed(f64),
    /// Rows (up to kV, m), voltages increasing: the first row whose
    /// voltage is not exceeded.
    ByVoltage(Vec<(f64, f64)>),
    /// `base + per_kv · (U − above_kv)` for U above `above_kv`, else
    /// `base` (m, m/kV, kV).
    Formula {
        /// Distance up to `above_kv`, m.
        base: f64,
        /// Increase per kV above `above_kv`, m/kV.
        per_kv: f64,
        /// Voltage from which the distance increases, kV.
        above_kv: f64,
    },
}

/// The increase of a rule's distances with the altitude (decided
/// 2026-11-09; e.g. the Swiss LeV, Annex 6, Table 2.4.1: +14 % per 1000 m
/// above 1000 m): the distance × `1 + per_1000_m · (h − from) / 1000 m`
/// for a height h above `from`, else × 1. The height is the project's
/// (its vertical datum: above sea level); each check takes a height never
/// below the parts it measures ([`Rule::required`]) — conservative.
/// `altitude = { from = "1000 m", per_1000_m = 0.14 }`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Altitude {
    /// The height up to which the distances hold as given, m.
    pub from: f64,
    /// The share they grow by per 1000 m above it (0.14: 14 %).
    pub per_1000_m: f64,
}

impl Altitude {
    /// The factor at height `h`, m (≥ 1).
    pub fn factor(&self, h: f64) -> f64 {
        1.0 + self.per_1000_m * ((h - self.from).max(0.0) / 1000.0)
    }

    /// The factor of an optional term at `h` (none: 1).
    pub fn of(a: Option<&Self>, h: f64) -> f64 {
        a.map_or(1.0, |a| a.factor(h))
    }

    /// `{ from = "1000 m", per_1000_m = 0.14 }`.
    pub fn to_toml(&self) -> String {
        format!(
            "{{ from = {}, per_1000_m = {:?} }}",
            length(self.from),
            self.per_1000_m
        )
    }

    /// "+14 % per 1000 m above 1000 m".
    pub fn describe(&self) -> String {
        format!(
            "+{} % per 1000 m above {} m",
            (self.per_1000_m * 100.0 * 1e6).round() / 1e6,
            self.from
        )
    }

    /// Reads `{ from = "1000 m", per_1000_m = 0.14 }` (the text of the
    /// value, as an editor fills it in).
    pub fn parse(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Value {
            v: RawAltitude,
        }
        let v: Value = toml::from_str(&format!("v = {}", text.trim()))
            .map_err(|e| format!("{}: {}", text.trim(), e.message()))?;
        v.v.resolve()
    }
}

/// An `altitude` value as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawAltitude {
    from: Length,
    per_1000_m: f64,
}

impl RawAltitude {
    pub(crate) fn resolve(self) -> Result<Altitude, String> {
        let a = Altitude {
            from: self.from.si(),
            per_1000_m: self.per_1000_m,
        };
        if !(a.from.is_finite() && a.per_1000_m.is_finite() && a.per_1000_m >= 0.0) {
            return Err("altitude: from a height, per_1000_m ≥ 0 (0.14: +14 % per 1000 m)".into());
        }
        Ok(a)
    }
}

impl Requirement {
    /// The distance at `kv`; `Err` above the last row of a table.
    pub fn at(&self, kv: f64) -> Result<f64, String> {
        match self {
            Self::Fixed(d) => Ok(*d),
            Self::ByVoltage(rows) => rows
                .iter()
                .find(|(up_to, _)| kv <= *up_to)
                .map(|(_, d)| *d)
                .ok_or_else(|| {
                    format!(
                        "no required clearance for {kv} kV (the table ends at {} kV)",
                        rows.last().map_or(0.0, |r| r.0)
                    )
                }),
            Self::Formula {
                base,
                per_kv,
                above_kv,
            } => Ok(base + per_kv * (kv - above_kv).max(0.0)),
        }
    }

    /// Whether the distance depends on the voltage.
    pub fn by_voltage(&self) -> bool {
        !matches!(self, Self::Fixed(_))
    }

    /// The distance at `kv`, above a table's last row its last distance
    /// (use [`Requirement::at`] or [`Rule::check_voltages`] first to say
    /// so).
    pub fn at_or_last(&self, kv: f64) -> f64 {
        match (self.at(kv), self) {
            (Ok(d), _) => d,
            (Err(_), Self::ByVoltage(rows)) => rows.last().map_or(0.0, |x| x.1),
            (Err(_), _) => 0.0,
        }
    }

    /// The largest distance over the voltages `kvs` (kV; none: the
    /// distance at 0 kV), above a table's last row its last distance.
    pub fn largest(&self, kvs: &[f64]) -> f64 {
        if kvs.is_empty() {
            return self.at_or_last(0.0);
        }
        kvs.iter()
            .map(|&kv| self.at_or_last(kv))
            .fold(0.0, f64::max)
    }

    /// What is wrong with it as an editor fills it in, if anything: a
    /// table needs rows, voltages ≥ 0 and increasing, distances above 0; a
    /// formula a base above 0, the amount per kV and the voltage ≥ 0; a
    /// distance above 0 (0 m is no requirement: no value is invented).
    pub fn problem(&self) -> Option<String> {
        let positive = |d: f64| d.is_finite() && d > 0.0;
        match self {
            Self::Fixed(d) if !positive(*d) => Some("set the distance".into()),
            Self::Fixed(_) => None,
            Self::ByVoltage(rows) if rows.is_empty() => {
                Some("add a row: up to kV, distance".into())
            }
            Self::ByVoltage(rows) => {
                if rows.iter().any(|r| !(r.0.is_finite() && r.0 >= 0.0)) {
                    Some("voltages must be ≥ 0 kV".into())
                } else if rows.windows(2).any(|w| w[1].0 <= w[0].0) {
                    Some("the voltages must increase from row to row (Sort)".into())
                } else if rows.iter().any(|r| !positive(r.1)) {
                    Some("set every row's distance (above 0 m)".into())
                } else {
                    None
                }
            }
            Self::Formula {
                base,
                per_kv,
                above_kv,
            } => {
                if !positive(*base) {
                    Some("set the base distance".into())
                } else if !(per_kv.is_finite() && *per_kv >= 0.0) {
                    Some("the amount per kV must be ≥ 0".into())
                } else if !(above_kv.is_finite() && *above_kv >= 0.0) {
                    Some("the voltage it starts from must be ≥ 0 kV".into())
                } else {
                    None
                }
            }
        }
    }

    /// Reads a requirement as a rule file writes it ([`Requirement::to_toml`]):
    /// `5` or `"5 m"`, `{ by_voltage = [[220, "7 m"], [380, "9 m"]] }`,
    /// `{ base = "3 m", per_kv = "0.01 m", above_kv = 110 }`.
    pub fn parse(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Value {
            v: RawRequirement,
        }
        let v: Value = toml::from_str(&format!("v = {}", text.trim()))
            .map_err(|e| format!("{}: {}", text.trim(), e.message()))?;
        v.v.resolve()
    }

    /// As written in a rule file (`"7 m"`, `{ by_voltage = … }`,
    /// `{ base = …, per_kv = …, above_kv = … }`): read back by
    /// [`RuleSet::parse`] (and [`Requirement::parse`]) as the same
    /// requirement.
    pub fn to_toml(&self) -> String {
        match self {
            Self::Fixed(d) => length(*d),
            Self::ByVoltage(rows) => format!(
                "{{ by_voltage = {} }}",
                list(rows.iter().map(|(u, d)| format!("[{u:?}, {}]", length(*d))))
            ),
            Self::Formula {
                base,
                per_kv,
                above_kv,
            } => format!(
                "{{ base = {}, per_kv = {}, above_kv = {above_kv:?} }}",
                length(*base),
                length(*per_kv)
            ),
        }
    }
}

impl std::fmt::Display for Requirement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Fixed(d) => write!(f, "{d:.2} m"),
            Self::ByVoltage(rows) => {
                let parts: Vec<String> = rows
                    .iter()
                    .map(|(u, d)| format!("≤ {u} kV: {d:.2} m"))
                    .collect();
                write!(f, "{}", parts.join(", "))
            }
            Self::Formula {
                base,
                per_kv,
                above_kv,
            } => write!(f, "{base:.2} m + {per_kv} m/kV above {above_kv} kV"),
        }
    }
}

/// The required clearances that apply to one wire (or pair), m.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Required {
    /// Vertical.
    pub vertical: Option<f64>,
    /// Radial.
    pub radial: Option<f64>,
    /// A screen rule's band in plan at the wire's voltage, m: the vertical
    /// requirement is then [`SCREEN_DISTANCE`] within it.
    pub band: Option<f64>,
}

impl Required {
    /// The larger of the two (0 without any).
    pub fn largest(&self) -> f64 {
        self.vertical.unwrap_or(0.0).max(self.radial.unwrap_or(0.0))
    }

    /// How far a radial clearance is looked for (before the search
    /// margin), m: [`Required::largest`]; for a screen its band and its
    /// radial requirement — not [`SCREEN_DISTANCE`], which only says
    /// that every point within the band is reported at any height
    /// (2026-10-27: a screen's radial clearances were looked for 1000 m
    /// around every wire).
    pub fn radial_reach(&self) -> f64 {
        match self.band {
            Some(b) => b.max(self.radial.unwrap_or(0.0)),
            None => self.largest(),
        }
    }
}

/// The voltage of a wire pair, for wire rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PairVoltage {
    /// The higher of the two wires' voltages.
    #[default]
    Higher,
    /// The sum of both.
    Sum,
    /// The voltage between the two conductors (phase angles, polarities).
    Difference,
}

/// Which wire pairs of the same line a `same_line` rule checks, by their
/// circuits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CircuitFilter {
    /// Every pair.
    #[default]
    Any,
    /// Pairs of the same circuit (phase to phase).
    Same,
    /// Pairs of different circuits (circuit to circuit).
    Different,
}

impl CircuitFilter {
    /// Whether a pair of wires of circuits `a` and `b` is checked.
    pub fn admits(self, a: &str, b: &str) -> bool {
        match self {
            Self::Any => true,
            Self::Same => a == b,
            Self::Different => a != b,
        }
    }
}

impl PairVoltage {
    /// Reads `higher`, `sum` or `difference`.
    pub fn parse(text: &str) -> Result<Self, String> {
        match text {
            "higher" => Ok(Self::Higher),
            "sum" => Ok(Self::Sum),
            "difference" => Ok(Self::Difference),
            other => Err(format!(
                "pair_voltage \"{other}\": use higher, sum or difference"
            )),
        }
    }

    /// The voltage of a pair of wires, kV; `None` for two earthed wires.
    pub fn of(self, a: Option<&Potential>, b: Option<&Potential>) -> Option<f64> {
        let kv = |p: Option<&Potential>| p.map_or(0.0, |p| p.nominal_kv);
        match (a, b, self) {
            (None, None, _) => None,
            (a, b, Self::Higher) => Some(kv(a).max(kv(b))),
            (a, b, Self::Sum) => Some(kv(a) + kv(b)),
            (a, b, Self::Difference) => Some(Potential::between(a, b)),
        }
    }
}

/// Which of a rule's zone values its file gave ([`Rule::stated`]); two
/// rules compare equal whatever it holds.
#[derive(Debug, Clone, Copy, Default)]
pub struct Stated {
    /// `vertical_band` given.
    pub band: bool,
    /// `vertical_depth` given.
    pub depth: bool,
}

impl PartialEq for Stated {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// One rule.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    /// Name, for reports.
    pub name: String,
    /// Target.
    pub target: Target,
    /// Required vertical clearance.
    pub vertical: Option<Requirement>,
    /// Required radial clearance.
    pub radial: Option<Requirement>,
    /// Voltage of a wire pair (wire rules).
    pub pair_voltage: PairVoltage,
    /// Points count for vertical clearance within this horizontal distance
    /// of the wire, m.
    pub vertical_band: f64,
    /// Targets are reported within the required distance plus this, m.
    pub search_margin: f64,
    /// Weather cases the rule applies to (names, `*` `?` wildcards); empty:
    /// all cases.
    pub cases: Vec<String>,
    /// Wire rules: pairs of weather cases — the first wire in the first
    /// case, the second wire in the second (e.g. an iced upper wire over a
    /// cold lower one). Empty: both wires in the same case.
    pub case_pairs: Vec<[String; 2]>,
    /// How the wires are solved for it (decided 2026-11-01: e.g. ground
    /// clearances at max sag; none: each section's own calculation, or
    /// the `[check]` method). A case pair's two cases both by it.
    pub calculation: crate::calculation::Calc,
    /// Exclusion zone: the wire within this horizontal distance of each of
    /// its ends (the clamps) is not checked, m (0: none).
    pub exclude_near_ends: f64,
    /// Exclusion zone: spans ending at these structures (names, `*` `?`
    /// wildcards) are not checked — e.g. down-leads to cable terminations.
    pub exclude_spans_at: Vec<String>,
    /// Wire pairs of the same line checked, by circuit (`same_line`).
    pub circuits: CircuitFilter,
    /// Only the wires of these nominal voltages are checked, kV (0: an
    /// earthed wire); empty: every wire. Wire rules: the first wire of a
    /// pair.
    pub voltages: Vec<f64>,
    /// Which wires are checked: the sections' spans, the jumpers or both.
    pub wires: Wires,
    /// Vertical clearances to points and the ground: the wire is taken at
    /// its lowest (its highest for a target above it) within this distance
    /// along the line, centred on the target — the zone under the wire is
    /// cut in slices of this depth, m (0: the wire straight above the
    /// target).
    pub vertical_depth: f64,
    /// Whether the rule file gave `vertical_band` and `vertical_depth`
    /// (2026-11-12): a vertical clearance window takes its zone only from
    /// values a file states, else the project's defaults. Not part of the
    /// rule's value (always equal).
    pub stated: Stated,
    /// Ground rules: the terrain surface (TIN layer) checked, by name
    /// (none: the surface the checks use, the project's check surface or
    /// `--terrain`).
    pub surface: Option<String>,
    /// A **screen** (decided 2026-10-27): the rule's vertical requirement
    /// is the half width b of a band in plan (by the wire's voltage, e.g.
    /// 5 m + 0.01 m/kV), and every point of its classes within b of the
    /// wire in plan is reported — a horizontal distance of a code that
    /// the rule format has no measure for, said as such in the results
    /// ([`Required::band`]; required [`SCREEN_DISTANCE`]).
    pub screen: bool,
    /// **Down to the ground** (decided 2026-11-11; point rules with a
    /// vertical requirement): each point stands for the whole height from
    /// the ground up to it, so a wire within the band in plan at or below
    /// the point's height is inside the object — clearance 0 — instead of
    /// being measured upwards from the point to the wire's underside.
    /// The ground's height is not needed: a wire is above the ground.
    /// Off: the separation above or below the point. Given, or not
    /// ([`ToGround`]): then taken by default for the classes the terrain
    /// surface is built from ([`default_to_ground`]).
    pub to_ground: ToGround,
    /// The distances' increase with the altitude (none: as given at any
    /// height).
    pub altitude: Option<Altitude>,
}

/// A rule's "down to the ground" ([`Rule::to_ground`]): given in the rule
/// file, or not — and then, in a run, taken by default or not (decided
/// 2026-11-11: "use the same as for the TIN; if none then mention it").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToGround {
    /// Not given: by the terrain's classes — on in a run when all the
    /// rule's classes are classes the terrain surface is built from
    /// ([`default_to_ground`] then makes it [`ToGround::Taken`]); off
    /// until then.
    #[default]
    ByTerrain,
    /// Given in the rule (`to_ground = true` / `false`): it always wins.
    Given(bool),
    /// Not given, and taken by default in this run: on. Never written to
    /// a file (a file keeps "not given").
    Taken,
}

impl ToGround {
    /// Whether the checks take each point down to the ground.
    pub fn on(self) -> bool {
        matches!(self, Self::Given(true) | Self::Taken)
    }

    /// The value the rule itself gives (none: not given).
    pub fn given(self) -> Option<bool> {
        match self {
            Self::Given(v) => Some(v),
            Self::ByTerrain | Self::Taken => None,
        }
    }
}

/// What a run says when no rule could take "down to the ground" by
/// default because the terrain's classes are not known.
pub const NO_TERRAIN_CLASSES_NOTE: &str = "no rule took \"down to the ground\" by default: no \
     class the terrain surface is built from is known in this run (the class scheme has no \
     class with the ground role)";

/// Whether a rule that does not give `to_ground` takes it by default
/// (`Some(true)`), and what the results say of it: a rule on `classes`
/// that could take it at all (`eligible`: a point rule with a vertical
/// requirement, not a screen), with `terrain` the classes the terrain
/// surface is built from.
/// - all its classes among them: taken, said;
/// - some of them: **not** taken (a rule is not split silently), said
///   with the classes on either side;
/// - none of them, or no terrain classes known: not taken, no note here
///   ([`NO_TERRAIN_CLASSES_NOTE`] is the run's to say, once).
pub fn to_ground_by_terrain(name: &str, classes: &[u8], terrain: &[u8]) -> (bool, Option<String>) {
    let list = |v: &[u8]| {
        format!(
            "class{} {}",
            if v.len() == 1 { "" } else { "es" },
            v.iter().map(u8::to_string).collect::<Vec<_>>().join(", ")
        )
    };
    let (inside, outside): (Vec<u8>, Vec<u8>) = classes.iter().partition(|c| terrain.contains(c));
    if classes.is_empty() || inside.is_empty() {
        return (false, None);
    }
    if outside.is_empty() {
        return (
            true,
            Some(format!(
                "\"{name}\": \"down to the ground\" taken by default: its classes are those \
                 the terrain surface is built from ({})",
                list(&inside)
            )),
        );
    }
    (
        false,
        Some(format!(
            "\"{name}\": \"down to the ground\" not taken by default: only some of its \
             classes are those the terrain surface is built from ({} are, {} are not) — split \
             the rule, or set to_ground in it",
            list(&inside),
            list(&outside)
        )),
    )
}

/// Gives every rule of `rules` (each with its point classes resolved)
/// that does not say `to_ground` itself its default for this run
/// ([`to_ground_by_terrain`]; `terrain`: the classes the terrain surface
/// is built from), and returns what the results say: one note per rule
/// taken or left because its classes are mixed, or
/// [`NO_TERRAIN_CLASSES_NOTE`] when no terrain class is known and a rule
/// could have taken it. An explicit value is never changed.
pub fn default_to_ground(rules: &mut [Rule], classes: &[Vec<u8>], terrain: &[u8]) -> Vec<String> {
    let mut notes: Vec<String> = Vec::new();
    let mut open = false;
    for (r, classes) in rules.iter_mut().zip(classes) {
        let eligible = r.vertical.is_some()
            && !r.screen
            && matches!(r.target, Target::Points { .. })
            && r.to_ground == ToGround::ByTerrain;
        if !eligible {
            continue;
        }
        open = true;
        let (taken, note) = to_ground_by_terrain(&r.name, classes, terrain);
        if taken {
            r.to_ground = ToGround::Taken;
        }
        notes.extend(note.filter(|n| !notes.contains(n)));
    }
    if open && terrain.is_empty() {
        notes.push(NO_TERRAIN_CLASSES_NOTE.to_owned());
    }
    notes
}

/// What the results say of vertical point rules that can miss a wire
/// passing **beside** a tall object below its top (2026-11-11): one note
/// per rule in `rules` (each with its point classes resolved) that has a
/// vertical requirement, is neither a screen nor "down to the ground",
/// and has a class that no rule of `rules` checks radially or screens.
/// The notes start with "NOT ON THE SAFE SIDE".
pub fn beside_notes(rules: &[(&Rule, Vec<u8>)]) -> Vec<String> {
    let mut covered = [false; 256];
    for (r, classes) in rules {
        if r.radial.is_some() || r.screen {
            for &c in classes {
                covered[c as usize] = true;
            }
        }
    }
    let mut notes: Vec<String> = Vec::new();
    for (r, classes) in rules {
        if r.vertical.is_none() || r.screen || r.to_ground.on() {
            continue;
        }
        let open: Vec<String> = classes
            .iter()
            .filter(|c| !covered[**c as usize])
            .map(u8::to_string)
            .collect();
        if open.is_empty() {
            continue;
        }
        let note = format!(
            "NOT ON THE SAFE SIDE: \"{}\": the vertical measure looks above and below each \
             point within the band in plan only — a wire passing beside a tall object below \
             its top is not found (class{} {}); set \"down to the ground\" (to_ground) for \
             buildings and masts, or check these classes radially or with a screen",
            r.name,
            if open.len() == 1 { "" } else { "es" },
            open.join(", ")
        );
        if !notes.contains(&note) {
            notes.push(note);
        }
    }
    notes
}

/// What a screen rule requires vertically ([`Rule::screen`]): no point
/// can meet it, so every point within the band is reported.
pub const SCREEN_DISTANCE: f64 = 1000.0;

/// Which wires a rule checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Wires {
    /// The sections' spans and the jumpers.
    #[default]
    Both,
    /// The sections' spans only.
    Sections,
    /// The jumpers only.
    Jumpers,
}

impl Wires {
    /// `both`, `sections` or `jumpers`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Both => "both",
            Self::Sections => "sections",
            Self::Jumpers => "jumpers",
        }
    }

    /// Reads `both`, `sections` or `jumpers`.
    pub fn parse(text: &str) -> Result<Self, String> {
        match text {
            "both" => Ok(Self::Both),
            "sections" => Ok(Self::Sections),
            "jumpers" => Ok(Self::Jumpers),
            _ => Err(format!(
                "wires = \"{text}\": give \"sections\", \"jumpers\" or \"both\""
            )),
        }
    }

    /// Whether a wire of section id `section` (`jumper:<id>` for a jumper)
    /// is checked.
    pub fn takes(self, section: &str) -> bool {
        let jumper = section.starts_with("jumper:");
        match self {
            Self::Both => true,
            Self::Sections => !jumper,
            Self::Jumpers => jumper,
        }
    }
}

impl Rule {
    /// Whether the rule checks wires of nominal voltage `kv` (none:
    /// earthed, 0 kV): its `voltages`, or every voltage.
    pub fn checks_voltage(&self, kv: Option<f64>) -> bool {
        let kv = kv.unwrap_or(0.0);
        self.voltages.is_empty() || self.voltages.iter().any(|v| (v - kv).abs() < 1e-6)
    }

    /// The requirements for a wire of voltage `kv` (none: 0 kV) at height
    /// `h` (m, the project's heights: [`Rule::altitude`]; callers give
    /// the highest point of what is measured — conservative). Use
    /// [`Rule::check_voltages`] first: above a table's last row the last
    /// row's distance is used. A screen's band grows with the altitude
    /// too (a distance of the code).
    pub fn required(&self, kv: Option<f64>, h: f64) -> Required {
        let kv = kv.unwrap_or(0.0);
        let f = Altitude::of(self.altitude.as_ref(), h);
        let at = |r: &Option<Requirement>| r.as_ref().map(|r| r.at_or_last(kv) * f);
        if self.screen {
            return Required {
                vertical: Some(SCREEN_DISTANCE),
                radial: at(&self.radial),
                band: at(&self.vertical),
            };
        }
        Required {
            vertical: at(&self.vertical),
            radial: at(&self.radial),
            band: None,
        }
    }

    /// The voltage of a pair of wires (wire rules), kV; `None` for two
    /// earthed wires.
    pub fn pair_voltage(&self, a: Option<&Potential>, b: Option<&Potential>) -> Option<f64> {
        self.pair_voltage.of(a, b)
    }

    /// Whether a requirement depends on the voltage.
    pub fn by_voltage(&self) -> bool {
        [&self.vertical, &self.radial]
            .into_iter()
            .flatten()
            .any(Requirement::by_voltage)
    }

    /// The voltages the rule meets: those of the wires (`voltages`; for
    /// wire rules, of the pairs they can make, with `others` the other
    /// lines' wires).
    fn voltages_met(
        &self,
        potentials: &[Option<Potential>],
        others: &[Option<Potential>],
    ) -> Vec<Option<f64>> {
        let pairs = |a: &[Option<Potential>], b: &[Option<Potential>]| -> Vec<Option<f64>> {
            a.iter()
                .flat_map(|x| b.iter().map(move |y| (x, y)))
                .map(|(x, y)| self.pair_voltage(x.as_ref(), y.as_ref()))
                .collect()
        };
        // The wires of the rule's voltages.
        let mine: Vec<Option<Potential>> = potentials
            .iter()
            .filter(|p| self.checks_voltage(p.map(|p| p.nominal_kv)))
            .copied()
            .collect();
        let mut v: Vec<Option<f64>> = match self.target {
            Target::Ground | Target::Points { .. } => {
                mine.iter().map(|p| p.map(|p| p.nominal_kv)).collect()
            }
            Target::SameLine { .. } => pairs(&mine, potentials),
            Target::OtherLines => pairs(&mine, others),
        };
        v.sort_by(|a, b| a.unwrap_or(0.0).total_cmp(&b.unwrap_or(0.0)));
        v.dedup();
        v
    }

    /// Checks that every voltage met has a requirement: `potentials` of
    /// this line's sections, `others` of other lines' sections.
    pub fn check_voltages(
        &self,
        potentials: &[Option<Potential>],
        others: &[Option<Potential>],
    ) -> Result<(), String> {
        for kv in self.voltages_met(potentials, others) {
            for (what, r) in [("vertical", &self.vertical), ("radial", &self.radial)] {
                if let Some(r) = r {
                    r.at(kv.unwrap_or(0.0))
                        .map_err(|e| format!("rule \"{}\": {what}: {e}", self.name))?;
                }
            }
        }
        Ok(())
    }

    /// Distance within which targets are looked for, m, for the voltages
    /// met (see [`Rule::check_voltages`]) up to height `top` (m: the
    /// highest wire point checked, so that no target is left out).
    pub fn reach(
        &self,
        potentials: &[Option<Potential>],
        others: &[Option<Potential>],
        top: f64,
    ) -> f64 {
        let met = self.voltages_met(potentials, others);
        let largest = if met.is_empty() {
            self.required(None, top).largest()
        } else {
            met.iter()
                .map(|&kv| self.required(kv, top).largest())
                .fold(0.0, f64::max)
        };
        largest + self.search_margin
    }

    /// [`Rule::reach`] in plan: a screen's band (and radial requirement)
    /// instead of its [`SCREEN_DISTANCE`] ([`Required::radial_reach`]) —
    /// how far from the wires the wire-to-wire checks of a rule file
    /// look when it holds a screen (2026-10-27); for other rules the
    /// same.
    pub fn reach_in_plan(
        &self,
        potentials: &[Option<Potential>],
        others: &[Option<Potential>],
        top: f64,
    ) -> f64 {
        if !self.screen {
            return self.reach(potentials, others, top);
        }
        let met = self.voltages_met(potentials, others);
        let kvs = if met.is_empty() { vec![None] } else { met };
        kvs.iter()
            .map(|&kv| self.required(kv, top).radial_reach())
            .fold(0.0, f64::max)
            + self.search_margin
    }

    /// Class numbers of a point rule: its classes and those of its roles
    /// (`classes_with_role`, e.g. from a LiDAR class scheme), sorted.
    pub fn point_classes(&self, classes_with_role: impl Fn(&str) -> Vec<u8>) -> Vec<u8> {
        let Target::Points { classes, roles } = &self.target else {
            return Vec::new();
        };
        let mut all = classes.clone();
        for r in roles {
            all.extend(classes_with_role(r));
        }
        all.sort_unstable();
        all.dedup();
        all
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRule {
    name: String,
    target: String,
    #[serde(default)]
    classes: Vec<u8>,
    #[serde(default)]
    roles: Vec<String>,
    #[serde(default)]
    include_same_phase: bool,
    #[serde(default)]
    vertical: Option<RawRequirement>,
    #[serde(default)]
    radial: Option<RawRequirement>,
    #[serde(default)]
    pair_voltage: Option<String>,
    #[serde(default)]
    vertical_band: Option<Length>,
    #[serde(default)]
    screen: bool,
    #[serde(default)]
    to_ground: Option<bool>,
    #[serde(default)]
    search_margin: Option<Length>,
    #[serde(default)]
    cases: Vec<String>,
    #[serde(default)]
    case_pairs: Vec<[String; 2]>,
    #[serde(default)]
    calculation: Option<ohl_line::condition::Calculation>,
    #[serde(default)]
    exclude_near_ends: Option<Length>,
    #[serde(default)]
    exclude_spans_at: Vec<String>,
    #[serde(default)]
    circuits: Option<String>,
    #[serde(default)]
    voltages: Vec<f64>,
    #[serde(default)]
    wires: Option<String>,
    #[serde(default)]
    vertical_depth: Option<Length>,
    #[serde(default)]
    surface: Option<String>,
    #[serde(default)]
    altitude: Option<RawAltitude>,
}

/// A requirement as written in a file: a distance, a table by voltage or a
/// formula.
#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum RawRequirement {
    Fixed(Length),
    Table {
        by_voltage: Vec<(f64, Length)>,
    },
    Formula {
        base: Length,
        per_kv: Length,
        #[serde(default)]
        above_kv: f64,
    },
}

impl RawRequirement {
    pub(crate) fn resolve(self) -> Result<Requirement, String> {
        let r = match self {
            Self::Fixed(l) => Requirement::Fixed(l.si()),
            Self::Table { by_voltage } => {
                let rows: Vec<(f64, f64)> =
                    by_voltage.into_iter().map(|(u, d)| (u, d.si())).collect();
                if rows.is_empty() {
                    return Err("by_voltage needs at least one row [up to kV, distance]".into());
                }
                if rows.windows(2).any(|w| w[1].0 <= w[0].0)
                    || rows.iter().any(|r| !(r.0.is_finite() && r.0 >= 0.0))
                {
                    return Err("by_voltage: voltages must be ≥ 0 and increasing".into());
                }
                Requirement::ByVoltage(rows)
            }
            Self::Formula {
                base,
                per_kv,
                above_kv,
            } => {
                if !(per_kv.si() >= 0.0 && above_kv.is_finite() && above_kv >= 0.0) {
                    return Err("formula: per_kv and above_kv must be ≥ 0".into());
                }
                Requirement::Formula {
                    base: base.si(),
                    per_kv: per_kv.si(),
                    above_kv,
                }
            }
        };
        let distances: Vec<f64> = match &r {
            Requirement::Fixed(d) => vec![*d],
            Requirement::ByVoltage(rows) => rows.iter().map(|x| x.1).collect(),
            Requirement::Formula { base, .. } => vec![*base],
        };
        if distances.iter().any(|d| d.is_nan() || *d < 0.0) {
            return Err("clearances must be ≥ 0".into());
        }
        Ok(r)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRules {
    #[serde(default)]
    format: Option<String>,
    #[serde(default)]
    version: Option<u32>,
    #[serde(default)]
    name: String,
    #[serde(default)]
    wind: Option<RawWind>,
    #[serde(default)]
    check: Option<RawCheck>,
    #[serde(default)]
    vegetation: Option<RawVegetation>,
    #[serde(default)]
    checks: Vec<String>,
    #[serde(rename = "rule", default)]
    rules: Vec<RawRule>,
    #[serde(rename = "tension_rule", default)]
    tension_rules: Vec<crate::tension::RawTensionRule>,
    #[serde(rename = "string_rule", default)]
    string_rules: Vec<crate::strings::RawStringRule>,
    #[serde(rename = "internal_rule", default)]
    internal_rules: Vec<crate::internal::RawInternalRule>,
    #[serde(rename = "lightning_rule", default)]
    lightning_rules: Vec<crate::lightning::RawLightningRule>,
    #[serde(rename = "ice_shedding_rule", default)]
    ice_shedding_rules: Vec<crate::ice_shedding::RawIceSheddingRule>,
    #[serde(default)]
    aviation: Option<RawAviation>,
    #[serde(rename = "departure_limit", default)]
    departure_limits: Vec<crate::departure_limits::RawDepartureLimit>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAviation {
    #[serde(default)]
    height_limit: Option<Length>,
    #[serde(default)]
    source: String,
}

/// The aviation height limit of a rule file (`[aviation]`, 2026-12-12,
/// optional): the height above the ground above which a structure or a
/// wire is flagged for marking, in the structure heights report. Optional
/// data: none given, nothing is checked (said); never assumed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Aviation {
    /// The limit, m above the ground (none: not checked).
    pub height_limit: Option<f64>,
    /// Where it comes from, as written (a law's article, a code's
    /// clause; empty: not said).
    pub source: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCheck {
    #[serde(default)]
    circuits: Vec<String>,
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    search_distance: Option<Length>,
    #[serde(default)]
    local: bool,
    /// The weather case group overrides (2026-10-25), replaced by `local`
    /// (2026-11-03): read and ignored.
    #[serde(default, rename = "structure_override")]
    _structure_override: bool,
    #[serde(default, rename = "section_override")]
    _section_override: bool,
    #[serde(default)]
    routes: Vec<String>,
    #[serde(default)]
    alignments: Vec<String>,
    #[serde(default)]
    cases: Vec<String>,
    #[serde(default)]
    sections: Vec<String>,
    #[serde(default)]
    wind_study_min: Option<Stress>,
    #[serde(default)]
    wind_study_cases: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWind {
    #[serde(default)]
    steps: bool,
    #[serde(default)]
    step: Option<Stress>,
    #[serde(default)]
    sides: Option<String>,
    #[serde(default)]
    arc: bool,
    #[serde(default)]
    band_margin: Option<Length>,
    #[serde(default)]
    jumper_band_margin: Option<Length>,
    #[serde(default)]
    band_spacing: Option<Stress>,
    #[serde(default)]
    band_levels: Option<usize>,
}

/// The sides the wind blows from, looking ahead along the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindSides {
    /// From the left and from the right, each in turn.
    #[default]
    Both,
    /// From the left only.
    Left,
    /// From the right only.
    Right,
}

impl WindSides {
    /// Every choice.
    pub const ALL: [WindSides; 3] = [WindSides::Both, WindSides::Left, WindSides::Right];

    /// `both`, `left` or `right`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Both => "both",
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    /// Reads `both`, `left` or `right`.
    pub fn parse(text: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|s| s.as_str() == text)
            .ok_or_else(|| format!("wind sides \"{text}\": use both, left or right"))
    }

    /// The sides, in turn.
    pub fn sides(self) -> &'static [ohl_weather::WindSide] {
        use ohl_weather::WindSide::{Left, Right};
        match self {
            Self::Both => &[Left, Right],
            Self::Left => &[Left],
            Self::Right => &[Right],
        }
    }
}

/// How the wind of a weather case is applied by the clearance windows of
/// the desktop application (`[wind]` of a rule file; `ohl line` checks the
/// final state of each case only, with the case's own wind side).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindSteps {
    /// Every wind pressure from 0 up to the case's, in steps of `step`
    /// (else the case's pressure only).
    pub stepped: bool,
    /// Step of the wind pressure, Pa.
    pub step: f64,
    /// Sides the wind blows from. A weather case with its own direction
    /// (decided 2026-11-15): both, the direction and its mirror about the
    /// line; one side, the direction alone (never turned to that side).
    pub sides: WindSides,
    /// Each span also anywhere on its **swing arc** (2026-10-20): the span
    /// swung as one about its attachment axis between still air and the
    /// full blowouts of the sides chosen, at the largest of their radii
    /// ([`crate::positions::SwingArc`]): three solves per windy case
    /// (still air, left, right) and one closed-form distance per point.
    /// Alongside the steps or alone (`[wind] arc = true`).
    pub arc: bool,
    /// The swing band's margin, m (`[wind] band_margin`, 2026-10-21):
    /// every distance to a swing arc's band is taken this much smaller.
    /// Default [`crate::positions::BAND_MARGIN`] (the measured worst
    /// excess of the intermediate pressures plus an allowance;
    /// conservative with levels ([`WindSteps::band_levels`]), not on the
    /// safe side without); a smaller value is on the user's
    /// responsibility.
    pub band_margin: f64,
    /// The jumpers' swing band margin, m (`[wind] jumper_band_margin`,
    /// decided 2026-10-21: a value of its own): every
    /// distance to a jumper's band is taken this much smaller. Default
    /// [`crate::positions::JUMPER_BAND_MARGIN`], 0 — a Simplification on
    /// the user's responsibility (the band does not hold a jumper between
    /// its blowouts; exact: the wind steps); the user enters a value for
    /// their jumpers.
    pub jumper_band_margin: f64,
    /// The swing bands' intermediate levels from each side (2026-11-16;
    /// `[wind] band_spacing`, at first a count): the band also holds the
    /// wire solved at pressures between still air and the full one at
    /// most this far apart ([`crate::positions::BandLevels::at`]), each one
    /// more solve per side. Default a level every
    /// [`crate::positions::BAND_SPACING`] (measured); none: the band of
    /// still air and the full blowouts alone, as until 2026-11-16 (not on
    /// the safe side, said).
    pub band_levels: crate::positions::BandLevels,
}

/// Default step of the wind pressure, Pa.
pub const DEFAULT_WIND_STEP: f64 = ohl_line::Defaults::PROGRAM.clearance_wind_step;

impl Default for WindSteps {
    fn default() -> Self {
        Self {
            stepped: false,
            step: DEFAULT_WIND_STEP,
            sides: WindSides::Both,
            arc: false,
            band_margin: crate::positions::BAND_MARGIN,
            jumper_band_margin: crate::positions::JUMPER_BAND_MARGIN,
            band_levels: crate::positions::BandLevels::DEFAULT,
        }
    }
}

/// What is wrong with a swing band's margin (m), if anything: it must be
/// a number ≥ 0.
pub fn band_margin_problem(m: f64) -> Option<String> {
    (!(m.is_finite() && m >= 0.0)).then(|| format!("band margin {m} m: must be ≥ 0 m"))
}

impl WindSteps {
    /// The bands' margins: the spans' and the jumpers'.
    pub fn margins(&self) -> crate::positions::BandMargins {
        crate::positions::BandMargins {
            span: self.band_margin,
            jumper: self.jumper_band_margin,
        }
    }

    /// The wind pressures checked for a case of wind pressure `full` (Pa),
    /// increasing: 0 and every step up to `full` when stepped (the last
    /// one `full`), else `full` alone. At most `max` steps above 0 (the
    /// step is made larger).
    pub fn pressures(&self, full: f64, max: usize) -> Vec<f64> {
        if full.is_nan() || full <= 0.0 {
            return vec![0.0];
        }
        if !self.stepped {
            return vec![full];
        }
        let step = self.step.max(full / max.max(1) as f64).max(1e-9);
        let n = ((full / step) - 1e-9).ceil().max(1.0) as usize;
        let mut v: Vec<f64> = (0..n).map(|k| k as f64 * step).collect();
        v.push(full);
        v
    }
}

/// A set of rules.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RuleSet {
    /// Name.
    pub name: String,
    /// Rules.
    pub rules: Vec<Rule>,
    /// How the clearance windows of the desktop application apply the
    /// wind (`[wind]`).
    pub wind: Option<WindSteps>,
    /// What the clearance windows of the desktop application solve
    /// (`[check]`).
    pub check: Option<CheckScope>,
    /// Settings of the vegetation and danger-tree check (`[vegetation]`):
    /// what a design code presets for it (with `[wind]` for its wind
    /// steps).
    pub vegetation: Option<VegetationPreset>,
    /// The checks a preset is for, as its file declares them (top-level
    /// `checks = ["vertical", "radial", "vegetation", "tension", "strings", "internal"]`,
    /// optional); empty: not declared, told from its content
    /// ([`RuleSet::is_for`]).
    pub checks: Vec<PresetCheck>,
    /// The wire tension check's rules (`[[tension_rule]]`, optional, since
    /// 2026-10-22: [`crate::tension`]); a file without them reads as
    /// before.
    pub tension_rules: Vec<crate::tension::TensionRule>,
    /// The string check's rules (`[[string_rule]]`, optional, since
    /// 2026-10-24: [`crate::strings`]); a file without them reads as
    /// before.
    pub string_rules: Vec<crate::strings::StringRule>,
    /// The internal clearance check's rules (`[[internal_rule]]`,
    /// optional, since 2026-10-25: [`crate::internal`]); a file without
    /// them reads as before.
    pub internal_rules: Vec<crate::internal::InternalRule>,
    /// The lightning shielding check's rules (`[[lightning_rule]]`,
    /// optional, since 2026-10-31: [`crate::lightning`]); a file without
    /// them reads as before.
    pub lightning_rules: Vec<crate::lightning::LightningRule>,
    /// The ice shedding check's rules (`[[ice_shedding_rule]]`,
    /// optional, since 2026-11-02: [`crate::ice_shedding`]); a file
    /// without them reads as before.
    pub ice_shedding_rules: Vec<crate::ice_shedding::IceSheddingRule>,
    /// The aviation height limit (`[aviation]`, optional, since
    /// 2026-12-12: [`Aviation`]); a file without it reads as before.
    pub aviation: Option<Aviation>,
    /// The limits of the departure angles (`[[departure_limit]]`,
    /// optional, since 2026-12-25: [`crate::departure_limits`]); a file
    /// without them reads as before.
    pub departure_limits: Vec<crate::departure_limits::DepartureLimit>,
}

/// A check a rule file (a design code's preset) is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetCheck {
    /// The vertical clearance window (rules with a vertical distance).
    Vertical,
    /// The radial clearance window (rules with a radial distance).
    Radial,
    /// The vegetation and danger-tree check (`[vegetation]`).
    Vegetation,
    /// The wire tension check (`[[tension_rule]]`, 2026-10-22).
    Tension,
    /// The string check (`[[string_rule]]`, 2026-10-24).
    Strings,
    /// The internal clearance check (`[[internal_rule]]`, 2026-10-25).
    Internal,
    /// The lightning shielding check (`[[lightning_rule]]`, 2026-10-31).
    Lightning,
    /// The ice shedding check (`[[ice_shedding_rule]]`, 2026-11-02).
    IceShedding,
}

impl PresetCheck {
    /// Every one.
    pub const ALL: [Self; 8] = [
        Self::Vertical,
        Self::Radial,
        Self::Vegetation,
        Self::Tension,
        Self::Strings,
        Self::Internal,
        Self::Lightning,
        Self::IceShedding,
    ];

    /// `"vertical"`, `"radial"`, `"vegetation"`, `"tension"`, `"strings"`,
    /// `"internal"`, `"lightning"` or `"ice-shedding"`.
    pub fn as_str(self) -> &'static str {
        match self {
            PresetCheck::Vertical => "vertical",
            PresetCheck::Radial => "radial",
            PresetCheck::Vegetation => "vegetation",
            PresetCheck::Tension => "tension",
            PresetCheck::Strings => "strings",
            PresetCheck::Internal => "internal",
            PresetCheck::Lightning => "lightning",
            PresetCheck::IceShedding => "ice-shedding",
        }
    }

    /// From its name.
    pub fn parse(text: &str) -> Result<Self, String> {
        match text {
            "vertical" => Ok(PresetCheck::Vertical),
            "radial" => Ok(PresetCheck::Radial),
            "vegetation" => Ok(PresetCheck::Vegetation),
            "tension" => Ok(PresetCheck::Tension),
            "strings" => Ok(PresetCheck::Strings),
            "internal" => Ok(PresetCheck::Internal),
            "lightning" => Ok(PresetCheck::Lightning),
            "ice-shedding" => Ok(PresetCheck::IceShedding),
            other => Err(format!(
                "checks: \"{other}\" is not vertical, radial, vegetation, tension, strings, internal, lightning or ice-shedding"
            )),
        }
    }
}

/// The settings of the vegetation and danger-tree check a rule file
/// carries (`[vegetation]`), each optional: those given replace the
/// check's, the others stay. A design-code plugin's rule preset carrying
/// it is a preset of the vegetation check (it may hold no `[[rule]]`).
///
/// ```toml
/// [vegetation]
/// classes = [42, 43]
/// clearance = { by_voltage = [[110, "5 m"], [220, "7 m"], [380, "9 m"]] }
/// root_ball = 0.05
/// fall_through_ground = false
/// fall_allowance = "2 m"
/// max_base_ground_distance = "5 m"
/// search_distance = "50 m"
/// swing_arc = false
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VegetationPreset {
    /// The LiDAR classes checked as vegetation (empty: not set).
    pub classes: Vec<u8>,
    /// Required clearance from the wires (by voltage or not).
    pub clearance: Option<Requirement>,
    /// Growth per year, m.
    pub growth_per_year: Option<f64>,
    /// Years until the next cut.
    pub years: Option<f64>,
    /// Buffer b, m.
    pub buffer: Option<f64>,
    /// Look for trees falling in.
    pub fall_in: Option<bool>,
    /// Root-ball fraction k.
    pub root_ball: Option<f64>,
    /// A falling trunk turns on through the ground (2026-11-05).
    pub fall_through_ground: Option<bool>,
    /// Clearance allowance A of a falling tree (by voltage or not).
    pub fall_allowance: Option<Requirement>,
    /// Smallest tree height, m.
    pub min_tree_height: Option<f64>,
    /// Tallest tree height, m.
    pub max_tree_height: Option<f64>,
    /// Largest distance from a tree base to the nearest ground point, m.
    pub max_base_ground_distance: Option<f64>,
    /// Search distance: half width of the corridor read, m.
    pub search_distance: Option<f64>,
    /// Each span along its swing arc too.
    pub swing_arc: Option<bool>,
    /// The weather cases the check runs in (names of the preset's weather
    /// cases, `*` `?` wildcards; empty: not named — the preset's cases no
    /// rule names, or all of them without rules).
    pub cases: Vec<String>,
}

impl VegetationPreset {
    /// As written in a rule file (`[vegetation]` and its lines), read back
    /// by [`RuleSet::parse`].
    pub fn to_toml(&self) -> String {
        let mut t = String::from("[vegetation]\n");
        if !self.classes.is_empty() {
            let c: Vec<String> = self.classes.iter().map(u8::to_string).collect();
            t.push_str(&format!("classes = [{}]\n", c.join(", ")));
        }
        let mut req = |k: &str, r: &Option<Requirement>| {
            if let Some(r) = r {
                t.push_str(&format!("{k} = {}\n", r.to_toml()));
            }
        };
        req("clearance", &self.clearance);
        req("fall_allowance", &self.fall_allowance);
        for (k, v) in [
            (
                "growth_per_year",
                self.growth_per_year.map(|v| format!("\"{v} m\"")),
            ),
            ("years", self.years.map(|v| format!("{v:?}"))),
            ("buffer", self.buffer.map(length)),
            ("root_ball", self.root_ball.map(|v| format!("{v:?}"))),
            (
                "fall_through_ground",
                self.fall_through_ground.map(|v| v.to_string()),
            ),
            ("min_tree_height", self.min_tree_height.map(length)),
            ("max_tree_height", self.max_tree_height.map(length)),
            (
                "max_base_ground_distance",
                self.max_base_ground_distance.map(length),
            ),
            ("search_distance", self.search_distance.map(length)),
            ("fall_in", self.fall_in.map(|v| v.to_string())),
            ("swing_arc", self.swing_arc.map(|v| v.to_string())),
            (
                "cases",
                (!self.cases.is_empty()).then(|| list(self.cases.iter().map(|c| quoted(c)))),
            ),
        ] {
            if let Some(v) = v {
                t.push_str(&format!("{k} = {v}\n"));
            }
        }
        t
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawVegetation {
    #[serde(default)]
    classes: Vec<u8>,
    #[serde(default)]
    clearance: Option<RawRequirement>,
    #[serde(default)]
    growth_per_year: Option<Length>,
    #[serde(default)]
    years: Option<f64>,
    #[serde(default)]
    buffer: Option<Length>,
    #[serde(default)]
    fall_in: Option<bool>,
    #[serde(default)]
    root_ball: Option<f64>,
    #[serde(default)]
    fall_through_ground: Option<bool>,
    #[serde(default)]
    fall_allowance: Option<RawRequirement>,
    #[serde(default)]
    min_tree_height: Option<Length>,
    #[serde(default)]
    max_tree_height: Option<Length>,
    #[serde(default)]
    max_base_ground_distance: Option<Length>,
    #[serde(default)]
    search_distance: Option<Length>,
    #[serde(default)]
    swing_arc: Option<bool>,
    #[serde(default)]
    cases: Vec<String>,
}

impl RawVegetation {
    fn resolve(self) -> Result<VegetationPreset, String> {
        let bad = |m: &str| Err(format!("[vegetation] {m}"));
        let len = |l: Option<Length>| l.map(|l| l.si());
        let non_negative = |v: Option<f64>| v.is_none_or(|v| v.is_finite() && v >= 0.0);
        let p = VegetationPreset {
            classes: self.classes,
            clearance: self
                .clearance
                .map(RawRequirement::resolve)
                .transpose()
                .map_err(|e| format!("[vegetation] clearance: {e}"))?,
            growth_per_year: len(self.growth_per_year),
            years: self.years,
            buffer: len(self.buffer),
            fall_in: self.fall_in,
            root_ball: self.root_ball,
            fall_through_ground: self.fall_through_ground,
            fall_allowance: self
                .fall_allowance
                .map(RawRequirement::resolve)
                .transpose()
                .map_err(|e| format!("[vegetation] fall_allowance: {e}"))?,
            min_tree_height: len(self.min_tree_height),
            max_tree_height: len(self.max_tree_height),
            max_base_ground_distance: len(self.max_base_ground_distance),
            search_distance: len(self.search_distance),
            swing_arc: self.swing_arc,
            cases: self.cases,
        };
        if ![
            p.growth_per_year,
            p.years,
            p.buffer,
            p.root_ball,
            p.min_tree_height,
            p.max_tree_height,
            p.max_base_ground_distance,
            p.search_distance,
        ]
        .into_iter()
        .all(non_negative)
        {
            return bad("values must be ≥ 0");
        }
        if p.search_distance == Some(0.0) {
            return bad("search_distance must be > 0 m");
        }
        Ok(p)
    }
}

/// Whether every circuit name `given` (a rule file's `[check]` list, a
/// window's circuits ticked; `""`: the sections without one) is the name
/// of a circuit of `line` or of its sections: else an error with the
/// names unknown and the line's circuit names (decided 2026-12-15: a
/// check that leaves out the wires of a circuit it does not know is not
/// on the safe side, so it is refused, as `--circuits` refuses an
/// unknown one). The list names circuits by name: an id is refused too,
/// with its circuit's name. The first 20 of each are listed, the others
/// counted (as [`routes_known`]).
pub fn circuits_known(line: &ohl_line::Line, given: &[String]) -> Result<(), String> {
    let mut names: Vec<&str> = line
        .circuits
        .iter()
        .map(|c| c.name.as_str())
        .chain(line.sections.iter().map(|s| s.circuit_name.as_str()))
        .filter(|n| !n.is_empty())
        .collect();
    names.sort_unstable();
    names.dedup();
    let unknown: Vec<String> = given
        .iter()
        .filter(|g| !g.is_empty() && names.binary_search(&g.as_str()).is_err())
        .map(|g| match line.circuits.iter().find(|c| &c.id == g) {
            Some(c) => format!("\"{g}\" (the id of circuit \"{}\")", c.name),
            None => format!("\"{g}\""),
        })
        .collect();
    if unknown.is_empty() {
        return Ok(());
    }
    let names: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    Err(format!(
        "[check] circuits: no circuit named {} on the line (their wires would not be \
         checked); the line's circuits: {}",
        listed(&unknown),
        listed(&names)
    ))
}

/// At most this many ids are listed in a refusal of unknown ids
/// ([`circuits_known`], [`routes_known`], [`sections_known`]); the
/// others are counted.
const IDS_LISTED: usize = 20;

/// `items` quoted and joined, the first [`IDS_LISTED`] only, then how
/// many more; `"none"` when there are none.
fn listed(items: &[String]) -> String {
    if items.is_empty() {
        return "none".to_owned();
    }
    let mut out = items
        .iter()
        .take(IDS_LISTED)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if items.len() > IDS_LISTED {
        out.push_str(&format!(" and {} more", items.len() - IDS_LISTED));
    }
    out
}

/// The refusal of the ids in `given` that are none of `own` (each an id
/// and its name, `""`: none), given under `label` (`[check] routes`,
/// `--clearance-route`) for a list `key` of objects called `kind`;
/// `None`: each one is known. A name given for an id is said as such,
/// with its object's id.
fn unknown_ids(
    label: &str,
    key: &str,
    kind: &str,
    given: &[String],
    own: &[(&str, &str)],
) -> Option<String> {
    let unknown: Vec<String> = given
        .iter()
        .filter(|g| !own.iter().any(|(id, _)| id == g))
        .map(
            |g| match own.iter().find(|(_, name)| !name.is_empty() && name == g) {
                Some((id, _)) => format!("\"{g}\" (the name of {kind} \"{id}\")"),
                None => format!("\"{g}\""),
            },
        )
        .collect();
    if unknown.is_empty() {
        return None;
    }
    let ids: Vec<String> = own.iter().map(|(id, _)| format!("\"{id}\"")).collect();
    Some(format!(
        "{label}: no {kind} with the id {} on the line (their wires would not be \
         checked); the line's {key}: {}",
        listed(&unknown),
        listed(&ids)
    ))
}

/// Whether every route and alignment id given (a rule file's `[check]`
/// lists, a window's routes ticked) is one of `line`: else an error with
/// the ids unknown and the line's ids of that kind, the first
/// 20 of each (decided 2026-12-15, as [`circuits_known`]: an
/// unknown id chose no wire, so the check left out the wires it was
/// meant to take, unsaid). A name given where an id is expected is
/// refused as such, with its object's id.
pub fn routes_known(
    line: &ohl_line::Line,
    routes: &[String],
    alignments: &[String],
) -> Result<(), String> {
    routes_known_as(
        line,
        routes,
        alignments,
        ["[check] routes", "[check] alignments"],
    )
}

/// [`routes_known`] for ids given elsewhere than a rule file, each list
/// refused under its own label (`["--clearance-route",
/// "--clearance-alignment"]` of `ohl line`, decided 2026-12-15: the same
/// words as a rule file's refusal).
pub fn routes_known_as(
    line: &ohl_line::Line,
    routes: &[String],
    alignments: &[String],
    labels: [&str; 2],
) -> Result<(), String> {
    let r: Vec<(&str, &str)> = line
        .routes
        .iter()
        .map(|r| (r.id.as_str(), r.name.as_str()))
        .collect();
    let a: Vec<(&str, &str)> = line
        .alignments
        .iter()
        .map(|a| (a.id.as_str(), a.name.as_str()))
        .collect();
    let said: Vec<String> = [
        unknown_ids(labels[0], "routes", "route", routes, &r),
        unknown_ids(labels[1], "alignments", "alignment", alignments, &a),
    ]
    .into_iter()
    .flatten()
    .collect();
    if said.is_empty() {
        Ok(())
    } else {
        Err(said.join("; "))
    }
}

/// Whether every section id given (a rule file's `[check] sections`, a
/// window's sections ticked) is a section of `line`: else an error with
/// the ids unknown and the line's section ids, the first 20
/// of each (decided 2026-12-15, as [`routes_known`]).
pub fn sections_known(line: &ohl_line::Line, sections: &[String]) -> Result<(), String> {
    let s: Vec<(&str, &str)> = line.sections.iter().map(|s| (s.id.as_str(), "")).collect();
    unknown_ids("[check] sections", "sections", "section", sections, &s).map_or(Ok(()), Err)
}

/// What a desktop clearance window solves (`[check]` of a rule file).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CheckScope {
    /// The circuits checked, by circuit name (`""`: the sections without
    /// one); empty: every circuit.
    pub circuits: Vec<String>,
    /// Every section solved by this method (its own condition kept);
    /// `None`: each section's own calculation.
    pub method: Option<Method>,
    /// LiDAR points farther from the wires are ignored, m (`None`: as
    /// far as the rules reach).
    pub search_distance: Option<f64>,
    /// **Use local conditions** ticked (decided 2026-11-03; replaces the
    /// structure and section overrides of 2026-10-25): the check computes
    /// on the line with its structures' local conditions on the spans.
    pub local: bool,
    /// The routes checked, by id (decided 2026-10-27): with
    /// [`CheckScope::alignments`] empty too, the whole line; else only the
    /// sections and jumpers on a route or an alignment chosen
    /// ([`ohl_line::Line::wires_on`]).
    pub routes: Vec<String>,
    /// The alignments checked, by id (besides whole routes).
    pub alignments: Vec<String>,
    /// The weather cases run, by name (`*` `?` wildcards; decided
    /// 2026-10-28: the Clearances window runs every case of its rules);
    /// empty: every case of the rules.
    pub cases: Vec<String>,
    /// The sections checked, by id (decided 2026-10-28: the scope of every
    /// check window); empty: every section (of the circuits and routes).
    pub sections: Vec<String>,
    /// The least wind pressure a structure's wind study gives in the
    /// internal clearance check, Pa (decided 2026-11-04: "make the wind
    /// study local"; a design code's bound, before a weather case group's
    /// `structure_wind_min`): a structure's `local.wind_study` below it is
    /// taken at it, said. None: no least.
    pub wind_study_min: Option<f64>,
    /// The weather cases that take the structures' wind study in the
    /// internal clearance check, by name (`*` `?` wildcards; before, a
    /// weather case group's cases); empty: every case of the rules with
    /// wind.
    pub wind_study_cases: Vec<String>,
}

impl CheckScope {
    /// Whether it changes nothing (every circuit, each section's method,
    /// no override).
    pub fn is_empty(&self) -> bool {
        self.circuits.is_empty()
            && self.routes.is_empty()
            && self.alignments.is_empty()
            && self.cases.is_empty()
            && self.sections.is_empty()
            && self.method.is_none()
            && self.search_distance.is_none()
            && !self.local
            && self.wind_study_min.is_none()
            && self.wind_study_cases.is_empty()
    }

    /// Whether weather case `name` takes the structures' wind study (its
    /// list, or every case: the caller keeps the cases with wind).
    pub fn takes_wind_study(&self, name: &str) -> bool {
        self.wind_study_cases.is_empty()
            || self
                .wind_study_cases
                .iter()
                .any(|c| ohl_core::pattern::matches(c, name))
    }

    /// Whether weather case `name` is run (its list, or every case).
    pub fn takes_case(&self, name: &str) -> bool {
        self.cases.is_empty()
            || self
                .cases
                .iter()
                .any(|c| ohl_core::pattern::matches(c, name))
    }

    /// Whether a section of circuit `name` is checked.
    pub fn takes_circuit(&self, name: &str) -> bool {
        self.circuits.is_empty() || self.circuits.iter().any(|c| c == name)
    }

    /// Whether every circuit it names is a circuit of `line` (see
    /// [`circuits_known`]): else the error, with the names given and the
    /// line's circuits.
    pub fn circuits_known(&self, line: &ohl_line::Line) -> Result<(), String> {
        circuits_known(line, &self.circuits)
    }

    /// Whether every route and alignment it names is one of `line` (see
    /// [`routes_known`]): else the error, with the ids given that the
    /// line lacks and the line's ids. (`sections` is read by the windows
    /// that take it, through their scope: [`sections_known`].)
    pub fn routes_known(&self, line: &ohl_line::Line) -> Result<(), String> {
        routes_known(line, &self.routes, &self.alignments)
    }

    /// The sections and jumpers of `line` on the routes and alignments
    /// chosen ([`ohl_line::Line::wires_on`]); `None`: none chosen, the
    /// whole line.
    pub fn wires_on(
        &self,
        line: &ohl_line::Line,
    ) -> Option<(
        std::collections::BTreeSet<String>,
        std::collections::BTreeSet<String>,
    )> {
        (!(self.routes.is_empty() && self.alignments.is_empty()))
            .then(|| line.wires_on(&self.routes, &self.alignments))
    }
}

/// A calculation method's name in rule files (`fe`, `rs`).
pub fn method_name(m: Method) -> &'static str {
    match m {
        Method::Fe => "fe",
        Method::Rs => "rs",
    }
}

/// A calculation method from its name in rule files.
pub fn parse_method(text: &str) -> Result<Method, String> {
    match text.trim().to_lowercase().as_str() {
        "fe" => Ok(Method::Fe),
        "rs" => Ok(Method::Rs),
        other => Err(format!(
            "method \"{other}\": use fe (finite elements) or rs (ruling span)"
        )),
    }
}

/// Default horizontal band for vertical clearance to points, m.
pub const DEFAULT_VERTICAL_BAND: f64 = ohl_line::Defaults::PROGRAM.clearance_vertical_band;
/// Default search margin, m.
pub const DEFAULT_SEARCH_MARGIN: f64 = ohl_line::Defaults::PROGRAM.clearance_search_margin;

/// What a rule file's rules take where they give none: the program's
/// ([`Default`]) or a project's default values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RuleDefaults {
    /// `[wind]` step, Pa.
    pub wind_step: f64,
    /// Vertical band to points, m.
    pub vertical_band: f64,
    /// Search margin, m.
    pub search_margin: f64,
}

impl Default for RuleDefaults {
    fn default() -> Self {
        Self {
            wind_step: DEFAULT_WIND_STEP,
            vertical_band: DEFAULT_VERTICAL_BAND,
            search_margin: DEFAULT_SEARCH_MARGIN,
        }
    }
}

impl From<&ohl_line::Defaults> for RuleDefaults {
    fn from(d: &ohl_line::Defaults) -> Self {
        Self {
            wind_step: d.clearance_wind_step,
            vertical_band: d.clearance_vertical_band,
            search_margin: d.clearance_search_margin,
        }
    }
}

impl RuleSet {
    /// Parses and checks a rule set (the program's defaults where a rule
    /// gives none).
    pub fn parse(text: &str) -> Result<Self, String> {
        Self::parse_with(text, &RuleDefaults::default())
    }

    /// Reads a rule file with a project's default values
    /// ([`RuleSet::parse_with`]).
    pub fn load_with(path: &Path, defaults: &RuleDefaults) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse_with(&text, defaults).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Parses and checks a rule set, `defaults` where a rule gives none.
    pub fn parse_with(text: &str, defaults: &RuleDefaults) -> Result<Self, String> {
        let raw: RawRules = toml::from_str(text).map_err(|e| e.to_string())?;
        ohl_core::files::check_header(
            raw.format.as_deref(),
            raw.version,
            RULE_FILE_FORMAT,
            RULE_FILE_VERSION,
            "rule",
        )?;
        let rules = raw
            .rules
            .into_iter()
            .map(|r| {
                let bad = |m: &str| Err(format!("rule \"{}\": {m}", r.name));
                let target = match r.target.as_str() {
                    "ground" => Target::Ground,
                    "points" => {
                        if r.classes.is_empty() && r.roles.is_empty() {
                            return bad("a points rule needs classes and/or roles");
                        }
                        Target::Points {
                            classes: r.classes.clone(),
                            roles: r.roles.clone(),
                        }
                    }
                    "same_line" => Target::SameLine {
                        include_same_phase: r.include_same_phase,
                    },
                    "other_lines" => Target::OtherLines,
                    other => {
                        return bad(&format!(
                            "target \"{other}\" is not ground, points, same_line or other_lines"
                        ));
                    }
                };
                if !matches!(target, Target::Points { .. })
                    && (!r.classes.is_empty() || !r.roles.is_empty())
                {
                    return bad("classes and roles are for points rules");
                }
                let surface = r.surface.as_deref().map(str::trim).map(str::to_owned);
                if surface.as_deref() == Some("") {
                    return bad("surface: give the name of a terrain surface");
                }
                if surface.is_some() && target != Target::Ground {
                    return bad("surface is for ground rules (a terrain surface by name)");
                }
                let resolve =
                    |x: Option<RawRequirement>| x.map(RawRequirement::resolve).transpose();
                let (vertical, radial) = match (resolve(r.vertical), resolve(r.radial)) {
                    (Ok(v), Ok(rad)) => (v, rad),
                    (Err(e), _) | (_, Err(e)) => return bad(&e),
                };
                if vertical.is_none() && radial.is_none() {
                    return bad("give a vertical and/or a radial clearance");
                }
                let pair_voltage = match r.pair_voltage.as_deref().map(PairVoltage::parse) {
                    None => PairVoltage::Higher,
                    Some(Ok(p)) => p,
                    Some(Err(e)) => return bad(&e),
                };
                if r.pair_voltage.is_some()
                    && !matches!(target, Target::SameLine { .. } | Target::OtherLines)
                {
                    return bad("pair_voltage is for wire rules (same_line, other_lines)");
                }
                if !r.case_pairs.is_empty()
                    && !matches!(target, Target::SameLine { .. } | Target::OtherLines)
                {
                    return bad("case_pairs are for wire rules (same_line, other_lines)");
                }
                let circuits = match r.circuits.as_deref() {
                    None | Some("any") => CircuitFilter::Any,
                    Some("same") => CircuitFilter::Same,
                    Some("different") => CircuitFilter::Different,
                    Some(other) => {
                        return bad(&format!("circuits \"{other}\": use any, same or different"));
                    }
                };
                if r.circuits.is_some() && !matches!(target, Target::SameLine { .. }) {
                    return bad("circuits is for same_line rules");
                }
                let not_negative = |l: Option<Length>| l.is_none_or(|l| l.si() >= 0.0);
                if !not_negative(r.vertical_band)
                    || !not_negative(r.search_margin)
                    || !not_negative(r.vertical_depth)
                {
                    return bad("vertical_band, vertical_depth and search_margin must be ≥ 0");
                }
                if r.voltages.iter().any(|v| !(v.is_finite() && *v >= 0.0)) {
                    return bad("voltages must be ≥ 0 kV");
                }
                if r.screen
                    && (vertical.is_none() || !matches!(target, Target::Points { .. }))
                {
                    return bad(
                        "screen: a vertical requirement (the band in plan) and a point target needed",
                    );
                }
                let to_ground = r.to_ground == Some(true);
                if to_ground && (vertical.is_none() || !matches!(target, Target::Points { .. }))
                {
                    return bad(
                        "to_ground: a vertical requirement and a point target needed (each \
                         point stands for the height from the ground up to it)",
                    );
                }
                if to_ground && r.screen {
                    return bad(
                        "to_ground with screen: a screen reports every point within its band \
                         at any height already",
                    );
                }
                let band = if matches!(target, Target::Ground) {
                    0.0
                } else {
                    defaults.vertical_band
                };
                let altitude = match r.altitude {
                    Some(a) => match a.resolve() {
                        Ok(a) => Some(a),
                        Err(e) => return bad(&e),
                    },
                    None => None,
                };
                Ok(Rule {
                    name: r.name,
                    target,
                    vertical,
                    radial,
                    pair_voltage,
                    vertical_band: r.vertical_band.map_or(band, |l| l.si()),
                    search_margin: r.search_margin.map_or(defaults.search_margin, |l| l.si()),
                    cases: r.cases,
                    case_pairs: r.case_pairs,
                    calculation: r.calculation,
                    exclude_near_ends: r.exclude_near_ends.map_or(0.0, |l| l.si().max(0.0)),
                    exclude_spans_at: r.exclude_spans_at,
                    circuits,
                    voltages: r.voltages,
                    wires: r.wires.as_deref().map_or(Ok(Wires::Both), Wires::parse)?,
                    vertical_depth: r.vertical_depth.map_or(0.0, |l| l.si()),
                    stated: Stated {
                        band: r.vertical_band.is_some(),
                        depth: r.vertical_depth.is_some(),
                    },
                    surface,
                    screen: r.screen,
                    to_ground: r.to_ground.map_or(ToGround::ByTerrain, ToGround::Given),
                    altitude,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let wind = raw
            .wind
            .map(|w| -> Result<WindSteps, String> {
                let step = w.step.map_or(defaults.wind_step, |s| s.si());
                if !(step.is_finite() && step > 0.0) {
                    return Err("[wind] step must be > 0 Pa".into());
                }
                let band_margin = w
                    .band_margin
                    .map_or(crate::positions::BAND_MARGIN, |l| l.si());
                if let Some(e) = band_margin_problem(band_margin) {
                    return Err(format!("[wind] {e}"));
                }
                let jumper_band_margin = w
                    .jumper_band_margin
                    .map_or(crate::positions::JUMPER_BAND_MARGIN, |l| l.si());
                if let Some(e) = band_margin_problem(jumper_band_margin) {
                    return Err(format!("[wind] jumper {e}"));
                }
                // The spacing (2026-11-16); an older file's count read as
                // it asked (2026-11-16: never fewer levels than then).
                let band_levels = match (w.band_spacing, w.band_levels) {
                    (Some(s), _) => crate::positions::BandLevels::every(s.si()),
                    (None, Some(n)) => crate::positions::BandLevels::from_count(n),
                    (None, None) => crate::positions::BandLevels::DEFAULT,
                };
                if let Some(e) = band_levels.problem() {
                    return Err(format!("[wind] {e}"));
                }
                Ok(WindSteps {
                    band_margin,
                    jumper_band_margin,
                    band_levels,
                    stepped: w.steps,
                    step,
                    sides: w
                        .sides
                        .as_deref()
                        .map_or(Ok(WindSides::Both), WindSides::parse)?,
                    arc: w.arc,
                })
            })
            .transpose()?;
        let check = raw
            .check
            .map(|c| -> Result<CheckScope, String> {
                let search_distance = c.search_distance.map(|l| l.si());
                if search_distance.is_some_and(|d| !(d.is_finite() && d > 0.0)) {
                    return Err("[check] search_distance must be > 0 m".into());
                }
                let wind_study_min = c.wind_study_min.map(|p| p.si());
                if wind_study_min.is_some_and(|p| !(p.is_finite() && p > 0.0)) {
                    return Err("[check] wind_study_min must be > 0 Pa".into());
                }
                Ok(CheckScope {
                    wind_study_min,
                    wind_study_cases: c.wind_study_cases,
                    search_distance,
                    local: c.local,
                    circuits: c.circuits,
                    routes: c.routes,
                    alignments: c.alignments,
                    cases: c.cases,
                    sections: c.sections,
                    method: c
                        .method
                        .as_deref()
                        .map(parse_method)
                        .transpose()
                        .map_err(|e| format!("[check] {e}"))?,
                })
            })
            .transpose()?;
        let vegetation = raw.vegetation.map(RawVegetation::resolve).transpose()?;
        let checks = raw
            .checks
            .iter()
            .map(|c| PresetCheck::parse(c))
            .collect::<Result<Vec<_>, _>>()?;
        let tension_rules = raw
            .tension_rules
            .into_iter()
            .map(crate::tension::RawTensionRule::resolve)
            .collect::<Result<Vec<_>, _>>()?;
        let string_rules = raw
            .string_rules
            .into_iter()
            .map(crate::strings::RawStringRule::resolve)
            .collect::<Result<Vec<_>, _>>()?;
        let internal_rules = raw
            .internal_rules
            .into_iter()
            .map(crate::internal::RawInternalRule::resolve)
            .collect::<Result<Vec<_>, _>>()?;
        let lightning_rules = raw
            .lightning_rules
            .into_iter()
            .map(crate::lightning::RawLightningRule::resolve)
            .collect::<Result<Vec<_>, _>>()?;
        let ice_shedding_rules = raw
            .ice_shedding_rules
            .into_iter()
            .map(crate::ice_shedding::RawIceSheddingRule::resolve)
            .collect::<Result<Vec<_>, _>>()?;
        let aviation = match raw.aviation {
            None => None,
            Some(a) => {
                let height_limit = a.height_limit.map(|l| l.si());
                if height_limit.is_some_and(|h| !(h.is_finite() && h > 0.0)) {
                    return Err("[aviation] height_limit: a height above 0".into());
                }
                Some(Aviation {
                    height_limit,
                    source: a.source,
                })
            }
        };
        let departure_limits = raw
            .departure_limits
            .into_iter()
            .map(crate::departure_limits::RawDepartureLimit::resolve)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            name: raw.name,
            rules,
            wind,
            check,
            vegetation,
            checks,
            tension_rules,
            string_rules,
            internal_rules,
            lightning_rules,
            ice_shedding_rules,
            aviation,
            departure_limits,
        })
    }

    /// Reads a rule file.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// A single vertical ground clearance rule.
    pub fn ground(vertical: f64) -> Self {
        Self {
            name: "ground".into(),
            rules: vec![Rule {
                name: "ground".into(),
                target: Target::Ground,
                vertical: Some(Requirement::Fixed(vertical)),
                radial: None,
                pair_voltage: PairVoltage::Higher,
                vertical_band: 0.0,
                search_margin: DEFAULT_SEARCH_MARGIN,
                cases: Vec::new(),
                case_pairs: Vec::new(),
                calculation: None,
                exclude_near_ends: 0.0,
                exclude_spans_at: Vec::new(),
                circuits: CircuitFilter::Any,
                voltages: Vec::new(),
                wires: Wires::Both,
                vertical_depth: 0.0,
                stated: Stated::default(),
                surface: None,
                screen: false,
                to_ground: ToGround::ByTerrain,
                altitude: None,
            }],
            wind: None,
            check: None,
            vegetation: None,
            checks: Vec::new(),
            tension_rules: Vec::new(),
            string_rules: Vec::new(),
            internal_rules: Vec::new(),
            lightning_rules: Vec::new(),
            ice_shedding_rules: Vec::new(),
            aviation: None,
            departure_limits: Vec::new(),
        }
    }

    /// Whether it is (a preset) for `check`: as its `checks` declare, else
    /// by its content — the vertical window: a rule with a vertical
    /// distance; the radial window: one with a radial distance; the
    /// vegetation check: a `[vegetation]` table.
    pub fn is_for(&self, check: PresetCheck) -> bool {
        if !self.checks.is_empty() {
            return self.checks.contains(&check);
        }
        match check {
            PresetCheck::Vertical => self.rules.iter().any(|r| r.vertical.is_some()),
            PresetCheck::Radial => self.rules.iter().any(|r| r.radial.is_some()),
            PresetCheck::Vegetation => self.vegetation.is_some(),
            PresetCheck::Tension => !self.tension_rules.is_empty(),
            PresetCheck::Strings => !self.string_rules.is_empty(),
            PresetCheck::Internal => !self.internal_rules.is_empty(),
            PresetCheck::Lightning => !self.lightning_rules.is_empty(),
            PresetCheck::IceShedding => !self.ice_shedding_rules.is_empty(),
        }
    }

    /// The oldest format version that holds the set: 4 with a limit of the
    /// departure angles, 3 with an aviation limit, 2 with a rule "down
    /// to the ground" ([`Rule::to_ground`]), a tension rule limited by
    /// a catenary constant or a tension, an internal rule's insulation or
    /// a string rule's strength factor, else 1 — so a file without them
    /// is still read by an older program.
    pub fn written_version(&self) -> u32 {
        if !self.departure_limits.is_empty() {
            return RULE_FILE_VERSION;
        }
        if self.aviation.is_some() {
            return BEFORE_DEPARTURE_LIMIT_VERSION;
        }
        if self.rules.iter().any(|r| r.to_ground.given().is_some())
            || self.tension_rules.iter().any(|r| r.since_version_2())
            || self.internal_rules.iter().any(|r| r.insulation.is_some())
            || self
                .string_rules
                .iter()
                .any(|r| r.strength_factor.is_some())
        {
            BEFORE_AVIATION_VERSION
        } else {
            BEFORE_TO_GROUND_VERSION
        }
    }

    /// The rule file's text (TOML), read back by [`RuleSet::parse`] as the
    /// same set.
    pub fn to_toml(&self) -> String {
        use std::fmt::Write;
        let mut t = format!(
            "format = \"{RULE_FILE_FORMAT}\"\nversion = {}\nname = {}\n",
            self.written_version(),
            quoted(&self.name)
        );
        if !self.checks.is_empty() {
            let _ = writeln!(
                t,
                "checks = {}",
                list(self.checks.iter().map(|c| quoted(c.as_str())))
            );
        }
        if let Some(w) = &self.wind {
            let _ = write!(
                t,
                "\n# How the desktop clearance windows apply the wind (ohl line: the final state).\n[wind]\nsteps = {}\nstep = \"{} Pa\"\nsides = \"{}\"\n",
                w.stepped,
                w.step,
                w.sides.as_str()
            );
            // Written only when on: a file without it reads as before.
            if w.arc {
                t.push_str("arc = true\n");
            }
            // Written only when not the default (2026-10-21): a file
            // without it is written as before.
            if w.band_margin != crate::positions::BAND_MARGIN {
                let _ = writeln!(t, "band_margin = {}", length(w.band_margin));
            }
            if w.jumper_band_margin != crate::positions::JUMPER_BAND_MARGIN {
                let _ = writeln!(t, "jumper_band_margin = {}", length(w.jumper_band_margin));
            }
            let levels = w.band_levels;
            match levels.count {
                // An older file's count, kept until the spacing is set.
                Some(n) => {
                    let _ = writeln!(t, "band_levels = {n}");
                }
                None if levels != crate::positions::BandLevels::DEFAULT => {
                    let _ = writeln!(t, "band_spacing = \"{} Pa\"", levels.spacing);
                }
                None => {}
            }
        }
        if let Some(c) = self.check.as_ref().filter(|c| !c.is_empty()) {
            t.push_str("\n# What the desktop clearance windows solve (ohl line: every circuit, each section's method).\n[check]\n");
            if !c.circuits.is_empty() {
                let _ = writeln!(
                    t,
                    "circuits = {}",
                    list(c.circuits.iter().map(|n| quoted(n)))
                );
            }
            if !c.routes.is_empty() {
                let _ = writeln!(t, "routes = {}", list(c.routes.iter().map(|n| quoted(n))));
            }
            if !c.alignments.is_empty() {
                let _ = writeln!(
                    t,
                    "alignments = {}",
                    list(c.alignments.iter().map(|n| quoted(n)))
                );
            }
            if !c.cases.is_empty() {
                let _ = writeln!(t, "cases = {}", list(c.cases.iter().map(|n| quoted(n))));
            }
            if !c.sections.is_empty() {
                let _ = writeln!(
                    t,
                    "sections = {}",
                    list(c.sections.iter().map(|n| quoted(n)))
                );
            }
            if let Some(m) = c.method {
                let _ = writeln!(t, "method = \"{}\"", method_name(m));
            }
            if let Some(d) = c.search_distance {
                let _ = writeln!(t, "search_distance = {}", length(d));
            }
            if c.local {
                t.push_str("local = true\n");
            }
            if let Some(p) = c.wind_study_min {
                let _ = writeln!(t, "wind_study_min = \"{p} Pa\"");
            }
            if !c.wind_study_cases.is_empty() {
                let _ = writeln!(
                    t,
                    "wind_study_cases = {}",
                    list(c.wind_study_cases.iter().map(|n| quoted(n)))
                );
            }
        }
        if let Some(v) = &self.vegetation {
            t.push_str("\n# The vegetation and danger-tree check.\n");
            t.push_str(&v.to_toml());
        }
        for r in &self.rules {
            t.push_str(&r.to_toml());
        }
        for r in &self.tension_rules {
            t.push_str(&r.to_toml());
        }
        for r in &self.string_rules {
            t.push_str(&r.to_toml());
        }
        for r in &self.internal_rules {
            t.push_str(&r.to_toml());
        }
        for r in &self.lightning_rules {
            t.push_str(&r.to_toml());
        }
        for r in &self.ice_shedding_rules {
            t.push_str(&r.to_toml());
        }
        if let Some(a) = &self.aviation {
            t.push_str(
                "\n# The aviation height limit of the structure heights report.\n[aviation]\n",
            );
            if let Some(h) = a.height_limit {
                let _ = writeln!(t, "height_limit = {}", length(h));
            }
            if !a.source.is_empty() {
                let _ = writeln!(t, "source = {}", quoted(&a.source));
            }
        }
        for l in &self.departure_limits {
            t.push_str(&l.to_toml());
        }
        t
    }

    /// Writes the rule file.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        ohl_files::write_whole(path, self.to_toml().as_bytes())
            .map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// Horizontal band of vertical clearances when a rule gives none: the
/// ground straight below the wire, points within
/// [`DEFAULT_VERTICAL_BAND`].
pub(crate) fn default_band(target: &Target) -> f64 {
    if matches!(target, Target::Ground) {
        0.0
    } else {
        DEFAULT_VERTICAL_BAND
    }
}

/// `text` as a TOML string.
fn quoted(text: &str) -> String {
    let mut s = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            c if c.is_control() => s.push_str(&format!("\\u{:04X}", c as u32)),
            c => s.push(c),
        }
    }
    s.push('"');
    s
}

/// A length in a rule file.
fn length(m: f64) -> String {
    format!("\"{m} m\"")
}

fn list(items: impl Iterator<Item = String>) -> String {
    format!("[{}]", items.collect::<Vec<_>>().join(", "))
}

impl Rule {
    /// The rule as a `[[rule]]` table of a rule file.
    pub fn to_toml(&self) -> String {
        use std::fmt::Write;
        let mut t = format!("\n[[rule]]\nname = {}\n", quoted(&self.name));
        let target = match &self.target {
            Target::Ground => "ground",
            Target::Points { .. } => "points",
            Target::SameLine { .. } => "same_line",
            Target::OtherLines => "other_lines",
        };
        let _ = writeln!(t, "target = \"{target}\"");
        match &self.target {
            Target::Points { classes, roles } => {
                if !classes.is_empty() {
                    let _ = writeln!(t, "classes = {}", list(classes.iter().map(u8::to_string)));
                }
                if !roles.is_empty() {
                    let _ = writeln!(t, "roles = {}", list(roles.iter().map(|r| quoted(r))));
                }
            }
            Target::SameLine {
                include_same_phase: true,
            } => t.push_str("include_same_phase = true\n"),
            _ => {}
        }
        if let Some(s) = &self.surface {
            let _ = writeln!(t, "surface = {}", quoted(s));
        }
        for (key, r) in [("vertical", &self.vertical), ("radial", &self.radial)] {
            if let Some(r) = r {
                let _ = writeln!(t, "{key} = {}", r.to_toml());
            }
        }
        match self.pair_voltage {
            PairVoltage::Higher => {}
            PairVoltage::Sum => t.push_str("pair_voltage = \"sum\"\n"),
            PairVoltage::Difference => t.push_str("pair_voltage = \"difference\"\n"),
        }
        if self.screen {
            t.push_str("screen = true\n");
        }
        // Only what the rule itself gives: "not given" stays not given
        // (also when a run took it by default).
        if let Some(v) = self.to_ground.given() {
            let _ = writeln!(t, "to_ground = {v}");
        }
        // Also when stated at the default (a window's zone, 2026-11-12):
        // read back as stated.
        if self.stated.band || self.vertical_band != default_band(&self.target) {
            let _ = writeln!(t, "vertical_band = {}", length(self.vertical_band));
        }
        if self.stated.depth || self.vertical_depth != 0.0 {
            let _ = writeln!(t, "vertical_depth = {}", length(self.vertical_depth));
        }
        if self.search_margin != DEFAULT_SEARCH_MARGIN {
            let _ = writeln!(t, "search_margin = {}", length(self.search_margin));
        }
        if !self.voltages.is_empty() {
            let _ = writeln!(
                t,
                "voltages = {}",
                list(self.voltages.iter().map(|v| format!("{v:?}")))
            );
        }
        if self.wires != Wires::Both {
            let _ = writeln!(t, "wires = \"{}\"", self.wires.as_str());
        }
        if !self.cases.is_empty() {
            let _ = writeln!(t, "cases = {}", list(self.cases.iter().map(|c| quoted(c))));
        }
        if !self.case_pairs.is_empty() {
            let _ = writeln!(
                t,
                "case_pairs = {}",
                list(self.case_pairs.iter().map(|[a, b]| format!(
                    "[{}, {}]",
                    quoted(a),
                    quoted(b)
                )))
            );
        }
        t.push_str(&crate::calculation::toml_line(self.calculation));
        if self.exclude_near_ends != 0.0 {
            let _ = writeln!(t, "exclude_near_ends = {}", length(self.exclude_near_ends));
        }
        if !self.exclude_spans_at.is_empty() {
            let _ = writeln!(
                t,
                "exclude_spans_at = {}",
                list(self.exclude_spans_at.iter().map(|c| quoted(c)))
            );
        }
        match self.circuits {
            CircuitFilter::Any => {}
            CircuitFilter::Same => t.push_str("circuits = \"same\"\n"),
            CircuitFilter::Different => t.push_str("circuits = \"different\"\n"),
        }
        if let Some(a) = &self.altitude {
            let _ = writeln!(t, "altitude = {}", a.to_toml());
        }
        t
    }
}

#[cfg(test)]
mod to_ground_tests {
    use super::*;

    const POINTS: &str = "[[rule]]\nname = \"Buildings\"\ntarget = \"points\"\nclasses = [6]\n";

    /// `to_ground` (2026-11-11): optional, off by default; a file without
    /// it is written as version 1 and read as before, one with it as
    /// version 2 and read back the same; a newer version is refused.
    #[test]
    fn to_ground_is_optional_and_raises_the_version_only_when_used() {
        let old = RuleSet::parse(&format!(
            "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"x\"\n{POINTS}vertical = 5.0\n"
        ))
        .unwrap();
        assert_eq!(old.rules[0].to_ground, ToGround::ByTerrain);
        assert!(!old.rules[0].to_ground.on());
        assert_eq!(old.written_version(), 1);
        let text = old.to_toml();
        assert!(text.contains("version = 1\n") && !text.contains("to_ground"));
        assert_eq!(RuleSet::parse(&text).unwrap(), old);

        let mut new = old.clone();
        new.rules[0].to_ground = ToGround::Given(true);
        let text = new.to_toml();
        assert!(text.contains("version = 2\n") && text.contains("to_ground = true\n"));
        assert_eq!(RuleSet::parse(&text).unwrap(), new);
        let e = RuleSet::parse(&text.replace("version = 2", "version = 5")).unwrap_err();
        assert!(e.contains("newer than supported"), "{e}");
    }

    /// `[aviation]` (2026-12-12): optional; a file without it is written
    /// and read as before; with it, version 3, read back the same; an
    /// empty table is unchecked (no limit); a limit must be above 0.
    #[test]
    fn the_aviation_limit_is_optional_and_raises_the_version_only_when_given() {
        let head = "format = \"ohl-clearance-rules\"\nversion = 3\nname = \"x\"\n";
        let none = RuleSet::parse(&format!("{head}{POINTS}vertical = 5.0\n")).unwrap();
        assert_eq!(none.aviation, None);
        assert_eq!(none.written_version(), 1);
        assert!(!none.to_toml().contains("[aviation]"));
        let set = RuleSet::parse(&format!(
            "{head}[aviation]\nheight_limit = \"60 m\"\nsource = \"a law, article 1\"\n"
        ))
        .unwrap();
        assert_eq!(
            set.aviation,
            Some(Aviation {
                height_limit: Some(60.0),
                source: "a law, article 1".into(),
            })
        );
        assert_eq!(set.written_version(), 3);
        let text = set.to_toml();
        assert!(text.contains("version = 3\n") && text.contains("height_limit = \"60 m\"\n"));
        assert_eq!(RuleSet::parse(&text).unwrap(), set);
        // Empty: no limit, not checked.
        let empty = RuleSet::parse(&format!("{head}[aviation]\n")).unwrap();
        assert_eq!(empty.aviation, Some(Aviation::default()));
        assert_eq!(RuleSet::parse(&empty.to_toml()).unwrap(), empty);
        let e = RuleSet::parse(&format!("{head}[aviation]\nheight_limit = \"0 m\"\n")).unwrap_err();
        assert!(e.contains("height_limit"), "{e}");
        let e = RuleSet::parse(&format!("{head}[aviation]\nlimit = 3\n")).unwrap_err();
        assert!(e.contains("unknown field"), "{e}");
    }

    /// By the terrain's classes (decided 2026-11-11): a rule that does not
    /// give `to_ground` takes it when all its classes are classes the
    /// terrain surface is built from, said; with only some of them it is
    /// left off and says which are and which are not; an explicit value
    /// always wins; with no terrain class known the run says so and the
    /// "not on the safe side" note stays. A file never gets the default
    /// written into it.
    #[test]
    fn to_ground_by_default_for_the_terrains_classes() {
        let rule = |classes: &str, extra: &str| {
            format!(
                "[[rule]]\nname = \"R{classes}\"\ntarget = \"points\"\nclasses = [{classes}]\n\
                 vertical = 5.0\n{extra}\n"
            )
        };
        let text = format!(
            "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"x\"\n{}{}{}{}{}\
             [[rule]]\nname = \"g\"\ntarget = \"ground\"\nvertical = 7.0\n",
            rule("2", ""),
            rule("2, 8", ""),
            rule("2, 6", ""),
            rule("8", "to_ground = false"),
            rule("6", ""),
        );
        let file = RuleSet::parse(&text).unwrap();
        let classes: Vec<Vec<u8>> = file
            .rules
            .iter()
            .map(|r| r.point_classes(|_| Vec::new()))
            .collect();
        let mut run = file.clone();
        let notes = default_to_ground(&mut run.rules, &classes, &[2, 8]);
        let states: Vec<ToGround> = run.rules.iter().map(|r| r.to_ground).collect();
        assert_eq!(
            states,
            [
                ToGround::Taken,
                ToGround::Taken,
                ToGround::ByTerrain,
                ToGround::Given(false),
                ToGround::ByTerrain,
                ToGround::ByTerrain,
            ]
        );
        assert_eq!(notes.len(), 3, "{notes:?}");
        assert_eq!(
            notes[0],
            "\"R2\": \"down to the ground\" taken by default: its classes are those the terrain \
             surface is built from (class 2)"
        );
        assert!(notes[1].contains("(classes 2, 8)"), "{}", notes[1]);
        assert_eq!(
            notes[2],
            "\"R2, 6\": \"down to the ground\" not taken by default: only some of its classes \
             are those the terrain surface is built from (class 2 are, class 6 are not) — split \
             the rule, or set to_ground in it"
        );
        // The "not on the safe side" note: no longer for the rules that
        // took it, still for the others without it.
        let with: Vec<(&Rule, Vec<u8>)> = run.rules.iter().zip(classes.clone()).collect();
        let beside = beside_notes(&with);
        let named = |n: &str| beside.iter().any(|b| b.contains(&format!("\"{n}\"")));
        assert!(!named("R2") && !named("R2, 8"), "{beside:?}");
        assert!(named("R2, 6") && named("R8") && named("R6"), "{beside:?}");
        // The run's default is not written: the file as it was, version 1
        // but for its explicit value.
        assert_eq!(RuleSet::parse(&run.to_toml()).unwrap(), file);
        let mut plain = RuleSet::parse(&text.replace("to_ground = false\n", "")).unwrap();
        assert_eq!(plain.written_version(), 1);
        default_to_ground(&mut plain.rules, &classes, &[2, 8]);
        assert!(plain.rules[0].to_ground.on());
        assert_eq!(plain.written_version(), 1);
        assert!(!plain.to_toml().contains("to_ground"));
        // An explicit false is kept in the file, at version 2.
        assert_eq!(file.written_version(), 2);
        assert!(file.to_toml().contains("to_ground = false\n"));
        // No terrain class known: nothing taken, said once.
        let mut none = file.clone();
        let notes = default_to_ground(&mut none.rules, &classes, &[]);
        assert_eq!(notes, [NO_TERRAIN_CLASSES_NOTE]);
        assert!(none.rules.iter().all(|r| !r.to_ground.on()));
        let with: Vec<(&Rule, Vec<u8>)> = none.rules.iter().zip(classes.clone()).collect();
        assert_eq!(beside_notes(&with).len(), 5);
        // Only explicit rules (and the ground): nothing to say.
        let mut explicit = RuleSet::parse(&rule("2", "to_ground = true")).unwrap();
        assert!(default_to_ground(&mut explicit.rules, &[vec![2]], &[]).is_empty());
        assert_eq!(explicit.rules[0].to_ground, ToGround::Given(true));
    }

    /// Only a point rule with a vertical requirement, and not a screen.
    #[test]
    fn to_ground_needs_points_and_a_vertical_requirement() {
        for bad in [
            format!("{POINTS}radial = 5.0\nto_ground = true"),
            "[[rule]]\nname = \"g\"\ntarget = \"ground\"\nvertical = 5.0\nto_ground = true".into(),
            format!("{POINTS}vertical = 5.0\nscreen = true\nto_ground = true"),
        ] {
            let e = RuleSet::parse(&bad).unwrap_err();
            assert!(e.contains("to_ground"), "{e}");
        }
    }

    /// The note of a vertical point rule that cannot see a wire beside a
    /// tall object: once per rule, naming the classes nothing else
    /// covers; none with the option, a radial rule or a screen for them.
    #[test]
    fn a_vertical_point_rule_alone_is_said_not_on_the_safe_side() {
        let set = |text: &str| RuleSet::parse(text).unwrap();
        let notes = |s: &RuleSet| {
            let rules: Vec<(&Rule, Vec<u8>)> = s
                .rules
                .iter()
                .map(|r| (r, r.point_classes(|_| Vec::new())))
                .collect();
            beside_notes(&rules)
        };
        let alone = set(&format!("{POINTS}vertical = 5.0"));
        let n = notes(&alone);
        assert_eq!(n.len(), 1, "{n:?}");
        assert!(
            n[0].starts_with("NOT ON THE SAFE SIDE: \"Buildings\": "),
            "{}",
            n[0]
        );
        assert!(
            n[0].contains("class 6") && n[0].contains("to_ground"),
            "{}",
            n[0]
        );
        // The same rule twice (a window's row checked in two parts): once.
        let r = &alone.rules[0];
        assert_eq!(beside_notes(&[(r, vec![6]), (r, vec![6])]).len(), 1);
        // With the option; with its own radial distance; with another
        // rule's radial distance or a screen for the class: nothing.
        for covered in [
            format!("{POINTS}vertical = 5.0\nto_ground = true"),
            format!("{POINTS}vertical = 5.0\nradial = 4.0"),
            format!(
                "{POINTS}vertical = 5.0\n{}radial = 4.0",
                POINTS.replace("Buildings", "R")
            ),
            format!(
                "{POINTS}vertical = 5.0\n{}vertical = 4.0\nscreen = true",
                POINTS.replace("Buildings", "S")
            ),
        ] {
            assert!(notes(&set(&covered)).is_empty(), "{covered}");
        }
        // Only the classes left open are named; the ground has no such gap.
        let part = set(&format!(
            "[[rule]]\nname = \"V\"\ntarget = \"points\"\nclasses = [6, 17]\nvertical = 5.0\n\
             {POINTS}radial = 4.0\n[[rule]]\nname = \"g\"\ntarget = \"ground\"\nvertical = 7.0"
        ));
        let n = notes(&part);
        assert_eq!(n.len(), 1, "{n:?}");
        assert!(n[0].contains("\"V\"") && n[0].contains("class 17") && !n[0].contains("6,"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Saved over an existing file, the rules are another file in its place:
    /// a crash in the middle leaves the old one whole.
    #[cfg(unix)]
    #[test]
    fn a_rule_file_is_written_whole() {
        use std::os::unix::fs::MetadataExt;
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-rules-whole-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let at = dir.join("rules.ohlr");
        RuleSet::ground(7.0).save(&at).unwrap();
        let first = std::fs::File::open(&at).unwrap();
        RuleSet::ground(8.0).save(&at).unwrap();
        // (The old one still open: its number is not given again.)
        let old = first.metadata().unwrap().ino();
        assert_ne!(std::fs::metadata(&at).unwrap().ino(), old);
        assert_eq!(RuleSet::load(&at).unwrap(), RuleSet::ground(8.0));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    }

    /// `[check] local = true` (2026-11-03) is read and written back; the
    /// old overrides' keys are still read and ignored (not written).
    #[test]
    fn use_local_conditions_in_the_check_table() {
        let head = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"x\"\n";
        let set = RuleSet::parse(&format!("{head}[check]\nlocal = true\n")).unwrap();
        assert!(set.check.as_ref().unwrap().local);
        let text = set.to_toml();
        assert!(text.contains("local = true"), "{text}");
        assert_eq!(RuleSet::parse(&text).unwrap().check, set.check);
        let old = RuleSet::parse(&format!(
            "{head}[check]\nstructure_override = true\nsection_override = true\n"
        ))
        .unwrap();
        let c = old.check.clone().unwrap();
        assert!(!c.local && c.is_empty());
        assert!(!old.to_toml().contains("override"));
    }

    /// `[check] wind_study_min` and `wind_study_cases` (2026-11-04) are
    /// read and written back; a least of 0 Pa is refused.
    #[test]
    fn the_wind_study_settings_in_the_check_table() {
        let head = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"x\"\n";
        let set = RuleSet::parse(&format!(
            "{head}[check]\nlocal = true\nwind_study_min = \"300 Pa\"\n\
             wind_study_cases = [\"wind*\"]\n"
        ))
        .unwrap();
        let c = set.check.clone().unwrap();
        assert_eq!(c.wind_study_min, Some(300.0));
        assert!(c.takes_wind_study("wind 2") && !c.takes_wind_study("calm"));
        assert_eq!(RuleSet::parse(&set.to_toml()).unwrap().check, set.check);
        assert!(RuleSet::parse(&format!("{head}[check]\nwind_study_min = \"0 Pa\"\n")).is_err());
        assert!(CheckScope::default().takes_wind_study("anything"));
    }

    /// The circuits of `[check]` (2026-12-15): a name the line does not
    /// have is refused with the names given and the line's circuit names
    /// (a check would leave its wires out unsaid); an id too, with its
    /// circuit's name; the line's names, `""` and no list pass.
    #[test]
    fn an_unknown_circuit_in_the_check_table_is_refused() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut line =
            ohl_line::Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json"))
                .unwrap();
        let scope = |c: &[&str]| CheckScope {
            circuits: c.iter().map(|x| (*x).to_owned()).collect(),
            ..CheckScope::default()
        };
        for ok in [&[][..], &["Example 1"], &["Branch", "Example 1", ""]] {
            assert_eq!(scope(ok).circuits_known(&line), Ok(()), "{ok:?}");
        }
        let e = scope(&["Example 1", "380 kV North", "Branch 2"])
            .circuits_known(&line)
            .unwrap_err();
        assert_eq!(
            e,
            "[check] circuits: no circuit named \"380 kV North\", \"Branch 2\" on the line \
             (their wires would not be checked); the line's circuits: \"Branch\", \"Example 1\""
        );
        line.circuits.push(ohl_line::circuits::Circuit {
            id: "C9".into(),
            name: "Spare".into(),
            ..Default::default()
        });
        assert_eq!(scope(&["Spare"]).circuits_known(&line), Ok(()));
        let e = scope(&["C9"]).circuits_known(&line).unwrap_err();
        assert!(
            e.contains("\"C9\" (the id of circuit \"Spare\")")
                && e.contains("\"Branch\", \"Example 1\", \"Spare\""),
            "{e}"
        );
        // Many: the first 20 of each list, the others counted.
        let many: Vec<String> = (1..=25).map(|k| format!("X{k:02}")).collect();
        let e = circuits_known(&line, &many).unwrap_err();
        assert!(
            e.contains("\"X20\" and 5 more on the line") && !e.contains("\"X21\""),
            "{e}"
        );
        line.circuits = (1..=22)
            .map(|k| ohl_line::circuits::Circuit {
                id: format!("C{k}"),
                name: format!("N{k:02}"),
                ..Default::default()
            })
            .collect();
        for s in &mut line.sections {
            s.circuit_name.clear();
        }
        let e = circuits_known(&line, &["Q".to_owned()]).unwrap_err();
        assert!(e.ends_with("\"N19\", \"N20\" and 2 more"), "{e}");
    }

    /// The routes, alignments and sections of `[check]` (2026-12-15): an
    /// id the line does not have is refused with the ids given and the
    /// line's ids of that kind (a check would leave its wires out
    /// unsaid); a name given for an id is said as such; the first 20 of
    /// many are listed, the others counted; the line's ids and no list
    /// pass.
    #[test]
    fn an_unknown_route_alignment_or_section_in_the_check_table_is_refused() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut line =
            ohl_line::Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json"))
                .unwrap();
        let v = |x: &[&str]| x.iter().map(|s| (*s).to_owned()).collect::<Vec<String>>();
        let scope = |r: &[&str], a: &[&str]| CheckScope {
            routes: v(r),
            alignments: v(a),
            ..CheckScope::default()
        };
        for (r, a) in [
            (&[][..], &[][..]),
            (&["main"][..], &[][..]),
            (&["main", "branch"][..], &["branch"][..]),
        ] {
            assert_eq!(scope(r, a).routes_known(&line), Ok(()), "{r:?} {a:?}");
        }
        assert_eq!(sections_known(&line, &[]), Ok(()));
        assert_eq!(sections_known(&line, &v(&["S1", "S3"])), Ok(()));
        // One unknown id of each kind.
        assert_eq!(
            scope(&["main", "north"], &[])
                .routes_known(&line)
                .unwrap_err(),
            "[check] routes: no route with the id \"north\" on the line (their wires would \
             not be checked); the line's routes: \"main\", \"branch\""
        );
        assert_eq!(
            scope(&[], &["A 9"]).routes_known(&line).unwrap_err(),
            "[check] alignments: no alignment with the id \"A 9\" on the line (their wires \
             would not be checked); the line's alignments: \"main\", \"branch\""
        );
        assert_eq!(
            sections_known(&line, &v(&["S1", "S7"])).unwrap_err(),
            "[check] sections: no section with the id \"S7\" on the line (their wires would \
             not be checked); the line's sections: \"S1\", \"S2\", \"S3\""
        );
        // Both lists at once: both said; a name named as such.
        let e = scope(&["Main route"], &["x"])
            .routes_known(&line)
            .unwrap_err();
        assert!(
            e.contains("\"Main route\" (the name of route \"main\")")
                && e.contains("[check] alignments: no alignment with the id \"x\""),
            "{e}"
        );
        // Given elsewhere (`ohl line --clearance-route`): the same words
        // under that label.
        assert_eq!(
            routes_known_as(
                &line,
                &v(&["north"]),
                &[],
                ["--clearance-route", "--clearance-alignment"]
            )
            .unwrap_err(),
            "--clearance-route: no route with the id \"north\" on the line (their wires \
             would not be checked); the line's routes: \"main\", \"branch\""
        );
        // Many: the first 20 of each list, the others counted.
        let many: Vec<String> = (1..=25).map(|k| format!("X{k}")).collect();
        let e = sections_known(&line, &many).unwrap_err();
        assert!(
            e.contains("\"X20\" and 5 more on the line") && !e.contains("\"X21\""),
            "{e}"
        );
        let sections = line.sections[0].clone();
        line.sections = (1..=22)
            .map(|k| ohl_line::Section {
                id: format!("S{k}"),
                ..sections.clone()
            })
            .collect();
        let e = sections_known(&line, &v(&["S99"])).unwrap_err();
        assert!(e.ends_with("\"S19\", \"S20\" and 2 more"), "{e}");
    }

    /// `[wind] arc = true` is read and written back; a file without it
    /// reads as before (no arc), and is written without it.
    #[test]
    fn the_swing_arc_in_the_wind_table() {
        let head = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"x\"\n";
        let old =
            RuleSet::parse(&format!("{head}[wind]\nsteps = true\nstep = \"50 Pa\"\n")).unwrap();
        let w = old.wind.unwrap();
        assert!(w.stepped && !w.arc);
        assert!(!old.to_toml().contains("arc ="));
        let set = RuleSet::parse(&format!("{head}[wind]\narc = true\nsides = \"left\"\n")).unwrap();
        let w = set.wind.unwrap();
        assert!(w.arc && !w.stepped);
        assert_eq!(w.sides, WindSides::Left);
        let again = RuleSet::parse(&set.to_toml()).unwrap();
        assert_eq!(again.wind, set.wind);
        assert!(set.to_toml().contains("arc = true"));
    }

    /// `[wind] band_margin` (2026-10-21): additive — a file without it
    /// reads the default 0.15 m and is written without it; another value
    /// is read and written back; a negative one is refused.
    #[test]
    fn the_band_margin_in_the_wind_table() {
        let head = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"x\"\n";
        let old = RuleSet::parse(&format!("{head}[wind]\narc = true\n")).unwrap();
        assert_eq!(old.wind.unwrap().band_margin, crate::positions::BAND_MARGIN);
        assert!(!old.to_toml().contains("band_margin"));
        let set = RuleSet::parse(&format!(
            "{head}[wind]\narc = true\nband_margin = \"0.4 m\"\n"
        ))
        .unwrap();
        assert_eq!(set.wind.unwrap().band_margin, 0.4);
        assert!(set.to_toml().contains("band_margin = \"0.4 m\""));
        assert_eq!(RuleSet::parse(&set.to_toml()).unwrap().wind, set.wind);
        let e = RuleSet::parse(&format!("{head}[wind]\nband_margin = \"-0.1 m\"\n")).unwrap_err();
        assert!(e.contains("band margin"), "{e}");
    }

    /// `[wind] jumper_band_margin` (decided 2026-10-21): a
    /// value of its own, default 0 — a file without it reads 0 and is
    /// written without it; another value is read and written back,
    /// independent of the spans' margin; a negative one is refused.
    #[test]
    fn the_jumper_band_margin_in_the_wind_table() {
        let head = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"x\"\n";
        let old = RuleSet::parse(&format!("{head}[wind]\narc = true\n")).unwrap();
        let w = old.wind.unwrap();
        assert_eq!(w.jumper_band_margin, 0.0);
        assert_eq!(w.margins(), crate::positions::BandMargins::default());
        assert!(!old.to_toml().contains("jumper_band_margin"));
        let set = RuleSet::parse(&format!(
            "{head}[wind]\narc = true\njumper_band_margin = \"0.35 m\"\n"
        ))
        .unwrap();
        let w = set.wind.unwrap();
        assert_eq!((w.band_margin, w.jumper_band_margin), (0.15, 0.35));
        assert!(set.to_toml().contains("jumper_band_margin = \"0.35 m\""));
        assert!(!set.to_toml().contains("\nband_margin"));
        assert_eq!(RuleSet::parse(&set.to_toml()).unwrap().wind, set.wind);
        let e = RuleSet::parse(&format!("{head}[wind]\njumper_band_margin = \"-0.1 m\"\n"))
            .unwrap_err();
        assert!(e.contains("jumper band margin"), "{e}");
    }

    /// `[wind] band_spacing` (2026-11-16): a file without it reads a level
    /// every 200 Pa and is written without it; another value is read and
    /// written back; out of bounds refused. An older file's `band_levels`
    /// (2026-11-16, a count a side) is read as it asked — the same levels
    /// as then — and written back so; the spacing wins when both are given.
    #[test]
    fn the_band_spacing_in_the_wind_table() {
        use crate::positions::BandLevels;
        let head = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"x\"\n";
        let new = RuleSet::parse(&format!("{head}[wind]\narc = true\n")).unwrap();
        assert_eq!(new.wind.unwrap().band_levels, BandLevels::DEFAULT);
        assert!(!new.to_toml().contains("band_"));
        for (text, levels) in [
            ("band_spacing = \"100 Pa\"", BandLevels::every(100.0)),
            ("band_spacing = \"0 Pa\"", BandLevels::NONE),
            ("band_levels = 6", BandLevels::from_count(6)),
            ("band_levels = 0", BandLevels::NONE),
            (
                "band_levels = 6\nband_spacing = \"150 Pa\"",
                BandLevels::every(150.0),
            ),
        ] {
            let set = RuleSet::parse(&format!("{head}[wind]\narc = true\n{text}\n")).unwrap();
            assert_eq!(set.wind.unwrap().band_levels, levels, "{text}");
            assert_eq!(
                RuleSet::parse(&set.to_toml()).unwrap().wind,
                set.wind,
                "{text}"
            );
        }
        let old = RuleSet::parse(&format!("{head}[wind]\nband_levels = 6\n")).unwrap();
        assert!(old.to_toml().contains("band_levels = 6"));
        // The same levels as on 2026-11-16: 6 a side, 1000 Pa.
        assert_eq!(
            old.wind.unwrap().band_levels.at(1000.0),
            crate::positions::band_levels(1000.0, 6)
        );
        let set = RuleSet::parse(&format!("{head}[wind]\nband_spacing = \"100 Pa\"\n")).unwrap();
        assert!(set.to_toml().contains("band_spacing = \"100 Pa\""));
        for bad in ["band_spacing = \"5 Pa\"", "band_levels = 51"] {
            let e = RuleSet::parse(&format!("{head}[wind]\n{bad}\n")).unwrap_err();
            assert!(e.contains("band level"), "{e}");
        }
    }

    /// A rule file read with a project's default values: its search
    /// margin, vertical band and wind step where the file gives none.
    #[test]
    fn project_defaults_fill_what_a_rule_file_leaves_out() {
        let text = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"x\"\n\
                    [wind]\nsteps = true\n\
                    [[rule]]\nname = \"trees\"\ntarget = \"points\"\nclasses = [5]\nvertical = \"5 m\"\n";
        let program = RuleSet::parse(text).unwrap();
        assert_eq!(program.rules[0].search_margin, DEFAULT_SEARCH_MARGIN);
        let d = RuleDefaults {
            wind_step: 25.0,
            vertical_band: 1.5,
            search_margin: 8.0,
        };
        let mine = RuleSet::parse_with(text, &d).unwrap();
        assert_eq!(mine.rules[0].search_margin, 8.0);
        assert_eq!(mine.rules[0].vertical_band, 1.5);
        assert_eq!(mine.wind.unwrap().step, 25.0);
        let from_line = RuleDefaults::from(&ohl_line::Defaults::default());
        assert_eq!(from_line, RuleDefaults::default());
    }

    /// A ground rule may name a terrain surface (a TIN layer): kept when
    /// written and read again; refused on another target, or empty.
    #[test]
    fn a_ground_rule_names_its_surface() {
        let head = "format = \"ohl-clearance-rules\"\nname = \"t\"\n[[rule]]\nname = \"g\"\n";
        let set = RuleSet::parse(&format!(
            "{head}target = \"ground\"\nsurface = \"TIN 2024\"\nvertical = 7\n"
        ))
        .unwrap();
        assert_eq!(set.rules[0].surface.as_deref(), Some("TIN 2024"));
        let again = RuleSet::parse(&set.to_toml()).unwrap();
        assert_eq!(again, set);
        let none = RuleSet::parse(&format!("{head}target = \"ground\"\nvertical = 7\n")).unwrap();
        assert_eq!(none.rules[0].surface, None);
        assert!(!none.to_toml().contains("surface"));
        let e = RuleSet::parse(&format!(
            "{head}target = \"points\"\nclasses = [5]\nsurface = \"TIN\"\nvertical = 7\n"
        ))
        .unwrap_err();
        assert!(e.contains("surface is for ground rules"), "{e}");
        let e = RuleSet::parse(&format!(
            "{head}target = \"ground\"\nsurface = \" \"\nvertical = 7\n"
        ))
        .unwrap_err();
        assert!(e.contains("name of a terrain surface"), "{e}");
    }

    #[test]
    fn parses_all_targets() {
        let text = r#"
            format = "ohl-clearance-rules"
            name = "test"
            [[rule]]
            name = "g"
            target = "ground"
            vertical = "7 m"
            radial = 6.5
            [[rule]]
            name = "veg"
            target = "points"
            roles = ["vegetation"]
            classes = [99]
            vertical = "5 m"
            vertical_band = "1 m"
            [[rule]]
            name = "pp"
            target = "same_line"
            radial = "3 m"
            [[rule]]
            name = "x"
            target = "other_lines"
            vertical = "4 m"
        "#;
        let set = RuleSet::parse(text).unwrap();
        assert_eq!(set.rules.len(), 4);
        assert_eq!(set.rules[0].radial, Some(Requirement::Fixed(6.5)));
        assert_eq!(set.rules[0].reach(&[], &[], 0.0), 12.0);
        assert_eq!(set.rules[1].vertical_band, 1.0);
        let classes = set.rules[1].point_classes(|r| {
            if r == "vegetation" {
                vec![43, 42]
            } else {
                vec![]
            }
        });
        assert_eq!(classes, vec![42, 43, 99]);
        assert_eq!(
            set.rules[2].target,
            Target::SameLine {
                include_same_phase: false
            }
        );
    }

    #[test]
    fn case_options() {
        let set = RuleSet::parse(
            "[[rule]]\nname = \"pp\"\ntarget = \"same_line\"\nradial = 3.0\ncases = [\"hot*\"]\ncase_pairs = [[\"ice\", \"cold\"]]",
        )
        .unwrap();
        assert_eq!(set.rules[0].cases, vec!["hot*"]);
        assert_eq!(
            set.rules[0].case_pairs,
            vec![["ice".to_owned(), "cold".to_owned()]]
        );
        assert!(RuleSet::parse("[[rule]]\nname = \"g\"\ntarget = \"ground\"\nvertical = 1.0\ncase_pairs = [[\"a\", \"b\"]]").is_err());
        let cc = RuleSet::parse(
            "[[rule]]\nname = \"cc\"\ntarget = \"same_line\"\nradial = 3.0\ncircuits = \"different\"",
        )
        .unwrap();
        assert_eq!(cc.rules[0].circuits, CircuitFilter::Different);
        assert!(cc.rules[0].circuits.admits("A", "B") && !cc.rules[0].circuits.admits("A", "A"));
        assert!(
            RuleSet::parse(
                "[[rule]]\nname = \"g\"\ntarget = \"ground\"\nvertical = 1.0\ncircuits = \"same\""
            )
            .is_err()
        );
        assert!(
            RuleSet::parse(
                "[[rule]]\nname = \"g\"\ntarget = \"same_line\"\nradial = 1.0\ncircuits = \"other\""
            )
            .is_err()
        );
    }

    /// Phase L1 of a three-phase system of `kv`.
    fn ac(kv: f64) -> Potential {
        Potential {
            nominal_kv: kv,
            kind: ohl_line::electrical::SystemKind::Ac,
            frequency_hz: Some(50.0),
            to_earth: [kv / 3f64.sqrt(), 0.0],
        }
    }

    #[test]
    fn pair_voltage_from_phase_angles() {
        let set = RuleSet::parse(
            "[[rule]]\nname = \"pp\"\ntarget = \"same_line\"\nradial = { by_voltage = [[0, 0.5], [150, 2.0], [420, 3.5]] }\npair_voltage = \"difference\"",
        )
        .unwrap();
        let r = &set.rules[0];
        let l1 = ac(380.0);
        let mut l2 = l1;
        l2.to_earth = [
            380.0 / 3f64.sqrt() * (-120f64).to_radians().cos(),
            380.0 / 3f64.sqrt() * (-120f64).to_radians().sin(),
        ];
        // Two phases of a system: 380 kV; the same phase of a parallel
        // system: 0 kV; a phase and an earth wire: 219 kV.
        assert!((r.pair_voltage(Some(&l1), Some(&l2)).unwrap() - 380.0).abs() < 1e-9);
        assert_eq!(
            r.required(r.pair_voltage(Some(&l1), Some(&l1)), 0.0).radial,
            Some(0.5)
        );
        assert_eq!(
            r.required(r.pair_voltage(Some(&l1), None), 0.0).radial,
            Some(3.5)
        );
        assert_eq!(r.pair_voltage(None, None), None);
    }

    #[test]
    fn requirements_by_voltage() {
        let set = RuleSet::parse(
            r#"
            [[rule]]
            name = "buildings"
            target = "points"
            roles = ["building"]
            vertical = { by_voltage = [[0, "5 m"], [150, "6 m"], [420, 7.5]] }
            radial = { base = "5 m", per_kv = "0.01 m", above_kv = 50 }
            [[rule]]
            name = "crossings"
            target = "other_lines"
            radial = { by_voltage = [[150, 3.0], [420, 4.0], [800, 5.5]] }
            pair_voltage = "sum"
        "#,
        )
        .unwrap();
        let b = &set.rules[0];
        assert!(b.by_voltage());
        // Earth wire (no voltage): the 0 kV row; the formula's base.
        assert_eq!(
            b.required(None, 0.0),
            Required {
                vertical: Some(5.0),
                radial: Some(5.0),
                band: None,
            }
        );
        assert_eq!(b.required(Some(132.0), 0.0).vertical, Some(6.0));
        assert_eq!(b.required(Some(150.0), 0.0).vertical, Some(6.0));
        let r380 = b.required(Some(380.0), 0.0);
        assert_eq!(r380.vertical, Some(7.5));
        assert!((r380.radial.unwrap() - 8.3).abs() < 1e-12);
        // 500 kV is beyond the table: an error before checking.
        assert!(b.check_voltages(&[Some(ac(380.0)), None], &[]).is_ok());
        let e = b.check_voltages(&[Some(ac(500.0))], &[]).unwrap_err();
        assert!(e.contains("500 kV") && e.contains("420 kV"), "{e}");
        // Reach: the largest requirement met, plus the search margin.
        assert!((b.reach(&[None, Some(ac(380.0))], &[], 0.0) - (8.3 + 5.0)).abs() < 1e-12);
        // Wire pairs: sum of the voltages (220 + 380 = 600 kV → 5.5 m).
        let x = &set.rules[1];
        assert_eq!(
            x.pair_voltage(Some(&ac(220.0)), Some(&ac(380.0))),
            Some(600.0)
        );
        assert_eq!(
            x.required(x.pair_voltage(Some(&ac(220.0)), Some(&ac(380.0))), 0.0)
                .radial,
            Some(5.5)
        );
        assert!(
            x.check_voltages(&[Some(ac(380.0))], &[Some(ac(220.0))])
                .is_ok()
        );
        assert!(
            x.check_voltages(&[Some(ac(380.0))], &[Some(ac(500.0))])
                .is_err()
        );
        assert_eq!(
            x.reach(&[Some(ac(380.0))], &[Some(ac(220.0))], 0.0),
            5.5 + 5.0
        );
    }

    /// The three forms of a requirement written and read back exactly
    /// (values that are not round in binary too), and what an editor is
    /// told about one half filled in.
    #[test]
    fn requirement_forms_round_trip() {
        let forms = [
            Requirement::Fixed(7.1),
            Requirement::ByVoltage(vec![(0.0, 5.3), (110.0, 6.05), (420.0, 7.775)]),
            Requirement::Formula {
                base: 5.1,
                per_kv: 0.0123,
                above_kv: 52.5,
            },
        ];
        for f in forms {
            let text = format!(
                "[[rule]]\nname = \"g\"\ntarget = \"ground\"\nvertical = {}\n",
                f.to_toml()
            );
            let set = RuleSet::parse(&text).unwrap();
            assert_eq!(set.rules[0].vertical.as_ref(), Some(&f), "{text}");
            assert_eq!(RuleSet::parse(&set.to_toml()).unwrap(), set);
            assert_eq!(f.problem(), None);
        }
        // Largest over voltages: 0 and 220 kV meet 5.3 and 7.775 m.
        let t = Requirement::ByVoltage(vec![(0.0, 5.3), (110.0, 6.05), (420.0, 7.775)]);
        assert_eq!(t.largest(&[0.0, 220.0]), 7.775);
        assert_eq!(t.largest(&[]), 5.3);
        assert_eq!(t.at_or_last(500.0), 7.775);
        for (bad, why) in [
            (Requirement::Fixed(0.0), "set the distance"),
            (Requirement::ByVoltage(vec![]), "add a row"),
            (
                Requirement::ByVoltage(vec![(110.0, 5.0), (110.0, 6.0)]),
                "increase",
            ),
            (Requirement::ByVoltage(vec![(-1.0, 5.0)]), "≥ 0 kV"),
            (
                Requirement::ByVoltage(vec![(0.0, 5.0), (220.0, 0.0)]),
                "distance",
            ),
            (
                Requirement::Formula {
                    base: 0.0,
                    per_kv: 0.01,
                    above_kv: 0.0,
                },
                "base",
            ),
            (
                Requirement::Formula {
                    base: 5.0,
                    per_kv: -0.01,
                    above_kv: 0.0,
                },
                "per kV",
            ),
        ] {
            let p = bad.problem().unwrap();
            assert!(p.contains(why), "{p}");
        }
    }

    #[test]
    fn rejects_bad_rules() {
        for text in [
            "[[rule]]\nname = \"a\"\ntarget = \"ground\"",
            "[[rule]]\nname = \"a\"\ntarget = \"points\"\nvertical = 1.0",
            "[[rule]]\nname = \"a\"\ntarget = \"ground\"\nclasses = [2]\nvertical = 1.0",
            "[[rule]]\nname = \"a\"\ntarget = \"sky\"\nvertical = 1.0",
            "[[rule]]\nname = \"a\"\ntarget = \"ground\"\nvertical = -1.0",
            "[[rule]]\nname = \"a\"\ntarget = \"ground\"\nvertical = { by_voltage = [[220, 7.0], [110, 6.0]] }",
            "[[rule]]\nname = \"a\"\ntarget = \"ground\"\nvertical = { by_voltage = [] }",
            "[[rule]]\nname = \"a\"\ntarget = \"ground\"\nvertical = { by_voltage = [[110, -6.0]] }",
            "[[rule]]\nname = \"a\"\ntarget = \"ground\"\nvertical = { base = 6.0 }",
            "[[rule]]\nname = \"a\"\ntarget = \"ground\"\nvertical = 6.0\npair_voltage = \"sum\"",
            "[[rule]]\nname = \"a\"\ntarget = \"same_line\"\nradial = 3.0\npair_voltage = \"max\"",
        ] {
            assert!(RuleSet::parse(text).is_err(), "{text}");
        }
    }

    /// A preset's checks: told from its content, or as its `checks`
    /// declare (written back, an unknown one refused); `[vegetation]
    /// cases` read and written back.
    #[test]
    fn a_preset_is_for_its_checks() {
        let mixed = "[[rule]]\nname = \"g\"\ntarget = \"ground\"\nvertical = 7.0\n\
                     [vegetation]\nclasses = [5]\ncases = [\"hot\", \"warm*\"]\n";
        let set = RuleSet::parse(mixed).unwrap();
        assert!(set.is_for(PresetCheck::Vertical));
        assert!(!set.is_for(PresetCheck::Radial));
        assert!(set.is_for(PresetCheck::Vegetation));
        assert_eq!(set.vegetation.as_ref().unwrap().cases, ["hot", "warm*"]);
        let back = RuleSet::parse(&set.to_toml()).unwrap();
        assert_eq!(back, set);
        // Declared: only those.
        let declared = RuleSet::parse(&format!("checks = [\"radial\"]\n{mixed}")).unwrap();
        assert_eq!(declared.checks, [PresetCheck::Radial]);
        assert!(declared.is_for(PresetCheck::Radial));
        assert!(!declared.is_for(PresetCheck::Vertical));
        assert!(!declared.is_for(PresetCheck::Vegetation));
        assert_eq!(RuleSet::parse(&declared.to_toml()).unwrap(), declared);
        assert!(RuleSet::parse(&format!("checks = [\"sky\"]\n{mixed}")).is_err());
    }
}
