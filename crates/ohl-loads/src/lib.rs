// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Load cases and the loads on the structures (Phase 4).
//!
//! A **load case** ([`LoadCase`]) is a weather case, a wire condition
//! (initial, after creep, after load, max sag) and load factors on the
//! vertical, transverse and longitudinal loads (and a strength factor for
//! the capacity checks). Load cases are data (`.ohllc` files): a design
//! code's combinations and partial factors are written there — by a code
//! plugin or by hand from the standard (OpenOHL ships no code tables).
//!
//! [`structure_loads`] solves every section in each load case (finite
//! elements: strings swing, each span its own tension) and gives, at every
//! attachment point, the force the wires and strings put on the structure:
//! in the line's axes, and in the structure's (transverse to the right of
//! the line, longitudinal ahead, vertical down), unfactored and factored.
//! A section or jumper that does not solve in a case is listed per
//! structure it ends at, hangs on or is held by ([`CaseLoads::missing`]):
//! that structure's loads in that case are **incomplete** (they lack the
//! wire's forces) and its usage checks say so
//! ([`capacity::StructureUsage::status`]).
//!
//! ```toml
//! format = "ohl-load-cases"
//! version = 1
//!
//! [[case]]
//! name = "wind 90°"
//! weather = "strong wind"
//! condition = "initial"
//! vertical = 1.35
//! transverse = 1.5
//! longitudinal = 1.0
//! strength = 1.0
//! ```
//!
//! **The structures' own wind** may differ from the wires' (design codes
//! treat them apart): a case's optional `[case.structure]` table gives
//! the wind pressure on the structure bodies (`wind_pressure`, instead of
//! the weather case's) and the factor on it (`wind_factor`, instead of
//! `transverse`), each on its own (version 2; [`StructureWind`],
//! [`LoadCase::structure_wind`]). Absent, the structures take the weather
//! case's pressure and the transverse factor, as before. The wires and
//! strings always take the weather case's pressure and `transverse`.
//!
//! ```toml
//! [[case]]
//! name = "wind on the towers"
//! weather = "high wind"
//! transverse = 1.4
//!
//! [case.structure]
//! wind_pressure = "900 Pa"   # on the structure bodies (the wires: the weather case's)
//! wind_factor = 1.2          # on that pressure (the wires: transverse, 1.4)
//! ```
//!
//! **Version 4** (decided 2026-11-03): removed conductors
//! (`[[case.removed]]`, [`RemovedWire`]), several broken wires broken
//! together (`[[case.broken]]`), the wires' wind side (`wind_from`), the
//! structures' local conditions (`use_local`), and in `[case.structure]`
//! the wind's direction ([`WindDirection`]), ice and snow on the
//! structures ([`StructureOptions`]); each structure takes only the cases
//! of its groups (`ohl_line::Line::case_sets`). [`LoadCases::to_toml`]
//! writes a file at the lowest version its cases need.
//!
//! **Version 5** (2026-11-11, roadmap O22 item 7): a broken wire may
//! break some subconductors of its bundle only (`subconductors = k` in a
//! `[[case.broken]]` table, [`BrokenWire::subconductors`]); none given:
//! the whole phase, as before.
//!
//! **Version 6** (decided 2026-11-15: "a factor as for the wind to change
//! the value compared to the conductor weather cases"): the ice on the
//! structures may be the weather case's ice on the wires (`[case.structure]
//! ice = "weather"`, [`StructureIce::Weather`]) and its thickness, whichever
//! it is, times a factor (`ice_factor`, [`StructureOptions::ice_factor`]).
//!
//! **Version 7** (decided 2026-11-15: wind at any direction): a case's wind
//! direction for the wires and the bodies (`wind_direction`, replacing the
//! weather case's) or a set of them (`wind_directions`, one case per
//! direction, [`expand_directions`]); and `[case.structure] direction`
//! angles in the program's one convention — from; 0° from ahead, 90° from
//! the right, clockwise ([`WindDirection`]). A file up to version 6 is read
//! in its old convention (0° from the right, counted towards ahead): the
//! same forces bit for bit.
//!
//! ```toml
//! [[case]]
//! name = "wind along the line, forward"
//! weather = "high wind"
//! wind_direction = 180          # from behind: blowing ahead
//!
//! [[case]]
//! name = "wind, every direction"
//! weather = "high wind"
//! wind_directions = [0, 45, 90, 135, 180, 225, 270, 315]
//! ```
//!
//! **Version 8** (decided 2026-11-29: "go ahead with the ice and wind on a
//! single span"): a case's span rules relative to the structure the loads
//! are for (`[[case.spans]]`, [`SpanRule`], [`spans`]): unbalanced ice and
//! wind, and a fictitious overload; each structure takes the line solved
//! with the rules about itself, each way of a mirrored case its own case.
//!
//! ```toml
//! [[case]]
//! name = "unbalanced ice"
//! weather = "ice"
//! [[case.spans]]
//! side = "back"
//! ice = 0.4
//! [[case.spans]]
//! side = "ahead"
//! ice = 0.8
//! ```

mod analysis;
mod body;
pub mod broken_slack;
pub mod capacity;
// The line's calculation level in the checks of weather cases (plan of
// 2026-11-15, phase 5).
mod check_level;
pub mod each_set;
pub mod equipment;
mod feet;
pub use ohl_implausible as implausible;
pub mod jumper_notes;
pub mod jumper_sets;
pub mod jumper_ways;
// The structures' stiffness for the line's coupled solve (in active
// development: the structure loads, and the checks through
// `check_level`).
mod flexibility;
// Calculation level 4: the structures' full models in the coupled solve
// (plan of 2026-11-15, phase 6).
pub mod full;
mod options;
pub mod own_pull;
pub mod parameter_sets;
pub mod pole;
mod pole_torsion;
mod post_deflection;
mod post_ice;
pub mod post_sets;
// The reference state of the structures (plan of 2026-11-15, phase 5b).
pub mod reference;
pub mod route_types;
pub mod spans;
mod unheld;
mod write;
pub use spans::{SpanRule, SpanSide, WireSelect, WireSide};
pub use unheld::{StringsAlone, strings_alone};

pub use body::add_structure_loads;
pub use check_level::{CheckLevel, LevelSolve, LevelTally, prepare_check_level};
pub use flexibility::{
    FlexibleRun, FlexibleSetup, LoadsSetup, flexible_structures, prepare_structure_loads,
    prepare_structure_loads_at, solve_line_flexible,
};
/// The design codes bundled with OpenOHL as plugins, checked as the
/// applications start (2026-11-18): one that does not load is an error at
/// start, never a fallback to another code ([`ohl_member_check::check_bundled`]).
pub use ohl_member_check::check_bundled as check_bundled_plugins;
pub use options::{
    IceOn, RemovedWire, SnowOn, StructureIce, StructureOptions, WindDirection, snow_load,
    snow_values,
};

use std::collections::BTreeMap;
use std::fmt::Write as _;

use ohl_core::budget::Budget;
use ohl_core::geometry::vec3::norm;
use ohl_line::condition::{Calculation, Condition, Method};
use ohl_line::{Line, Point};
use ohl_weather::WeatherCase;
use serde::Deserialize;

/// `format` of a load case file.
pub const LOAD_CASE_FILE_FORMAT: &str = "ohl-load-cases";
/// Newest format version read. Version 7 (2026-11-15) adds a case's wind
/// direction for the wires and bodies (`wind_direction`) and sets of
/// directions (`wind_directions`), and counts `[case.structure]
/// direction` angles in the program's convention (from; 0° from ahead, 90°
/// from the right, clockwise; files up to 6: 0° from the right, counted
/// towards ahead, read as such — [`WindDirection::OldAngle`]). Version 5 (2026-11-11) adds a broken
/// wire's `subconductors` (some subconductors of a bundle broken,
/// [`BrokenWire::subconductors`]). Version 4 (2026-11-03) adds several
/// broken wires per case (`[[case.broken]]`), removed conductors
/// (`[[case.removed]]`, [`RemovedWire`]), the wires' wind side
/// (`wind_from`), `use_local`, and in `[case.structure]` the wind's
/// direction, ice and snow on the structures ([`StructureOptions`]);
/// version 3 a case's broken wire (`[case.broken]`, [`BrokenWire`]);
/// version 2 a case's `[case.structure]` table ([`StructureWind`]); each
/// written only when a case has one ([`LoadCases::written_version`]);
/// older files read as before.
///
/// Version 8 (decided 2026-11-29) adds a case's own weather on single
/// spans relative to the structure the loads are for (`[[case.spans]]`,
/// [`SpanRule`]) and `mirror`.
pub const LOAD_CASE_FILE_VERSION: u32 = 8;
/// File extension of load case files.
pub const LOAD_CASE_FILE_EXTENSION: &str = "ohllc";

/// The text of OpenOHL's **default load cases** for the structures
/// (`libraries/loadcases/default-load-cases.ohllc`; decided 2026-11-15:
/// "these values are arbitrary but needed to check the codes"): −20 °C,
/// 10 °C and 40 °C (factors 1); 10 °C with 300 Pa of wind from the left
/// and from the right (a factor 1.5 on the wind: transverse 1.5 and
/// `[case.structure] wind_factor = 1.5`); 0 °C with 20 N/m of ice
/// (vertical 1.3); 0 °C with 60 N/m of ice (vertical 1.3), only for the
/// structures at or above 1000 m ([`default_case_groups`]); and the wind
/// along the line, from ahead (0°) and from behind (180°): the weather case
/// "10 °C + 300 Pa wind" with the case's `wind_direction` (file version 7,
/// 2026-11-15) on the wires and the bodies, transverse, longitudinal and the
/// bodies' factor 1.5. They name
/// the default weather cases ([`ohl_weather::DEFAULT_CASES_TEXT`]).
/// **Arbitrary values for checking, not from a design code.**
pub const DEFAULT_LOAD_CASES_TEXT: &str =
    include_str!("../../../libraries/loadcases/default-load-cases.ohllc");

/// The file name the default load cases are shipped under (and kept under
/// in a project that starts with them alone).
pub const DEFAULT_LOAD_CASES_FILE: &str = "default-load-cases.ohllc";

/// OpenOHL's default load cases ([`DEFAULT_LOAD_CASES_TEXT`]), read.
pub fn default_load_cases() -> LoadCases {
    LoadCases::parse(DEFAULT_LOAD_CASES_TEXT).expect("the default load cases read")
}

/// The default load case for structures high up (decided 2026-11-15: "for
/// the 60 it should only be applied above 1000m"): given only to the
/// structures whose ground elevation is at least
/// [`DEFAULT_HIGH_ICE_ELEVATION`] ([`default_case_groups`]).
pub const DEFAULT_HIGH_ICE_CASE: &str = "0 °C + 60 N/m ice";

/// The ground elevation from which [`DEFAULT_HIGH_ICE_CASE`] applies, m
/// (bound included).
pub const DEFAULT_HIGH_ICE_ELEVATION: f64 = 1000.0;

/// The line's structure groups that go with the default load cases: the
/// own list of [`DEFAULT_HIGH_ICE_CASE`] with the rule "ground elevation
/// ≥ [`DEFAULT_HIGH_ICE_ELEVATION`]" — that case only where the rule holds,
/// every other case untouched (an own list never takes other cases away,
/// as a group ticking only that case would: [`ohl_line::groups`]). A new
/// project with the default cases and *Add the default cases…* put it in
/// the line when it has no own list for that case. A structure whose
/// ground elevation is not known takes the case (the safe side).
pub fn default_case_groups() -> Vec<ohl_line::StructureGroup> {
    let mut own = ohl_line::StructureGroup::own_list(DEFAULT_HIGH_ICE_CASE);
    own.description = format!(
        "default: the 60 N/m ice only for structures at or above {DEFAULT_HIGH_ICE_ELEVATION:.0} m \
         of ground elevation (arbitrary values for checking, not from a design code)"
    );
    own.rules.elevation_from = Some(DEFAULT_HIGH_ICE_ELEVATION);
    vec![own]
}

/// The default groups ([`default_case_groups`]) whose load case `line` has
/// no own list for, added to it: returns the cases whose own list was
/// added and those it had already (kept as they are, never replaced).
pub fn add_default_case_groups(line: &mut ohl_line::Line) -> (Vec<String>, Vec<String>) {
    let (mut added, mut kept) = (Vec::new(), Vec::new());
    for g in default_case_groups() {
        let case = g.load_case.clone().unwrap_or_default();
        if line
            .structure_groups
            .iter()
            .any(|x| x.load_case.as_deref() == Some(case.as_str()))
        {
            kept.push(case);
        } else {
            line.structure_groups.push(g);
            added.push(case);
        }
    }
    (added, kept)
}

fn one() -> f64 {
    1.0
}

/// A wire condition, as written in files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WireCondition {
    /// As strung.
    #[default]
    Initial,
    /// After creep.
    Creep,
    /// After the heaviest load.
    Load,
    /// After creep or load, whichever sags more.
    MaxSag,
}

impl WireCondition {
    /// The sections' condition.
    pub fn condition(self) -> Condition {
        match self {
            Self::Initial => Condition::Initial,
            Self::Creep => Condition::Creep,
            Self::Load => Condition::Load,
            Self::MaxSag => Condition::MaxSag,
        }
    }

    /// The name in files.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Initial => "initial",
            Self::Creep => "creep",
            Self::Load => "load",
            Self::MaxSag => "max_sag",
        }
    }

    /// From its name in files.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == name)
    }

    /// Every condition, in words' order.
    pub const ALL: [Self; 4] = [Self::Initial, Self::Creep, Self::Load, Self::MaxSag];

    /// In words.
    pub fn words(self) -> &'static str {
        match self {
            Self::Initial => "as strung",
            Self::Creep => "after creep",
            Self::Load => "after the heaviest load",
            Self::MaxSag => "after creep or load, whichever sags more",
        }
    }
}

/// A load case: a weather case, a wire condition, load factors.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(from = "LoadCaseFile")]
pub struct LoadCase {
    /// Unique name.
    pub name: String,
    /// What it stands for (e.g. a code clause).
    pub description: String,
    /// The weather case, by name.
    pub weather: String,
    /// The wires' condition.
    pub condition: WireCondition,
    /// Factor on the vertical loads.
    pub vertical: f64,
    /// Factor on the transverse loads.
    pub transverse: f64,
    /// Factor on the longitudinal loads.
    pub longitudinal: f64,
    /// Strength (resistance) factor of the capacity checks.
    pub strength: f64,
    /// Tags (code, limit state…).
    pub tags: Vec<String>,
    /// The wind on the structures' own bodies when it differs from the
    /// wires' (version 2; none: the weather case's pressure and the
    /// transverse factor).
    pub structure: Option<StructureWind>,
    /// A broken wire (version 3, roadmap O9): the section solved with the
    /// wire of one of its spans gone, or of every span one at a time
    /// ([`BrokenWire`]); none: every wire whole. With several broken
    /// wires (version 4, `[[case.broken]]`) the first of them, the others
    /// in [`LoadCase::broken_also`] ([`LoadCase::broken_wires`] gives
    /// them all).
    pub broken: Option<BrokenWire>,
    /// The broken wires after the first (version 4; decided 2026-11-03):
    /// all broken together with [`LoadCase::broken`] in one solve per
    /// section.
    pub broken_also: Vec<BrokenWire>,
    /// Removed conductors (`[[case.removed]]`, version 4; decided
    /// 2026-11-03): sections whose wire is not there in this case
    /// ([`RemovedWire`]).
    pub removed: Vec<RemovedWire>,
    /// The side the wind on the wires comes from in this case (version 4;
    /// none: the weather case's). Only meaningful when the weather case
    /// has wind (a note says so when it has none).
    pub wind_from: Option<ohl_weather::WindSide>,
    /// Take the structures' local conditions (version 4): the wires
    /// solved with the spans' local wind and ice for strength
    /// (`ohl_line::local::localized`, `Purpose::Strength`), the structure
    /// bodies' wind times each structure's `wind_static`.
    pub use_local: bool,
    /// The version-4 values for the structure bodies: the wind's
    /// direction, ice and snow on them ([`StructureOptions`]).
    pub on_structure: StructureOptions,
    /// Where the wind comes from in this case, for the wires and the
    /// structure bodies (version 7, decided 2026-11-15; none: the weather
    /// case's): replaces the weather case's direction
    /// ([`WeatherCase::with_direction`]); across the line (`"right"`,
    /// `"left"`, 90°, 270°) the across rule from that side.
    /// `[case.structure] direction` still overrides it for the bodies.
    pub wind_direction: Option<WindDirection>,
    /// A set of directions (version 7): the case solved once per
    /// direction, each as its own case named `<case> (wind from θ°)`
    /// ([`expand_directions`]) — the checks keep the worst, naming it.
    pub wind_directions: Vec<WindDirection>,
    /// For a case made of a set's direction ([`expand_directions`]): the
    /// set case's name (the structures' groups list that one). Not in
    /// files.
    pub of_set: Option<String>,
    /// For a case made of one reading of some subconductors of a bundle
    /// broken ([`expand_cases`], 2026-11-25): true the broken ones hanging
    /// in the spacers of the wires left, false gone from the span; none:
    /// not expanded — solved gone, the other reading said not solved. Not
    /// in files.
    pub hanging: Option<bool>,
    /// The spans' own weather relative to the structure the loads are for
    /// (`[[case.spans]]`, version 8, decided 2026-11-29: unbalanced ice and
    /// wind; [`spans`]): the first rule matching a span of a wire gives
    /// it, the others keep the weather case. Empty: every span the
    /// weather case, as before.
    pub spans: Vec<SpanRule>,
    /// With [`LoadCase::spans`] naming a side: also solve the rules with
    /// back and ahead (and left and right) swapped, each its own case
    /// ([`spans::expand_mirrors`]; default true, the safe side).
    pub mirror: bool,
    /// For a case made of one way of a mirrored case
    /// ([`spans::expand_mirrors`]): (back and ahead swapped, left and right
    /// swapped). Not in files.
    pub mirrored: Option<(bool, bool)>,
}

/// A load case as files give it (versions 1 to 4).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoadCaseFile {
    name: String,
    #[serde(default)]
    description: String,
    weather: String,
    #[serde(default)]
    condition: WireCondition,
    #[serde(default = "one")]
    vertical: f64,
    #[serde(default = "one")]
    transverse: f64,
    #[serde(default = "one")]
    longitudinal: f64,
    #[serde(default = "one")]
    strength: f64,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    structure: Option<StructureFile>,
    #[serde(default)]
    broken: Option<OneOrMany<BrokenWire>>,
    #[serde(default)]
    removed: Vec<RemovedWire>,
    #[serde(default)]
    wind_from: Option<ohl_weather::WindSide>,
    #[serde(default)]
    use_local: bool,
    #[serde(default)]
    wind_direction: Option<WindDirection>,
    #[serde(default)]
    wind_directions: Vec<WindDirection>,
    #[serde(default)]
    spans: Vec<SpanRule>,
    #[serde(default = "yes")]
    mirror: bool,
}

fn yes() -> bool {
    true
}

/// The `[case.structure]` table as files give it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StructureFile {
    #[serde(
        default,
        deserialize_with = "ohl_core::units::si::de_opt::<_, ohl_core::units::Stress>"
    )]
    wind_pressure: Option<f64>,
    #[serde(default)]
    wind_factor: Option<f64>,
    #[serde(default)]
    direction: Option<WindDirection>,
    #[serde(default)]
    ice: Option<StructureIce>,
    #[serde(default)]
    ice_factor: Option<f64>,
    #[serde(
        default,
        deserialize_with = "ohl_core::units::si::de_opt::<_, ohl_core::units::Density>"
    )]
    ice_density: Option<f64>,
    #[serde(default)]
    snow: bool,
    #[serde(default)]
    snow_shape: Option<f64>,
    #[serde(default)]
    snow_exposure: Option<f64>,
    #[serde(default)]
    snow_thermal: Option<f64>,
}

/// One table (`[case.broken]`, version 3) or several (`[[case.broken]]`,
/// version 4).
struct OneOrMany<T>(Vec<T>);

impl<'de, T: serde::de::DeserializeOwned> Deserialize<'de> for OneOrMany<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = toml::Value::deserialize(d)?;
        match v {
            toml::Value::Array(items) => items
                .into_iter()
                .map(|i| i.try_into::<T>().map_err(serde::de::Error::custom))
                .collect::<Result<Vec<T>, D::Error>>()
                .map(OneOrMany),
            one => one
                .try_into::<T>()
                .map(|t| OneOrMany(vec![t]))
                .map_err(serde::de::Error::custom),
        }
    }
}

impl From<LoadCaseFile> for LoadCase {
    fn from(f: LoadCaseFile) -> Self {
        let mut broken = f.broken.map_or_else(Vec::new, |b| b.0).into_iter();
        let (structure, on_structure) = match f.structure {
            None => (None, StructureOptions::default()),
            Some(s) => (
                Some(StructureWind {
                    wind_pressure: s.wind_pressure,
                    wind_factor: s.wind_factor,
                }),
                StructureOptions {
                    direction: s.direction,
                    ice: s.ice,
                    ice_factor: s.ice_factor,
                    ice_density: s.ice_density,
                    snow: s.snow,
                    snow_shape: s.snow_shape,
                    snow_exposure: s.snow_exposure,
                    snow_thermal: s.snow_thermal,
                },
            ),
        };
        Self {
            name: f.name,
            description: f.description,
            weather: f.weather,
            condition: f.condition,
            vertical: f.vertical,
            transverse: f.transverse,
            longitudinal: f.longitudinal,
            strength: f.strength,
            tags: f.tags,
            structure,
            broken: broken.next(),
            broken_also: broken.collect(),
            removed: f.removed,
            wind_from: f.wind_from,
            use_local: f.use_local,
            on_structure,
            wind_direction: f.wind_direction,
            wind_directions: f.wind_directions,
            of_set: None,
            hanging: None,
            spans: f.spans,
            mirror: f.mirror,
            mirrored: None,
        }
    }
}

/// A load case's broken wire (`[case.broken]`, version 3; roadmap O9,
/// decided 2026-10-19 and 2026-10-25): in that case the section `section`
/// is solved with the wire of span `span` gone
/// (`ohl_line::solve::solve_section_broken`), the other wires as they
/// are. The wire is named by its section and span; `set`, when given, is
/// the set of the section's points at the span's ends (the wire of that
/// set in that span, as the structures number their wire points): a
/// check that the span is the wire meant, refused when neither end has
/// it. A bundle's broken wire is its whole phase (every subconductor in
/// that span) unless `subconductors` says how many of them break (version
/// 5, [`BrokenWire::subconductors`]). `span = "every"`: a case per span, one at a time, and for
/// each structure point the largest of each force component (by size,
/// its sign kept) with the span giving it — an envelope, no bound for a
/// check (the components may come from different spans, the smaller of a
/// load down and an uplift is not kept): the checks take each break on its own
/// ([`CaseLoads::broken_each`]).
///
/// ```toml
/// [case.broken]
/// section = "S3"
/// span = 2        # 1 = the section's first span; or "every"
/// set = 1         # optional
/// subconductors = 1   # optional, version 5: of a bundle, how many break
/// ```
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrokenWire {
    /// The section, by id.
    pub section: String,
    /// The span, or every span one at a time.
    pub span: BrokenSpan,
    /// The set of the wire at the span's ends (a check; none: not
    /// checked).
    #[serde(default)]
    pub set: Option<u32>,
    /// A bundle: how many of its subconductors break in the span (version
    /// 5, roadmap O22 item 7): 1 to the bundle's number. None, or all of
    /// them: the whole phase — the default, and the larger unbalance on
    /// the structures. Fewer: the wires left keep pulling
    /// (`ohl_line::solve::solve_section_breaks`: the broken ones taken as
    /// gone from the span), so the unbalance is smaller; the tension of
    /// the wires left with the broken ones hanging in their spacers is
    /// not checked (said in the case's notes). Same solve time.
    #[serde(default)]
    pub subconductors: Option<u32>,
}

/// Which span of a [`BrokenWire`] is broken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrokenSpan {
    /// Span `n`, counted from 1 (the section's first span is 1).
    One(usize),
    /// Every span of the section, one at a time (the worst kept).
    Every,
}

impl<'de> Deserialize<'de> for BrokenSpan {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Number(i64),
            Text(String),
        }
        match Raw::deserialize(d)? {
            Raw::Number(n) if n >= 1 => Ok(Self::One(n as usize)),
            Raw::Number(n) => Err(serde::de::Error::custom(format!(
                "span {n}: spans are counted from 1"
            ))),
            Raw::Text(t) if t == "every" => Ok(Self::Every),
            Raw::Text(t) => Err(serde::de::Error::custom(format!(
                "span \"{t}\": a span number (from 1) or \"every\""
            ))),
        }
    }
}

impl BrokenWire {
    /// In words for names and notes: `S3 span 2 set 1 broken`,
    /// `S3 every span broken, one at a time`.
    pub fn describe(&self) -> String {
        let set = self.set.map_or(String::new(), |s| format!(" set {s}"));
        let some = self.subconductors.map_or(String::new(), |k| {
            format!(" ({k} subconductor{})", if k == 1 { "" } else { "s" })
        });
        match self.span {
            BrokenSpan::One(n) => format!("{} span {n}{set} broken{some}", self.section),
            BrokenSpan::Every => {
                format!(
                    "{}{set} every span broken{some}, one at a time",
                    self.section
                )
            }
        }
    }

    /// The breaks of the spans `spans` (from 0, as [`BrokenWire::spans`]
    /// gives them) for the solve: each with this wire's subconductors, the
    /// broken ones `hanging` in the spacers of the wires left or gone
    /// ([`LoadCase::hanging`]).
    pub fn breaks(&self, spans: &[usize], hanging: bool) -> Vec<ohl_line::solve::Break> {
        spans
            .iter()
            .map(|&span| ohl_line::solve::Break {
                span,
                subconductors: self.subconductors,
                hanging,
            })
            .collect()
    }

    /// Whether some subconductors of a bundle break, not all ([`expand_cases`]
    /// solves such a case in both readings): `subconductors` below the
    /// bundle of its section in `line` (a section not there: false).
    pub fn is_partial(&self, line: &Line) -> bool {
        self.subconductors.is_some_and(|k| {
            line.sections
                .iter()
                .find(|s| s.id == self.section)
                .is_some_and(|s| k < s.bundle.max(1))
        })
    }

    /// What a case's notes say of some subconductors broken (none: the
    /// whole phase, or a section the line does not have): how many of
    /// how many, which reading is solved ([`LoadCase::hanging`]: hanging,
    /// gone, or none — not expanded, gone, the other reading said not
    /// solved), what does not depend on which subconductor, and what is
    /// not on the structure.
    pub fn partial_note(&self, line: &Line, hanging: Option<bool>) -> Option<String> {
        let k = self.subconductors?;
        let n = line
            .sections
            .iter()
            .find(|s| s.id == self.section)?
            .bundle
            .max(1);
        (k < n).then(|| {
            let reading = match hanging {
                Some(true) => {
                    "the broken ones hanging in the spacers of the wires left (their weight, ice \
                     and wind carried by the wires left, their own tension none; a broken end \
                     resting on the ground left out: conservative) — of the two readings the \
                     one with the larger tension of the wires left (so the larger pull at the \
                     section's ends) and the larger vertical loads; the larger unbalance next to \
                     the break is the other reading's own case (broken subconductors gone)"
                }
                Some(false) => {
                    "the broken ones gone from the span (the least pull left in it) — of the two \
                     readings the one with the larger unbalance at the structures next to the \
                     break (smaller than the whole phase broken); the larger tension of the wires \
                     left (and pull at the section's ends) and the larger vertical loads are the \
                     other reading's own case (broken subconductors hanging)"
                }
                None => {
                    "the broken ones gone from the span (the larger unbalance next to the \
                     break); NOT ON THE SAFE SIDE: the other reading, the broken ones hanging in \
                     the spacers of the wires left, is not solved here, so the tension of the \
                     wires left, the pull at the section's ends and the vertical loads can be \
                     larger than shown; \
                     the structure checks and Compute structure loads solve both readings, each \
                     its own case"
                }
            };
            format!(
                "{k} of {n} subconductors of {} broken: the static state after the break, \
                 {reading}; which subconductor breaks does not change the loads (one wire per \
                 phase in the solve; a string pinned at its point takes the bundle's pull \
                 through it); NOT ON THE SAFE SIDE where the set hangs from two strings or more \
                 at separate points of the structure modelled as one attachment point: the \
                 couple of the bundle's one-sided pull (the broken subconductors' tension \
                 times their distance from the bundle's centre) is not put on the structure, \
                 so the cross-arm's torsion and one string's attachment load can be larger; \
                 add that couple by hand",
                self.section
            )
        })
    }

    /// The spans broken in `line` (0 = first): the one, or every span of
    /// the section. Err: no such section or span, or the set given at
    /// neither end of the span.
    pub fn spans(&self, line: &Line) -> Result<Vec<usize>, String> {
        let s = line
            .sections
            .iter()
            .find(|s| s.id == self.section)
            .ok_or_else(|| format!("broken wire: no section {}", self.section))?;
        let n = s.points.len().saturating_sub(1);
        let spans: Vec<usize> = match self.span {
            BrokenSpan::One(k) if (1..=n).contains(&k) => vec![k - 1],
            BrokenSpan::One(k) => {
                return Err(format!(
                    "broken wire: section {} has no span {k} (it has {n})",
                    self.section
                ));
            }
            BrokenSpan::Every => (0..n).collect(),
        };
        if let Some(k) = self.subconductors {
            let bundle = s.bundle.max(1);
            if k == 0 || k > bundle {
                return Err(format!(
                    "broken wire: {k} subconductors of section {} (a bundle of {bundle}: 1 to \
                     {bundle}; none given: the whole phase)",
                    self.section
                ));
            }
        }
        if let Some(set) = self.set {
            for &k in &spans {
                if s.points[k].set != set && s.points[k + 1].set != set {
                    return Err(format!(
                        "broken wire: span {} of section {} is not of set {set} (its ends: sets \
                         {} and {})",
                        k + 1,
                        self.section,
                        s.points[k].set,
                        s.points[k + 1].set
                    ));
                }
            }
        }
        Ok(spans)
    }
}

/// A load case's own values for the wind on the structure bodies
/// (`[case.structure]`, version 2): each one given replaces the line's
/// value for the structures only — the wires and strings keep the weather
/// case's pressure and the transverse factor. A design code that treats
/// the wind on pylons apart from the wind on the wires writes them (a
/// design-code plugin in the `.ohllc` text it generates). A gust or
/// structure factor of a code goes into the pressure or the factor;
/// drag (force) coefficients stay with the structure (its wind bands,
/// its members' sections, its pole).
#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructureWind {
    /// The wind pressure on the structure bodies, Pa (none: the weather
    /// case's `wind_pressure`).
    #[serde(
        default,
        deserialize_with = "ohl_core::units::si::de_opt::<_, ohl_core::units::Stress>"
    )]
    pub wind_pressure: Option<f64>,
    /// The factor on that pressure (none: the case's `transverse`
    /// factor).
    #[serde(default)]
    pub wind_factor: Option<f64>,
}

impl StructureWind {
    /// Neither value given.
    pub fn is_empty(&self) -> bool {
        self.wind_pressure.is_none() && self.wind_factor.is_none()
    }
}

/// The wind on a structure's own body in a load case, as every structure
/// check takes it ([`LoadCase::structure_wind`]): the wind bands of the
/// usage, the member wind of the finite-element check, the wind on a
/// pole, and the line cases in the structure application.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyWind {
    /// Pressure, Pa (unfactored).
    pub pressure: f64,
    /// Factor on it.
    pub factor: f64,
    /// Where it blows, across the line in the structure's axes: −1 to the
    /// left (−x, the wind from the right), +1 to the right. With a
    /// direction along or at an angle to the line ([`BodyWind::direction`]):
    /// the transverse part of where it blows ([`BodyWind::towards_xy`]
    /// gives both parts).
    pub towards: f64,
    /// Where the wind comes from (version 4, `[case.structure]
    /// direction`; [`WindDirection`]: 0° from ahead, 90° from the
    /// right); by default the direction of the wind on the wires (at an
    /// angle, or across from their side).
    pub direction: WindDirection,
    /// The pressure is the case's own (`[case.structure]`), not the
    /// weather case's.
    pub own_pressure: bool,
    /// The factor is the case's own, not its transverse factor.
    pub own_factor: bool,
    /// The direction is the wires' at an angle, relative to the line at
    /// the structure (version 7), not in the structure's axes
    /// ([`BodyWind::on_structure`] turns it for a turned structure).
    pub relative_to_line: bool,
}

impl Default for BodyWind {
    /// No wind (pressure 0, factor 1, to the left).
    fn default() -> Self {
        Self {
            pressure: 0.0,
            factor: 1.0,
            towards: -1.0,
            direction: WindDirection::Right,
            own_pressure: false,
            own_factor: false,
            relative_to_line: false,
        }
    }
}

/// How far structure `s` is turned off the line's direction at it,
/// degrees clockwise from the line's ahead to the structure's (−180 to
/// 180); none where the line gives no direction there.
pub fn structure_turn(line: &Line, s: &ohl_line::Structure) -> Option<f64> {
    let a = line.bisected_direction_at([s.position[0], s.position[1]])?;
    let line_deg = a[1].atan2(a[0]).to_degrees();
    Some((s.orientation_deg + 90.0 - line_deg + 180.0).rem_euclid(360.0) - 180.0)
}

impl BodyWind {
    /// Pressure × factor, Pa: the design pressure on the body.
    pub fn factored(&self) -> f64 {
        self.pressure * self.factor
    }

    /// Where it blows, a unit vector in the structure's axes (x right of
    /// the line, y ahead).
    pub fn towards_xy(&self) -> [f64; 2] {
        self.direction.towards()
    }

    /// It blows along the line, or at an angle to it (not straight
    /// across).
    pub fn has_longitudinal(&self) -> bool {
        self.towards_xy()[1].abs() > 1e-12
    }

    /// For the body of structure `s` of `line`: a direction relative to
    /// the line ([`BodyWind::relative_to_line`]) in the structure's axes
    /// when it is turned off the line's direction (more than 1e-9°); else
    /// as it is.
    pub fn on_structure(mut self, line: &Line, s: &ohl_line::Structure) -> Self {
        if !self.relative_to_line {
            return self;
        }
        if let Some(turn) = structure_turn(line, s).filter(|t| t.abs() >= 1e-9) {
            self.direction =
                WindDirection::Angle((self.direction.degrees() + turn).rem_euclid(360.0));
            self.towards = self.direction.towards()[0];
            self.relative_to_line = false;
        }
        self
    }

    /// The case gives a value of its own for the structures.
    pub fn is_own(&self) -> bool {
        self.own_pressure || self.own_factor
    }

    /// Where the values come from, for notes: empty when both are the
    /// line's (the weather case's pressure, the transverse factor).
    pub fn origin(&self) -> &'static str {
        match (self.own_pressure, self.own_factor) {
            (true, true) => "the load case's own pressure and factor for the structures",
            (true, false) => "the load case's own pressure for the structures",
            (false, true) => "the load case's own factor for the structures",
            (false, false) => "",
        }
    }
}

/// The name of the load case of weather case `weather` on its own
/// ([`LoadCase::from_weather`]).
pub const WEATHER_CASE_PREFIX: &str = "weather: ";

/// The tag of a load case made of a weather case on its own.
pub const WEATHER_CASE_TAG: &str = "weather case";

/// How every note begins that says what of the snow a case asks for is left
/// out, or can be too low, at a structure.
pub const SNOW_NOT_SAFE: &str = "snow on the structures: NOT ON THE SAFE SIDE: ";

/// Said where a case asks for snow on the structures and a structure gives
/// no snow on the ground ([`LoadCase::structure_snow_not_given`]).
pub const SNOW_NOT_GIVEN: &str = "snow on the structures: NOT ON THE SAFE SIDE: no snow on the \
     ground given, so the snow this case asks for is left out: its weight is missing from the \
     loads, and the forces and usages can be too low. Give the snow on the ground (the \
     structure's local snow_ground, or snow_altitude), or take the snow out of the case";

impl LoadCase {
    /// Weather case `weather` on its own as a load case (the line's
    /// weather cases sent to the structures, Criteria › Weather cases for
    /// structures): named `weather: <name>`, the wires as strung
    /// (initial), every factor 1 (strength too), tagged
    /// [`WEATHER_CASE_TAG`]. Load cases (`.ohllc`) add factors and
    /// combinations on top.
    pub fn from_weather(weather: &str) -> Self {
        Self {
            name: format!("{WEATHER_CASE_PREFIX}{weather}"),
            description: format!("weather case \"{weather}\", factors 1"),
            weather: weather.to_owned(),
            condition: WireCondition::Initial,
            vertical: 1.0,
            transverse: 1.0,
            longitudinal: 1.0,
            strength: 1.0,
            tags: vec![WEATHER_CASE_TAG.to_owned()],
            structure: None,
            broken: None,
            broken_also: Vec::new(),
            removed: Vec::new(),
            wind_from: None,
            use_local: false,
            on_structure: StructureOptions::default(),
            wind_direction: None,
            wind_directions: Vec::new(),
            of_set: None,
            hanging: None,
            spans: Vec::new(),
            mirror: true,
            mirrored: None,
        }
    }

    /// The name the structures' groups know it by: a set's direction case
    /// ([`LoadCase::of_set`]) the set case's, else its own.
    pub fn set_name(&self) -> &str {
        self.of_set.as_deref().unwrap_or(&self.name)
    }

    /// Every broken wire of the case: [`LoadCase::broken`] and
    /// [`LoadCase::broken_also`], in order.
    pub fn broken_wires(&self) -> impl Iterator<Item = &BrokenWire> {
        self.broken.iter().chain(&self.broken_also)
    }

    /// Whether a wire of the case is broken.
    pub fn has_broken(&self) -> bool {
        self.broken.is_some() || !self.broken_also.is_empty()
    }

    /// Sets the broken wires (the first in [`LoadCase::broken`]).
    pub fn set_broken(&mut self, wires: Vec<BrokenWire>) {
        let mut it = wires.into_iter();
        self.broken = it.next();
        self.broken_also = it.collect();
    }

    /// The weather case `weather` as this case takes it for the wires:
    /// its wind from [`LoadCase::wind_from`] when given.
    ///
    /// Version 7: its direction from [`LoadCase::wind_direction`] when
    /// given ([`WeatherCase::with_direction`]); `wind_from` on a weather
    /// case with a direction at an angle: across from that side.
    pub fn wire_weather(&self, weather: &WeatherCase) -> WeatherCase {
        let w = match self.wind_from {
            Some(side) if weather.wind_direction.is_some() => {
                weather.with_direction(WindDirection::of_side(side))
            }
            Some(side) if side != weather.wind_from => WeatherCase {
                wind_from: side,
                ..weather.clone()
            },
            _ => weather.clone(),
        };
        match self.wind_direction {
            Some(d) => w.with_direction(d),
            None => w,
        }
    }

    /// Whether the case uses anything of file version 8: its spans' own
    /// weather (`[[case.spans]]`).
    pub fn uses_version_8(&self) -> bool {
        !self.spans.is_empty()
    }

    /// Whether the case uses anything of file version 7: a wind direction
    /// or a set of them, or a body direction in the program's convention
    /// (an angle given since version 7; an old angle stays at its
    /// version).
    pub fn uses_version_7(&self) -> bool {
        self.wind_direction.is_some()
            || !self.wind_directions.is_empty()
            || self
                .on_structure
                .direction
                .is_some_and(WindDirection::is_new_angle)
    }

    /// Whether the case uses anything of file version 6: the weather
    /// case's ice on the structures, or a factor on their ice.
    pub fn uses_version_6(&self) -> bool {
        self.on_structure.ice == Some(StructureIce::Weather)
            || self.on_structure.ice_factor.is_some()
    }

    /// Whether the case uses anything of file version 5: a broken wire
    /// with some subconductors of its bundle only.
    pub fn uses_version_5(&self) -> bool {
        self.broken_wires().any(|b| b.subconductors.is_some())
    }

    /// Whether the case uses anything of file version 4.
    pub fn uses_version_4(&self) -> bool {
        !self.broken_also.is_empty()
            || !self.removed.is_empty()
            || self.wind_from.is_some()
            || self.use_local
            || !self.on_structure.is_empty()
    }

    /// The wind on the structures' own bodies in this case with weather
    /// case `weather` (the one it names): the pressure of its
    /// `[case.structure]` table, else the weather case's; the factor
    /// there, else the transverse factor; the side from the weather case.
    /// One rule for the line's structure checks and the structure
    /// application.
    ///
    /// Version 4: the side is the case's `wind_from` when given, and the
    /// direction `[case.structure] direction` when given
    /// ([`BodyWind::direction`]).
    ///
    /// Version 7 (2026-11-15): without `[case.structure] direction`, the
    /// wires' direction at an angle ([`LoadCase::wire_weather`],
    /// [`WeatherCase::oblique`]), relative to the line — in the
    /// structure's axes for a structure turned off the line's direction
    /// ([`LoadCase::in_structure_axes`]).
    pub fn structure_wind(&self, weather: &WeatherCase) -> BodyWind {
        let own = self.structure.unwrap_or_default();
        let wires = self.wire_weather(weather);
        let side = wires.wind_from;
        let relative_to_line = self.on_structure.direction.is_none() && wires.oblique().is_some();
        let direction = self
            .on_structure
            .direction
            .or(wires.oblique())
            .unwrap_or(WindDirection::of_side(side));
        BodyWind {
            pressure: own
                .wind_pressure
                .unwrap_or_else(|| weather.wind_pressure.si()),
            factor: own.wind_factor.unwrap_or(self.transverse),
            towards: direction.towards()[0],
            direction,
            own_pressure: own.wind_pressure.is_some(),
            own_factor: own.wind_factor.is_some(),
            relative_to_line,
        }
    }

    /// [`LoadCase::structure_wind`] at structure `s`: with
    /// [`LoadCase::use_local`], the pressure times its local
    /// `wind_static` (none given: as the case).
    pub fn structure_wind_at(
        &self,
        weather: &WeatherCase,
        s: Option<&ohl_line::Structure>,
    ) -> BodyWind {
        let mut body = self.structure_wind(weather);
        if self.use_local
            && let Some(f) = s.and_then(|s| s.local.wind_static)
        {
            body.pressure *= f;
        }
        body
    }

    /// The case for the body of structure `s` turned off the line's
    /// direction: a body wind taken from the wires' direction at an angle
    /// (relative to the line, [`LoadCase::structure_wind`]) given in the
    /// structure's axes as its `[case.structure] direction` (decided
    /// 2026-11-15, question 11). None — the case as it is — without such a
    /// direction, or where the structure's axes are the line's (within
    /// 1e-9°), or the line gives no direction there.
    pub fn in_structure_axes(
        &self,
        weather: &WeatherCase,
        line: &Line,
        s: &ohl_line::Structure,
    ) -> Option<LoadCase> {
        if self.on_structure.direction.is_some() {
            return None;
        }
        let d = self.wire_weather(weather).oblique()?;
        let turn = structure_turn(line, s)?;
        if turn.abs() < 1e-9 {
            return None;
        }
        let mut case = self.clone();
        case.on_structure.direction =
            Some(WindDirection::Angle((d.degrees() + turn).rem_euclid(360.0)));
        Some(case)
    }

    /// The ice on structure `s` in this case with weather case `weather`
    /// ([`StructureOptions::ice`]): a thickness given, with `ice = true`
    /// the structure's local `structure_ice`, with `ice = "weather"` the
    /// weather case's ice thickness on the wires (version 6); with `ice =
    /// false` none. Not given (decided 2026-11-04: "yes apply local ice
    /// too"): a case taking the local conditions ([`LoadCase::use_local`],
    /// or a check's switch, [`with_local`]) whose weather case has ice
    /// ([`WeatherCase::has_ice`]) puts the structure's local
    /// `structure_ice` on it ([`LoadCase::takes_local_ice`]); else none.
    /// The thickness times [`StructureOptions::ice_factor`] (version 6).
    /// None too where the structure gives no local ice, or a thickness 0.
    /// Err: ice to put and no density — neither the case's `ice_density`
    /// nor the weather case's (none is made up; the weather case's ice
    /// takes glaze ice where it gives none, as the wires do) —, or `ice =
    /// "weather"` with a weather case giving its ice as a load per metre
    /// of wire, which is no thickness for a structure (none is made up).
    pub fn structure_ice_at(
        &self,
        weather: &WeatherCase,
        s: Option<&ohl_line::Structure>,
    ) -> Result<Option<IceOn>, String> {
        let local = || s.and_then(|s| s.local.structure_ice);
        let thickness = match self.on_structure.ice {
            Some(StructureIce::NoIce) => return Ok(None),
            Some(StructureIce::Thickness(t)) => t,
            Some(StructureIce::Weather) => {
                if weather.ice_load.is_some_and(|l| l.si() > 0.0) {
                    return Err(format!(
                        "load case {}: ice on the structures \"the weather case's\", but \
                         weather case \"{}\" gives its ice as a load per metre of wire, no \
                         thickness for a structure: give a thickness in the weather case or \
                         on the structures (none is made up)",
                        self.name, weather.name
                    ));
                }
                weather.ice_thickness.si()
            }
            Some(StructureIce::Local) => match local() {
                Some(t) => t,
                None => return Ok(None),
            },
            None if self.takes_local_ice(weather) => match local() {
                Some(t) => t,
                None => return Ok(None),
            },
            None => return Ok(None),
        };
        let thickness = thickness * self.on_structure.ice_factor.unwrap_or(1.0);
        if thickness <= 0.0 {
            return Ok(None);
        }
        let density = if self.on_structure.ice == Some(StructureIce::Weather) {
            self.on_structure
                .ice_density
                .unwrap_or_else(|| weather.ice_density_or_glaze().si())
        } else {
            self.ice_density(weather)?
        };
        Ok(Some(IceOn { thickness, density }))
    }

    /// Whether this case puts the structures' local ice on them without
    /// saying so: it gives no `[case.structure] ice`, takes the local
    /// conditions and its weather case has ice (decided 2026-11-04).
    pub fn takes_local_ice(&self, weather: &WeatherCase) -> bool {
        self.on_structure.ice.is_none() && self.use_local && weather.has_ice()
    }

    /// Whether this case may put ice or snow on the structures: ice or
    /// snow given, or the local ice taken ([`LoadCase::takes_local_ice`]).
    pub fn ices_or_snows(&self, weather: &WeatherCase) -> bool {
        matches!(
            self.on_structure.ice,
            Some(StructureIce::Local | StructureIce::Thickness(_))
        ) || (self.on_structure.ice == Some(StructureIce::Weather) && weather.has_ice())
            || self.on_structure.snow
            || self.takes_local_ice(weather)
    }

    /// The density of the ice on the structures: the case's
    /// `ice_density`, else the weather case's. Err: neither gives one
    /// (none is made up).
    pub fn ice_density(&self, weather: &WeatherCase) -> Result<f64, String> {
        self.on_structure
            .ice_density
            .or(weather.ice_density.map(|d| d.si()))
            .ok_or_else(|| {
                if self.takes_local_ice(weather) {
                    format!(
                        "load case {}: the structures' local ice (the case takes the local \
                         conditions and weather case \"{}\" has ice) needs a density: give \
                         [case.structure] ice_density, the weather case's ice density, or \
                         ice = false for no ice on the structures (none is made up)",
                        self.name, weather.name
                    )
                } else {
                    format!(
                        "load case {}: ice on the structures needs a density: give \
                         [case.structure] ice_density (weather case \"{}\" gives none)",
                        self.name, weather.name
                    )
                }
            })
    }

    /// What is said at structure `s` when this case asks for snow and its
    /// snow on the ground is not given ([`SNOW_NOT_GIVEN`]; none: it is, or
    /// no snow in this case). Never a plain pass (2026-12-26; before, said
    /// without a mark).
    pub fn structure_snow_not_given(&self, s: Option<&ohl_line::Structure>) -> Option<String> {
        (self.on_structure.snow && self.structure_snow_at(s) == Ok(None))
            .then(|| SNOW_NOT_GIVEN.to_owned())
    }

    /// The snow on structure `s` in this case ([`StructureOptions::snow`]):
    /// its snow on the ground ([`ohl_line::local::LocalConditions::snow`])
    /// and μ C_e C_T, the standard's values where not given
    /// ([`snow_values`]); none without snow or without the snow on the
    /// ground there. Err: the standard's values are needed and missing —
    /// no snow load, said NOT ON THE SAFE SIDE with why.
    pub fn structure_snow_at(
        &self,
        s: Option<&ohl_line::Structure>,
    ) -> Result<Option<SnowOn>, String> {
        self.structure_snow_by(s, snow_values)
    }

    /// [`Self::structure_snow_at`] with the standard's `values`, asked only
    /// where the user gives none.
    fn structure_snow_by<'a>(
        &self,
        s: Option<&ohl_line::Structure>,
        values: impl FnOnce() -> Result<&'a ohl_line::local::SnowValues, &'a str>,
    ) -> Result<Option<SnowOn>, String> {
        let Some(s) = s.filter(|_| self.on_structure.snow) else {
            return Ok(None);
        };
        if s.local.snow(None).is_none() && !s.local.snow_needs_values() {
            return Ok(None);
        }
        let on = |v: Option<&ohl_line::local::SnowValues>| {
            Some(SnowOn {
                ground: s.local.snow(v)?,
                factor: self.on_structure.snow_factor(v)?,
            })
        };
        if let Some(snow) = on(None) {
            return Ok(Some(snow));
        }
        let given = values().map_err(|why| {
            format!(
                "snow on the structures: NOT ON THE SAFE SIDE: no snow load counted, so the \
                 vertical load is too low — the standard's snow values are missing: {why}. Mend \
                 what is named here, or give the snow on the ground s_k (the structure's local \
                 snow_ground) and the case's μ, C_e and C_T"
            )
        })?;
        Ok(on(Some(given)))
    }

    /// Whether structure `s` stands higher than the standard gives the snow
    /// on the ground for ([`ohl_line::local::GroundSnow::up_to`]; the higher
    /// of its reference altitude and the ground it is placed at), its s_k
    /// taken from the altitude: said NOT ON THE SAFE SIDE, in words for the
    /// results. None: not, s_k given, or no snow in this case.
    pub fn structure_snow_beyond(&self, s: Option<&ohl_line::Structure>) -> Option<String> {
        let s = s.filter(|s| self.on_structure.snow && s.local.snow_needs_values())?;
        let v = snow_values().ok()?;
        let up_to = v.ground.up_to.as_ref()?;
        (s.local.snow_altitude?.max(s.position[2]) > up_to.altitude).then(|| {
            format!(
                "snow on the structures: NOT ON THE SAFE SIDE: above {} m {} gives no snow on the \
                 ground ({}: {}); its formula {} is used all the same, and the real snow can be \
                 heavier. Give the snow on the ground s_k of a study of the site (the \
                 structure's local snow_ground)",
                up_to.altitude, v.standard, up_to.clause, up_to.above, v.ground.source
            )
        })
    }

    /// Checks the factors.
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("a load case without a name".into());
        }
        for (what, f) in [
            ("vertical", self.vertical),
            ("transverse", self.transverse),
            ("longitudinal", self.longitudinal),
            ("strength", self.strength),
        ] {
            if !(f.is_finite() && (0.0..=100.0).contains(&f)) {
                return Err(format!("{}: {what} factor {f} (0 to 100)", self.name));
            }
        }
        if self.strength == 0.0 {
            return Err(format!("{}: strength factor 0", self.name));
        }
        let mut every = None;
        let mut seen: Vec<(&str, BrokenSpan)> = Vec::new();
        for b in self.broken_wires() {
            if b.section.trim().is_empty() {
                return Err(format!("{}: a broken wire without a section", self.name));
            }
            if b.subconductors == Some(0) {
                return Err(format!(
                    "{}: {}: subconductors = 0 (at least 1; none given: the whole phase)",
                    self.name,
                    b.describe()
                ));
            }
            if seen.contains(&(b.section.as_str(), b.span)) {
                return Err(format!("{}: {} given twice", self.name, b.describe()));
            }
            seen.push((b.section.as_str(), b.span));
            if b.span == BrokenSpan::Every {
                if every.is_some() {
                    return Err(format!(
                        "{}: span = \"every\" in one broken wire only per case (each span of \
                         that section one at a time)",
                        self.name
                    ));
                }
                every = Some(b.section.as_str());
            }
        }
        if let Some(sec) = every
            && self.broken_wires().filter(|b| b.section == sec).count() > 1
        {
            return Err(format!(
                "{}: section {sec} has span = \"every\" (each span broken one at a time) and \
                 another broken span: give them in separate cases",
                self.name
            ));
        }
        let mut removed = std::collections::BTreeSet::new();
        for r in &self.removed {
            if r.section.trim().is_empty() {
                return Err(format!("{}: a removed wire without a section", self.name));
            }
            if !removed.insert(r.section.as_str()) {
                return Err(format!(
                    "{}: section {} removed twice",
                    self.name, r.section
                ));
            }
            if self.broken_wires().any(|b| b.section == r.section) {
                return Err(format!(
                    "{}: section {} is both removed and broken (a removed wire is not there to \
                     break)",
                    self.name, r.section
                ));
            }
        }
        self.on_structure
            .check()
            .map_err(|e| format!("{}: {e}", self.name))?;
        if self.wind_direction.is_some() && !self.wind_directions.is_empty() {
            return Err(format!(
                "{}: give wind_direction or wind_directions, not both",
                self.name
            ));
        }
        if self.wind_from.is_some()
            && (self.wind_direction.is_some() || !self.wind_directions.is_empty())
        {
            return Err(format!(
                "{}: give wind_from or a wind direction, not both (wind_from = \"right\" is \
                 wind_direction = 90, \"left\" 270)",
                self.name
            ));
        }
        for d in self.wind_direction.iter().chain(&self.wind_directions) {
            if !d.degrees().is_finite() {
                return Err(format!("{}: wind direction not a number", self.name));
            }
        }
        let mut seen: Vec<f64> = Vec::new();
        for d in &self.wind_directions {
            if seen.contains(&d.degrees()) {
                return Err(format!(
                    "{}: wind direction {}° given twice in wind_directions",
                    self.name,
                    d.degrees()
                ));
            }
            seen.push(d.degrees());
        }
        for r in &self.spans {
            r.check().map_err(|e| format!("{}: {e}", self.name))?;
        }
        if let Some(s) = &self.structure {
            if let Some(p) = s.wind_pressure
                && !(p.is_finite() && p >= 0.0)
            {
                return Err(format!(
                    "{}: structure wind_pressure {p} Pa (0 or more)",
                    self.name
                ));
            }
            if let Some(f) = s.wind_factor
                && !(f.is_finite() && (0.0..=100.0).contains(&f))
            {
                return Err(format!(
                    "{}: structure wind_factor {f} (0 to 100)",
                    self.name
                ));
            }
        }
        Ok(())
    }
}

/// A load case file (`.ohllc`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoadCases {
    /// `"ohl-load-cases"` (optional).
    #[serde(default)]
    pub format: Option<String>,
    /// Format version (optional).
    #[serde(default)]
    pub version: Option<u32>,
    /// Name of the set (e.g. the code).
    #[serde(default)]
    pub name: String,
    /// The cases.
    #[serde(rename = "case", default)]
    pub cases: Vec<LoadCase>,
}

impl LoadCases {
    /// Parses and checks a file. A file up to version 6 (or without a
    /// version) gives the bodies' angles in the old convention: kept as
    /// read ([`WindDirection::OldAngle`]).
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut set: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        ohl_core::files::check_header(
            set.format.as_deref(),
            set.version,
            LOAD_CASE_FILE_FORMAT,
            LOAD_CASE_FILE_VERSION,
            "load case",
        )?;
        set.read_old_angles();
        let mut names = std::collections::BTreeSet::new();
        for c in &set.cases {
            c.validate()?;
            if !names.insert(c.name.as_str()) {
                return Err(format!("load case \"{}\" is defined twice", c.name));
            }
        }
        Ok(set)
    }

    /// Reads a file's cases without checking them (the load case form
    /// edits a file whose cases may not check yet while it is being
    /// filled in); the TOML and its header must read. [`LoadCases::parse`]
    /// checks.
    pub fn read_unchecked(text: &str) -> Result<Self, String> {
        let mut set: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        ohl_core::files::check_header(
            set.format.as_deref(),
            set.version,
            LOAD_CASE_FILE_FORMAT,
            LOAD_CASE_FILE_VERSION,
            "load case",
        )?;
        set.read_old_angles();
        Ok(set)
    }

    /// A file up to version 6 (or without a version): its cases' body
    /// angles (`[case.structure] direction = 30`) are in the old
    /// convention (0° from the right, counted towards ahead), kept as read
    /// ([`WindDirection::OldAngle`]; \\( \theta = 90° - \theta_{old} \\)).
    /// Names mean the same in both.
    fn read_old_angles(&mut self) {
        if self.version.unwrap_or(1) >= 7 {
            return;
        }
        for c in &mut self.cases {
            if let Some(WindDirection::Angle(a)) = c.on_structure.direction {
                c.on_structure.direction = Some(WindDirection::OldAngle(a));
            }
        }
    }

    /// Reads a file.
    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The version a file of these cases is written at: 5 when a broken
    /// wire gives its subconductors ([`LoadCase::uses_version_5`]), else
    /// 4 when a case
    /// uses a version-4 value ([`LoadCase::uses_version_4`]), else 3 when
    /// a case has a broken wire, else 2 when a case has a
    /// `[case.structure]` table with a value, else 1 (an older program
    /// still reads it).
    pub fn written_version(&self) -> u32 {
        written_version(&self.cases)
    }
}

/// The version a load case file holding `cases` is written at
/// ([`LoadCases::written_version`]).
pub fn written_version(cases: &[LoadCase]) -> u32 {
    if cases.iter().any(LoadCase::uses_version_8) {
        8
    } else if cases.iter().any(LoadCase::uses_version_7) {
        7
    } else if cases.iter().any(LoadCase::uses_version_6) {
        6
    } else if cases.iter().any(LoadCase::uses_version_5) {
        5
    } else if cases.iter().any(LoadCase::uses_version_4) {
        4
    } else if cases.iter().any(|c| c.broken.is_some()) {
        3
    } else if cases
        .iter()
        .any(|c| c.structure.is_some_and(|s| !s.is_empty()))
    {
        2
    } else {
        1
    }
}

/// The load at one point of a structure in a load case: a point strings
/// hang on (or a wire point a wire is fixed to), or the wind on the
/// structure itself.
#[derive(Debug, Clone, PartialEq)]
pub struct AttachmentLoad {
    /// Structure.
    pub structure: String,
    /// The point's label (empty: the wind on the structure itself).
    pub point: String,
    /// What it is, for reports (the point's label, or the wind band).
    pub label: String,
    /// The sets of the wires hanging there.
    pub sets: Vec<u32>,
    /// Sections hanging there (and jumpers, by their support clamps). Empty:
    /// strings or counterweights without a wire.
    pub sections: Vec<String>,
    /// Where, line coordinates.
    pub at: Point,
    /// The force on the structure, line axes (x east, y north, z up), N,
    /// unfactored.
    pub force: Point,
    /// In the structure's axes: transverse (to the right of the line),
    /// longitudinal (ahead), vertical (down), N, unfactored.
    pub local: [f64; 3],
    /// The same, factored by the load case.
    pub factored: [f64; 3],
    /// A broken-wire case ([`LoadCase::broken`]): the broken span
    /// (1 = the section's first) giving each component (transverse,
    /// longitudinal, vertical) — with `"every"`, the span whose break
    /// gives the largest; none: no broken wire.
    pub broken_span: Option<[usize; 3]>,
    /// The horizontal pull of the wires' **back spans** on the point,
    /// along each span, in the structure's axes (transverse, longitudinal),
    /// N, unfactored (2026-11-10): for every section held there, the
    /// part along the span (in plan, clamp to clamp) of the end pull
    /// (`ohl_line::solve::SpanShape::end_pulls`) of the span **before**
    /// the point in the section's order of points — a share of
    /// [`AttachmentLoad::local`], not a load added to it. A section
    /// starting at the point has no back span (nothing from it); a clamp
    /// held from several points of the structure (a V) shares its pull
    /// equally between them (the sum over the points is the pull); zeros
    /// from the ruling span and for a broken span. The wind across the
    /// span, the vertical load and the jumpers are not in it. What a
    /// structure load case's `back` percentage scales (OHL-Structure).
    pub pull_back: [f64; 2],
    /// The same of the spans **after** the point in each section's order
    /// (the ahead spans).
    pub pull_ahead: [f64; 2],
    /// [`AttachmentLoad::pull_back`] and [`AttachmentLoad::pull_ahead`]
    /// per wire set held at the point (2026-11-11, roadmap O22 item 7):
    /// each section's pulls under the set of its point there, with the
    /// same shares between the structure points as the sums — so the
    /// entries add up to `pull_back` and `pull_ahead`. In order of the
    /// sets; a set whose spans pull nothing has no entry. What lets a
    /// structure load case scale the pulls of some sets only at a point
    /// holding several.
    pub pulls_by_set: Vec<SetPulls>,
    /// The vertical part of each span's end pull at the point (2026-12-23),
    /// shared between the structure points of a clamp as the horizontal
    /// pulls: a share of [`AttachmentLoad::local`]'s vertical, which also
    /// holds what no span carries (strings, jumpers). A broken span has an
    /// entry of 0. What the weight span is made of ([`capacity`], Method
    /// 1): each span over its own load per metre, kept with it.
    pub span_verticals: Vec<SpanVertical>,
    /// From the point to where the load acts, in the structure's axes
    /// (right, ahead, up), m: a **post insulator**'s top, or its middle
    /// for its own weight and wind (decided 2026-11-14) — the structure
    /// analysis puts the moment of this lever at the point's joint. Zero
    /// for every other load (it acts at the point).
    pub lever: [f64; 3],
    /// A moment of its own on the point, in the structure's axes (right,
    /// ahead, up), N·m, unfactored (2026-11-14): the jumpers' moment on a
    /// post insulator's clamp where it holds them in a fixed direction
    /// (`ohl_line::jumper::JumperShape::end_moments`), at the post's base
    /// with its lever. Zero for every other load.
    pub couple: [f64; 3],
    /// The same, factored: times the largest of the load case's three
    /// factors (a moment from weight, ice and wind together; on the safe
    /// side).
    pub couple_factored: [f64; 3],
}

impl AttachmentLoad {
    /// The moment about its point of each of its force's components acting
    /// at its lever, unfactored, structure axes (right, ahead, up), N·m:
    /// of the transverse, the longitudinal and the vertical part (zero
    /// for a load at its point). With the factors of a case, the factored
    /// moment is `fT·[0] + fL·[1] + fV·[2]` plus its own moment
    /// ([`AttachmentLoad::couple`]) — what OHL-Structure takes
    /// (2026-11-14).
    pub fn moments_by_component(&self) -> [[f64; 3]; 3] {
        let r = self.lever;
        let cross = |f: [f64; 3]| {
            [
                r[1] * f[2] - r[2] * f[1],
                r[2] * f[0] - r[0] * f[2],
                r[0] * f[1] - r[1] * f[0],
            ]
        };
        [
            cross([self.local[0], 0.0, 0.0]),
            cross([0.0, self.local[1], 0.0]),
            // Vertical: down positive in `local`, up in these axes.
            cross([0.0, 0.0, -self.local[2]]),
        ]
    }
}

/// The horizontal pulls of the back and ahead spans of one wire set at a
/// structure point ([`AttachmentLoad::pulls_by_set`]): in the structure's
/// axes (transverse, longitudinal), N, unfactored.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetPulls {
    /// The wire set.
    pub set: u32,
    /// Its back spans' pull.
    pub back: [f64; 2],
    /// Its ahead spans' pull.
    pub ahead: [f64; 2],
}

/// The vertical part of one span's pull at a structure point
/// ([`AttachmentLoad::span_verticals`]).
#[derive(Debug, Clone, PartialEq)]
pub struct SpanVertical {
    /// The section.
    pub section: String,
    /// The span in it (0 = its first).
    pub span: usize,
    /// Down, N, unfactored (the whole bundle's; negative: it pulls up).
    pub vertical: f64,
    /// The vertical load per metre the span was solved with, N/m, the
    /// whole bundle's.
    pub per_metre: f64,
    /// The load case's own factor on the wind pressure of the span
    /// ([`LoadCase::spans`]; 1 without), over its local one.
    pub wind: f64,
}

/// The vertical load per metre of span `span` of `section` as the solve in
/// `w` has it, N/m, the whole bundle's: the wire's weight, the ice with the
/// span's local factor, then with the load case's own on the ice load, and
/// the case's added weight (`ohl_line::CaseSpan`). `breaks`: the section's
/// broken spans; some subconductors gone from the span take their share
/// with them, hanging in the spacers they do not
/// (`ohl_line::solve::Break::hanging`); a whole phase broken carries
/// nothing, and what hung there is what is given.
fn span_per_metre(
    section: &ohl_line::Section,
    cable: &ohl_cables::Cable,
    w: &WeatherCase,
    span: usize,
    breaks: &[Break],
) -> f64 {
    let own = section.case_span(span);
    let mut w = w.with_ice_factor(section.ice_factor(span));
    if let Some(x) = own {
        w = w.with_ice_load_factor(x.ice, cable.diameter);
    }
    let wire = w.wire_load(cable.diameter, cable.weight()).vertical.si();
    let bundle = section.bundle.max(1);
    let here = || breaks.iter().filter(|b| b.span == span);
    let gone = here()
        .map(|b| b.subconductors.unwrap_or(bundle))
        .max()
        .unwrap_or(0);
    let left = if gone >= bundle || here().any(|b| b.hanging) {
        bundle
    } else {
        bundle - gone
    };
    (wire + own.map_or(0.0, |x| x.weight)) * f64::from(left)
}

/// The entry of set `set` in `pulls` (kept in order of the sets), made
/// with no pull when it is not there.
fn set_pulls(pulls: &mut Vec<SetPulls>, set: u32) -> &mut SetPulls {
    let k = match pulls.binary_search_by_key(&set, |p| p.set) {
        Ok(k) => k,
        Err(k) => {
            pulls.insert(
                k,
                SetPulls {
                    set,
                    back: [0.0; 2],
                    ahead: [0.0; 2],
                },
            );
            k
        }
    };
    &mut pulls[k]
}

/// What a part of the load at a point comes from ([`PartLoads`]).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoadSource {
    /// A section (its id): its wires, with the strings it hangs on and the
    /// jumpers' estimated loads on its clamps.
    Section(String),
    /// A fixed post insulator's own weight and the wind on it (its label).
    Post(String),
    /// Jumpers: the strings of their support clamps, their ends where no
    /// section ends. Several: those a hinged post holds together.
    Jumpers(Vec<String>),
    /// The strings and counterweights in no solve (2026-12-27): no wire of
    /// the case is on them.
    Unheld,
}

impl LoadSource {
    /// Its name in [`AttachmentLoad::sections`] (empty: not named there).
    fn name(&self) -> std::borrow::Cow<'_, str> {
        match self {
            Self::Section(s) | Self::Post(s) => s.into(),
            Self::Jumpers(j) => match j.as_slice() {
                [one] => one.into(),
                several => several.join(", ").into(),
            },
            Self::Unheld => "".into(),
        }
    }
}

/// The loads of a case that come from one source, at the structures where
/// sections may be under different parameter sets ([`each_set`]).
#[derive(Debug, Clone, PartialEq)]
pub struct PartLoads {
    /// The span broken, as in [`BrokenLoads::span`] (none: the case's loads).
    pub span: Option<usize>,
    /// What they come from.
    pub source: LoadSource,
    /// Its share of the load at each point, factored as the case says: the
    /// shares of every source add up to the load.
    pub loads: Vec<AttachmentLoad>,
}

/// The loads of a load case.
#[derive(Debug, Clone, PartialEq)]
pub struct CaseLoads {
    /// The load case.
    pub case: LoadCase,
    /// Loads at the structures' points, by structure and point.
    pub loads: Vec<AttachmentLoad>,
    /// Sections not solved, with why (their loads are missing).
    pub failed: Vec<String>,
    /// Per structure, the sections ending at or hanging on it and the
    /// jumpers held by its strings that did not solve in this case: their
    /// forces are missing from its loads, which are therefore incomplete
    /// (the loads given are those computed, nothing is made up for the
    /// missing wires).
    pub missing: Vec<MissingWire>,
    /// The wind on the structures' own bodies in this case
    /// ([`LoadCase::structure_wind`]).
    pub structure_wind: BodyWind,
    /// A broken wire in every span (`span = "every"`, more than one span):
    /// the loads of each break on its own, in the order of the spans
    /// (empty otherwise). [`CaseLoads::loads`] is then the envelope (per
    /// component the largest by size, the components possibly from
    /// different breaks): no bound for a check combining the components (a
    /// member force is `a·T + b·L + c·V`), nor for one with an allowable
    /// value of its own upwards and downwards (the smaller of the two loads
    /// is not kept), so the finite-element, pole and allowable-loads checks
    /// take every break as its own load and keep the worst (physics
    /// reviews 2026-10-26 and 2026-12-24).
    pub broken_each: Vec<BrokenLoads>,
    /// What the case assumed, in words (version 4: the wires' wind side,
    /// the local conditions, removed and broken wires, the per-pylon
    /// sets, ice and snow on the structures; empty for a plain case).
    pub notes: Vec<String>,
    /// The structures whose case set names cases not in the library
    /// ([`unknown_case_sets`]; the same in every case): never silently
    /// absent from the checks (2026-11-14).
    pub unknown_sets: Vec<UnknownCases>,
    /// The suspension strings the wire lifts in this case (decision
    /// 2026-12-17; said in `notes`).
    pub lifted: ohl_line::solve::LiftedStrings,
    /// The jumpers whose own pull these loads lack much of (2026-12-29;
    /// said in `notes`).
    pub own_pull: own_pull::OwnPull,
    /// The sections with a broken wire so slack that their solve can have lost
    /// some of it, which is not looked at (2026-12-30; said in `notes`).
    pub broken_slack: broken_slack::BrokenSlack,
    /// Computed at calculation level 3 or 4 ([`structure_loads_at`]): the
    /// rigid and the flexible solve's loads, the points' moves, the
    /// passes. [`CaseLoads::loads`] is then per component the larger of
    /// the two. None: the rigid solve alone (calculation level 2).
    pub level: Option<FlexibleLoads>,
    /// The loads by what they come from, at the structures where several
    /// sections may be under different parameter sets ([`each_set`]); empty
    /// on a line of one set and at calculation levels 3 and 4 (there every
    /// wire of a structure moves the others).
    pub parts: Vec<PartLoads>,
}

/// A load case's loads at calculation level 3 or 4 ([`CaseLoads::level`]).
#[derive(Debug, Clone, PartialEq)]
pub struct FlexibleLoads {
    /// The calculation level (3 or 4).
    pub level: u8,
    /// The loads of the rigid solve (calculation level 2), by structure
    /// and point.
    pub rigid: Vec<AttachmentLoad>,
    /// The loads of the coupled solve (none when it failed).
    pub flexible: Vec<AttachmentLoad>,
    /// A broken wire in every span: each break's rigid loads.
    pub rigid_each: Vec<BrokenLoads>,
    /// The same, flexible (the breaks whose loop converged).
    pub flexible_each: Vec<BrokenLoads>,
    /// Each point of a flexible structure moved by the coupled solve (the
    /// largest move over the breaks).
    pub moves: Vec<PointMove>,
    /// The structures taken rigid, with why.
    pub rigid_structures: Vec<(String, String)>,
    /// The most passes of the case's coupled solves.
    pub passes: usize,
    /// Their time.
    pub elapsed: std::time::Duration,
    /// Why the coupled solve failed (one of a case's solves): its loads
    /// are then the rigid solve's there.
    pub failed: Option<String>,
    /// Level 4: the structures whose full solve failed in this case
    /// (structure, why) — taken linear (level 3) there, their usage in it
    /// reported failing (decided 2026-11-15).
    pub full_failed: Vec<(String, String)>,
}

/// A point of a flexible structure moved by a coupled solve
/// ([`FlexibleLoads::moves`]).
#[derive(Debug, Clone, PartialEq)]
pub struct PointMove {
    /// The structure.
    pub structure: String,
    /// The point's label.
    pub point: String,
    /// Its move from the structure as strung, in the structure's axes
    /// (right of the line, ahead, up), m.
    pub local: [f64; 3],
}

impl FlexibleLoads {
    /// Nothing solved at calculation level `level`.
    pub(crate) fn none(level: u8) -> Self {
        Self {
            level,
            rigid: Vec::new(),
            flexible: Vec::new(),
            rigid_each: Vec::new(),
            flexible_each: Vec::new(),
            moves: Vec::new(),
            rigid_structures: Vec::new(),
            passes: 0,
            elapsed: Default::default(),
            failed: None,
            full_failed: Vec::new(),
        }
    }

    /// The largest move of a point of structure `structure`, m (none: it
    /// was rigid or did not move).
    pub fn largest_move(&self, structure: &str) -> Option<&PointMove> {
        self.moves
            .iter()
            .filter(|m| m.structure == structure)
            .max_by(|a, b| norm(a.local).total_cmp(&norm(b.local)))
    }

    /// The largest change of a factored load component at structure
    /// `structure` from rigid to flexible: (point, component 0–2 —
    /// transverse, longitudinal, vertical —, rigid, flexible, N); none
    /// without both solves there.
    /// With a broken wire in every span, over every break.
    pub fn largest_change(&self, structure: &str) -> Option<(String, usize, f64, f64)> {
        let mut best: Option<(String, usize, f64, f64)> = None;
        let mut pairs: Vec<(&[AttachmentLoad], &[AttachmentLoad])> =
            vec![(&self.rigid, &self.flexible)];
        for f in &self.flexible_each {
            if let Some(r) = self.rigid_each.iter().find(|r| r.span == f.span) {
                pairs.push((&r.loads, &f.loads));
            }
        }
        for (rigid, flexible) in pairs {
            for r in rigid.iter().filter(|l| l.structure == structure) {
                let Some(f) = flexible
                    .iter()
                    .find(|l| l.structure == structure && l.point == r.point)
                else {
                    continue;
                };
                for k in 0..3 {
                    let d = (f.factored[k] - r.factored[k]).abs();
                    if best.as_ref().is_none_or(|b| d > (b.3 - b.2).abs()) {
                        best = Some((r.point.clone(), k, r.factored[k], f.factored[k]));
                    }
                }
            }
        }
        best
    }
}

/// One load set of a case the structures' checks take on its own
/// ([`CaseLoads::check_variants`]).
#[derive(Debug, Clone, PartialEq)]
pub struct CheckVariant<'a> {
    /// In words (`span 3 broken`, `rigid`, `level 3`, …; empty: the case
    /// itself).
    pub words: String,
    /// The broken span (1 = the section's first), with a broken wire in
    /// every span.
    pub span: Option<usize>,
    /// The calculation level solved at (none: the case's only solve).
    pub level: Option<u8>,
    /// Its loads at points.
    pub loads: &'a [AttachmentLoad],
}

/// The loads of one break of a broken wire in every span
/// ([`CaseLoads::broken_each`]).
#[derive(Debug, Clone, PartialEq)]
pub struct BrokenLoads {
    /// The span broken (1 = the section's first).
    pub span: usize,
    /// The loads at the structures' points with that span broken, by
    /// structure and point (factored as the case says).
    pub loads: Vec<AttachmentLoad>,
}

impl CaseLoads {
    /// The wind on the body of structure `s` in this case: the case's
    /// ([`CaseLoads::structure_wind`]), with [`LoadCase::use_local`] the
    /// pressure times the structure's local `wind_static` — the one rule
    /// of [`LoadCase::structure_wind_at`], applied once (decided
    /// 2026-11-03: a check's "Use local conditions" switch sets
    /// `use_local` on its cases, nothing else scales the wind).
    pub fn structure_wind_at(&self, s: Option<&ohl_line::Structure>) -> BodyWind {
        let mut body = self.structure_wind;
        if self.case.use_local
            && let Some(f) = s.and_then(|s| s.local.wind_static)
        {
            body.pressure *= f;
        }
        body
    }

    /// The load sets the structures' finite-element and pole checks take
    /// each on its own, keeping the worst (the envelope of the components
    /// is not an upper bound of a member force): the case's loads; with
    /// a broken wire in every span, each break's (`span <k> broken`); at
    /// calculation level 3 the rigid and the flexible solve's (`rigid`,
    /// `level 3`; decided 2026-11-15: never below rigid), each break's of
    /// each. Per set its words (empty: the case itself), the broken span
    /// (1 = first) and the level, and its loads at points.
    pub fn check_variants(&self) -> Vec<CheckVariant<'_>> {
        fn broken(each: &[BrokenLoads], level: Option<u8>) -> Vec<CheckVariant<'_>> {
            each.iter()
                .map(|b| CheckVariant {
                    words: match level {
                        Some(n @ (3 | 4)) => format!("span {} broken, level {n}", b.span),
                        Some(_) => format!("span {} broken, rigid", b.span),
                        None => format!("span {} broken", b.span),
                    },
                    span: Some(b.span),
                    level,
                    loads: &b.loads,
                })
                .collect()
        }
        if let Some(l) = &self.level {
            let mut out = Vec::new();
            if l.rigid_each.is_empty() {
                out.push(CheckVariant {
                    words: "rigid".into(),
                    span: None,
                    level: Some(2),
                    loads: &l.rigid,
                });
            } else {
                out.extend(broken(&l.rigid_each, Some(2)));
            }
            if l.flexible_each.is_empty() {
                if !l.flexible.is_empty() {
                    out.push(CheckVariant {
                        words: format!("level {}", l.level),
                        span: None,
                        level: Some(l.level),
                        loads: &l.flexible,
                    });
                }
            } else {
                out.extend(broken(&l.flexible_each, Some(l.level)));
            }
            return out;
        }
        if self.broken_each.is_empty() {
            return vec![CheckVariant {
                words: String::new(),
                span: None,
                level: None,
                loads: &self.loads,
            }];
        }
        broken(&self.broken_each, None)
    }

    /// This case as the structures' finite-element and pole checks take
    /// it ([`CaseLoads::check_variants`]): itself, or one case per set —
    /// with a broken wire in every span one per break, named `<case>
    /// (span <k> broken)`, its broken wire that one span; at calculation
    /// level 3 the rigid and the flexible solve, `<case> (rigid)` and
    /// `<case> (level 3)` (each break's: `<case> (span <k> broken,
    /// level 3)`) — its loads those of the set (the structure wind's
    /// loads, at no point, kept in each).
    pub fn each_break(&self) -> Vec<CaseLoads> {
        let variants = self.check_variants();
        if variants.len() == 1 && variants[0].words.is_empty() {
            return vec![self.clone()];
        }
        variants
            .into_iter()
            .map(|v| {
                let mut case = self.case.clone();
                case.name = format!("{} ({})", self.case.name, v.words);
                if let Some(span) = v.span {
                    let wires = case
                        .broken_wires()
                        .cloned()
                        .map(|mut w| {
                            if w.span == BrokenSpan::Every {
                                w.span = BrokenSpan::One(span);
                            }
                            w
                        })
                        .collect();
                    case.set_broken(wires);
                }
                let mut loads = v.loads.to_vec();
                loads.extend(self.loads.iter().filter(|l| l.point.is_empty()).cloned());
                CaseLoads {
                    case,
                    loads,
                    broken_each: Vec::new(),
                    level: None,
                    parts: Vec::new(),
                    notes: match v.level {
                        Some(n) => {
                            let mut notes = self.notes.clone();
                            notes.push(format!(
                                "calculation level {n}: the loads of the {} solve (the line's \
                                 check keeps the worse of rigid and flexible)",
                                if n == 2 { "rigid" } else { "coupled" }
                            ));
                            notes
                        }
                        None => self.notes.clone(),
                    },
                    ..self.clone()
                }
            })
            .collect()
    }

    /// The calculation level each case of [`CaseLoads::each_break`] was
    /// solved at (2: rigid), in its order.
    pub fn each_level(&self) -> Vec<u8> {
        let variants = self.check_variants();
        if variants.len() == 1 && variants[0].words.is_empty() {
            return vec![2];
        }
        variants.iter().map(|v| v.level.unwrap_or(2)).collect()
    }

    /// The wires missing from the loads of structure `structure`.
    pub fn missing_at<'a>(&'a self, structure: &'a str) -> impl Iterator<Item = &'a MissingWire> {
        self.missing
            .iter()
            .filter(move |m| m.structure == structure)
    }

    /// Whether the loads of structure `structure` miss a wire's forces.
    pub fn is_incomplete(&self, structure: &str) -> bool {
        self.missing_at(structure).next().is_some()
    }
}

/// What kind of wire a [`MissingWire`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireKind {
    /// A section (its spans between its structures).
    Section,
    /// A jumper held by a structure's strings.
    Jumper,
}

impl WireKind {
    /// In words.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Section => "section",
            Self::Jumper => "jumper",
        }
    }
}

/// A section or jumper that did not solve in a load case, at one
/// structure it ends at, hangs on or is held by: the structure's loads in
/// that case lack its forces.
#[derive(Debug, Clone, PartialEq)]
pub struct MissingWire {
    /// The structure.
    pub structure: String,
    /// Section or jumper.
    pub kind: WireKind,
    /// Its id.
    pub id: String,
    /// Why it did not solve.
    pub reason: String,
}

impl MissingWire {
    /// `section S12 not solved (reason)`.
    pub fn describe(&self) -> String {
        format!(
            "{} {} not solved ({})",
            self.kind.as_str(),
            self.id,
            self.reason
        )
    }

    /// `S12 not solved` (a jumper: `jumper J1 not solved`).
    pub fn short(&self) -> String {
        match self.kind {
            WireKind::Section => format!("{} not solved", self.id),
            WireKind::Jumper => format!("jumper {} not solved", self.id),
        }
    }
}

/// The structures a section of `line` ends at or hangs on, each once, in
/// its order.
pub fn section_structures(line: &Line, section: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(s) = line.sections.iter().find(|s| s.id == section) {
        for p in &s.points {
            if !out.contains(&p.structure) {
                out.push(p.structure.clone());
            }
        }
    }
    out
}

/// The structures whose strings hold jumper `jumper` of `line` (its
/// support clamps), each once.
pub fn jumper_structures(line: &Line, jumper: &str) -> Vec<String> {
    (line.jumpers.iter().find(|j| j.id == jumper)).map_or_else(Vec::new, holding_structures)
}

/// [`jumper_structures`] of the jumper itself.
fn holding_structures(j: &ohl_line::Jumper) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in j.supports() {
        let s = c
            .structure
            .clone()
            .or_else(|| j.from.structure().map(str::to_owned))
            .or_else(|| j.to.structure().map(str::to_owned));
        if let Some(s) = s
            && !out.contains(&s)
        {
            out.push(s);
        }
    }
    out
}

/// The missing wires of a section or jumper `id` of `line` that did not
/// solve, one per structure it ends at, hangs on or is held by.
pub fn missing_wires(line: &Line, kind: WireKind, id: &str, reason: &str) -> Vec<MissingWire> {
    let structures = match kind {
        WireKind::Section => section_structures(line, id),
        WireKind::Jumper => jumper_structures(line, id),
    };
    structures
        .into_iter()
        .map(|structure| MissingWire {
            structure,
            kind,
            id: id.to_owned(),
            reason: reason.to_owned(),
        })
        .collect()
}

/// What is said of a structure that takes no load case (its structure
/// groups tick none), wherever loads and checks are
/// listed per structure.
pub const TAKES_NO_LOAD_CASE: &str = "takes no load case";

/// The default exit clauses of one section solve.
pub fn default_budget() -> Budget {
    ohl_wirefe::default_fe_budget()
}

// The structure's axes: (right of the line, ahead) in line axes (the
// line's one rule).
use ohl_line::links::axes;
use ohl_line::solve::Break;

/// Solves every section of `line` (structure types resolved) in each load
/// case and gives the loads on the structures. A case with a broken wire
/// ([`LoadCase::broken`]) solves that section with the wire of its span
/// gone (`ohl_line::solve::solve_line_broken`), with `"every"` once per
/// span, the largest of each component kept
/// ([`AttachmentLoad::broken_span`] says which span gave it) and each
/// break's loads on their own ([`CaseLoads::broken_each`]); a section
/// or span not in the line fails the case as a whole. `weather`: the weather
/// cases the load cases name (also those of the line's creep-stretch
/// criteria). A section that does not solve is listed in `failed`; a load
/// case naming an unknown weather case fails as a whole.
///
/// Version 4 (2026-11-03): several broken wires are broken together, in
/// one solve per section (`ohl_line::solve::solve_line_broken_spans`;
/// with `"every"` in one of them, once per span of that section, the
/// others broken in each); removed conductors ([`LoadCase::removed`]) are
/// left out of the solve, with the jumpers and spacers on them; the
/// wires' wind comes from [`LoadCase::wind_from`] when given; with
/// [`LoadCase::use_local`] the wires are solved with the structures'
/// local conditions for strength (`ohl_line::local::localized`). Each
/// structure takes only the cases of its groups
/// (`ohl_line::Line::case_sets`, 2026-11-15; in no group: every case): the
/// loads of a structure not taking a case are left out of that case, and
/// a structure taking no load case at all (its groups tick none) has none
/// in any — said in every case's notes
/// ([`TAKES_NO_LOAD_CASE`]). Each load at a point carries the horizontal
/// pull of its back and ahead spans ([`AttachmentLoad::pull_back`],
/// [`AttachmentLoad::pull_ahead`]; an output only, 2026-11-10). A case with ice on the
/// structures and no density fails as a whole. What was assumed is in
/// [`CaseLoads::notes`].
///
/// Expected cost: one finite-element solve per section and load case
/// (~1 ms for 10 spans), one more per section with a broken wire;
/// `budget` applies to each solve.
pub fn structure_loads(
    line: &Line,
    library: &ohl_cables::Library,
    weather: &[WeatherCase],
    cases: &[LoadCase],
    budget: &Budget,
) -> Result<Vec<CaseLoads>, String> {
    let known: Vec<String> = cases.iter().map(|c| c.name.clone()).collect();
    structure_loads_each(line, library, weather, cases, &known, budget)
        .into_iter()
        .collect()
}

/// The cases with each set of wind directions ([`LoadCase::wind_directions`],
/// version 7) as one case per direction, in the set's order: named `<case>
/// (wind from θ°)`, its [`LoadCase::wind_direction`] that one,
/// [`LoadCase::of_set`] the set case's name. The other cases as they are.
/// The checks then take each direction as its own case and keep the worst,
/// naming it (as a broken wire in every span).
pub fn expand_directions(cases: &[LoadCase]) -> Vec<LoadCase> {
    let mut out = Vec::with_capacity(cases.len());
    for c in cases {
        if c.wind_directions.is_empty() {
            out.push(c.clone());
            continue;
        }
        for d in &c.wind_directions {
            let mut one = c.clone();
            one.name = format!("{} (wind {})", c.name, d.words());
            one.wind_direction = Some(*d);
            one.wind_directions = Vec::new();
            one.of_set = Some(c.name.clone());
            out.push(one);
        }
    }
    out
}

/// The cases as the checks solve them ([`expand_directions`], then the
/// ways of a mirrored case with span rules ([`spans::expand_mirrors`],
/// 2026-11-29), then the
/// readings of some subconductors broken, 2026-11-25): a case whose broken
/// wires break some subconductors of a bundle, not all
/// ([`BrokenWire::is_partial`] in `line`), as two cases — `<case> (broken
/// subconductors gone)` ([`LoadCase::hanging`] false: the larger unbalance
/// on the structures) and `<case> (broken subconductors hanging)` (true:
/// the larger tension of the wires left and the larger vertical loads) —
/// [`LoadCase::of_set`] the case's set name. The checks take each as its
/// own case and keep the worst, naming it (as a set of wind directions).
/// Expected cost: such a case solved twice.
pub fn expand_cases(cases: &[LoadCase], line: &Line) -> Vec<LoadCase> {
    let mut out = Vec::new();
    for c in spans::expand_mirrors(expand_directions(cases)) {
        if c.hanging.is_some() || !c.broken_wires().any(|b| b.is_partial(line)) {
            out.push(c);
            continue;
        }
        for (hanging, words) in [(false, "gone"), (true, "hanging")] {
            let mut one = c.clone();
            one.name = format!("{} (broken subconductors {words})", c.name);
            one.of_set = Some(c.set_name().to_owned());
            one.hanging = Some(hanging);
            out.push(one);
        }
    }
    out
}

/// [`structure_loads`], each case on its own (2026-11-14): a case that
/// does not compute (a weather case, section or span it names not there,
/// ice on the structures without a density…) fails only itself, the
/// others are computed as usual. `known`: the names of every case of the
/// line's load case library — the case sets of the structures are
/// checked against it ([`unknown_case_sets`], [`CaseLoads::unknown_sets`]),
/// so that a run of some cases only does not call the others missing.
/// Same cost as [`structure_loads`].
pub fn structure_loads_each(
    line: &Line,
    library: &ohl_cables::Library,
    weather: &[WeatherCase],
    cases: &[LoadCase],
    known: &[String],
    budget: &Budget,
) -> Vec<Result<CaseLoads, String>> {
    structure_loads_at(line, library, weather, cases, known, budget, None)
}

/// [`structure_loads_each`] at a calculation level: `level` none, the
/// rigid solve (calculation level 2); given (its structures set up by
/// [`prepare_structure_loads`] for these cases), **calculation level 3**
/// (plan of 2026-11-15, phase 4; in active development): each case's
/// line solved by the interface loop with the structures' linear
/// stiffness and their own wind and ice of the case
/// ([`ohl_line::solve::flexible`]; a broken wire as a whole-line solve,
/// with `"every"` one coupled solve per span), at unfactored loads, the
/// case's factors on the resulting forces. **Never below rigid** (decided
/// 2026-11-15): each load at a point is, per component, the larger of the
/// rigid and the flexible solve's ([`CaseLoads::loads`]); both solves
/// are kept ([`CaseLoads::level`]) and the structures' checks take each
/// on its own and keep the worse ([`CaseLoads::check_variants`]). A case
/// whose loop does not converge keeps the rigid loads, said.
///
/// Expected cost: the rigid solves, plus per case 2–5 line solves
/// (measured: theory, Structure flexibility).
pub fn structure_loads_at(
    line: &Line,
    library: &ohl_cables::Library,
    weather: &[WeatherCase],
    cases: &[LoadCase],
    known: &[String],
    budget: &Budget,
    level: Option<&LoadsSetup>,
) -> Vec<Result<CaseLoads, String>> {
    // C3's question 24: each section's and jumper's wire as its route's
    // library set reads it (the line itself without routes' own wires).
    let read = line.reading_wires();
    let line = &*read;
    // A set of wind directions: one case per direction; some
    // subconductors broken: one case per reading.
    let cases = &expand_cases(cases, line);
    // The structures as drawn, rigid (decided 2026-11-15: loads never below
    // rigid): a reference state in use set aside, said.
    let mut line = line.as_drawn(reference::LOADS_AS_DRAWN).into_owned();
    line.set_weather_cases(weather);
    let has_local = ohl_line::local::has_local(&line);
    let local = (has_local && cases.iter().any(|c| c.use_local))
        .then(|| ohl_line::local::localized(&line, ohl_line::local::Purpose::Strength));
    // Which cases each structure takes: resolved once (its groups).
    let sets = line.case_sets();
    let unknown = unknown_case_sets(&line, known);
    let mut set_notes = load_case_set_notes(&line, known);
    // The reference case of the structures: not used here, said.
    set_notes.extend(line.reference_note());
    // The jumpers' own pull on their clamps with a bending stiffness only
    // estimated (k · EI_max, conservative for the swing, not for the
    // pull): said with every case (2026-11-08).
    // (Of the jumpers on routes that take it.)
    if let Some(pull) = jumper_sets::with_loads(&line, ohl_line::JumperLoads::Pull) {
        let estimated: Vec<&str> = pull
            .jumpers
            .iter()
            .filter(|j| j.bending_stiffness.is_none() && j.tension.is_none())
            .map(|j| j.id.as_str())
            .collect();
        if !estimated.is_empty() {
            let mut first: Vec<&str> = estimated.iter().copied().take(10).collect();
            if estimated.len() > 10 {
                first.push("…");
            }
            set_notes.push(format!(
                "NOT ON THE SAFE SIDE: the jumpers' pull on their clamps with an estimated \
                 bending stiffness (its reduction factor: the low end, for the swing; the pull \
                 can be larger with a stiffer jumper) — give bending_stiffness: {}",
                first.join(", ")
            ));
        }
    }
    // What the estimate of the jumpers' loads leaves out; a jumper held from
    // a point of no structure (2026-12-28).
    set_notes.extend(jumper_notes::estimate_note(&line, &|_| true));
    set_notes.extend(jumper_notes::on_jumper_note(&line));
    set_notes.extend(jumper_notes::fixed_point_note(&line));
    // A jumper through a post's clamp: free to turn (2026-12-26).
    set_notes.extend(ohl_line::post::turning_clamp_note(&line));
    // Posts that give way at their top (2026-12-28).
    set_notes.extend(ohl_line::post::deflection::notes(&line, true));
    // Strings, counterweights and hinged posts on no wire (2026-12-27).
    set_notes.extend(unheld::notes(&line));
    set_notes.extend(ohl_line::post::jumper_held_hinged_notes(&line));
    set_notes.extend(ohl_line::post::pivoting_notes(&line));
    // Where sections may be under different parameter sets, the loads kept
    // by what they come from too (2026-12-25; a line of one set: nothing).
    let apart = match level {
        // (With posts that give way the larger of two solves is kept, which
        // is no sum of parts.)
        None if !ohl_line::post::deflection::any(&line) => each_set::structures(&line),
        _ => Default::default(),
    };
    let apart = (!apart.is_empty()).then_some(&apart);
    let one = |case: &LoadCase| -> Result<CaseLoads, String> {
        let w = weather
            .iter()
            .find(|w| w.name == case.weather)
            .ok_or_else(|| {
                format!(
                    "load case {}: no weather case \"{}\"",
                    case.name, case.weather
                )
            })?;
        let fail = |e: String| format!("load case {}: {e}", case.name);
        let mut notes = set_notes.clone();
        if let Some(side) = case.wind_from {
            if w.wind_pressure.si() > 0.0 {
                // The directions actually taken (decided 2026-11-15: never
                // a side alone when the wind is at an angle): the wires'
                // in this case, and the weather case's own.
                let direction = |w: &WeatherCase| {
                    w.oblique()
                        .unwrap_or(WindDirection::of_side(w.wind_from))
                        .words()
                };
                let used = direction(&case.wire_weather(w));
                if case.wind_direction.is_some() {
                    notes.push(format!(
                        "wind_from = \"{}\" has no effect: the case's wind_direction gives the \
                         wind on the wires, {used}",
                        side.as_str()
                    ));
                } else {
                    notes.push(format!(
                        "the wind on the wires {used} (the load case's wind_from = \"{}\"; \
                         weather case \"{}\": {})",
                        side.as_str(),
                        w.name,
                        direction(w)
                    ));
                }
            } else {
                notes.push(format!(
                    "wind_from = \"{}\" has no effect: weather case \"{}\" has no wind",
                    side.as_str(),
                    w.name
                ));
            }
        }
        if let Some(d) = case.wire_weather(w).oblique() {
            notes.push(format!(
                "the wind {} (one direction, relative to the line at each place): not the \
                 across envelope — a wind across the line is not checked by this case",
                d.words()
            ));
        }
        let wires_weather = case.wire_weather(w);
        let base = match (&local, case.use_local) {
            (Some(l), true) => {
                notes.push(
                    "local conditions: the wires solved with each span's local wind and ice \
                     for strength (from its structures' wind_static and wire_ice), the \
                     structure bodies' wind times each structure's wind_static"
                        .into(),
                );
                l
            }
            (None, true) => {
                notes.push(
                    "local conditions: no structure gives any, the weather case as written".into(),
                );
                &line
            }
            _ => &line,
        };
        // Removed conductors: their sections (and the jumpers and spacers
        // on them) out of the solve.
        for r in &case.removed {
            r.check(base).map_err(fail)?;
        }
        let removed_line;
        let solving = if case.removed.is_empty() {
            base
        } else {
            removed_line = without_removed(base, &case.removed, &mut notes);
            &removed_line
        };
        // Ice on the structures: refused without a density (at compute
        // time: the weather case may give it).
        let mut local_ice: Vec<String> = Vec::new();
        for s in &solving.structures {
            if sets.takes(&s.id, case.set_name())
                && let Some(ice) = case.structure_ice_at(w, Some(s)).map_err(fail)?
                && case.takes_local_ice(w)
            {
                local_ice.push(format!("{} {:.0} mm", s.id, ice.thickness * 1000.0));
            }
        }
        if !local_ice.is_empty() {
            notes.push(format!(
                "local ice on the structures (the case takes the local conditions, weather case \
                 \"{}\" has ice, the case gives no ice of its own): {}",
                w.name,
                local_ice.join(", ")
            ));
        }
        // The post insulators' own ice where it is left out (2026-12-26).
        if wires_weather.has_ice() {
            notes.extend(ohl_line::insulator_ice::not_counted_notes(solving, |id| {
                sets.takes(id, case.set_name())
            }));
        }
        // The broken wires: those of one span, all together; one with
        // "every", once per span of its section.
        let mut fixed: Vec<(String, Vec<Break>)> = Vec::new();
        let mut every: Option<(String, Vec<Break>)> = None;
        for b in case.broken_wires() {
            let breaks = b.breaks(&b.spans(solving).map_err(fail)?, case.hanging == Some(true));
            match b.span {
                BrokenSpan::Every => every = Some((b.section.clone(), breaks)),
                BrokenSpan::One(_) => match fixed.iter_mut().find(|f| f.0 == b.section) {
                    Some(f) => f.1.extend(breaks),
                    None => fixed.push((b.section.clone(), breaks)),
                },
            }
            notes.push(format!("broken wire: {}", b.describe()));
            // Some subconductors only (roadmap O22 item 7): what is
            // solved and what is not checked.
            notes.extend(b.partial_note(solving, case.hanging));
        }
        if case.broken_wires().count() > 1 {
            notes.push(
                "the wires listed broken together (one solve per section), the static state \
                 after the breaks"
                    .into(),
            );
        }
        // The spans' own weather relative to each structure (2026-11-29):
        // what was assumed, how many line solves.
        if !case.spans.is_empty() {
            let facts = spans::Facts::of(solving, Some(library));
            let solves = spans::groups(solving, &facts, level.is_some()).len();
            let breaks = every.as_ref().map_or(1, |e| e.1.len());
            notes.extend(spans::notes(
                case,
                solves * breaks,
                level.map(|l| l.level().number()),
            ));
            notes.extend(spans::unreached_note(solving, &facts, case, |id| {
                sets.takes(id, case.set_name())
            }));
            if w.ice_thickness.si() == 0.0
                && w.ice_load.is_none()
                && case.spans.iter().any(|r| r.ice != 1.0)
            {
                notes.push(format!(
                    "the rules' ice factors have no effect: weather case \"{}\" has no ice",
                    w.name
                ));
            }
            if w.wind_pressure.si() == 0.0 && case.spans.iter().any(|r| r.wind != 1.0) {
                notes.push(format!(
                    "the rules' wind factors have no effect: weather case \"{}\" has no wind",
                    w.name
                ));
            }
        }
        // The span named for each component (the first one broken, or the
        // span of "every").
        let first = fixed.first().and_then(|f| f.1.first().map(|b| b.span));
        let mut each = Vec::new();
        // Calculation level 3 or 4: the structures for this case (their
        // own wind and ice of the case in their deflection; level 4 their
        // full models).
        let flexible = level.map(|l| l.structures_for(&case.name));
        let mut acc = flexible.as_ref().map(|_| LevelAcc::default());
        let mut lifted = ohl_line::solve::LiftedStrings::default();
        // The posts whose own ice relieves their bases (2026-12-26).
        let mut relieved = post_ice::Relieved::default();
        // The jumpers whose own pull is missing (2026-12-29).
        let mut own_pull = own_pull::OwnPull::default();
        // The slack sections with a broken wire (2026-12-30).
        let mut broken_slack = broken_slack::BrokenSlack::default();
        let mut turned = post_deflection::Turned::default();
        let mut parts: Vec<PartLoads> = Vec::new();
        let (mut loads, failed, mut missing) = match &every {
            None => {
                let mut out = case_loads_spans(
                    solving,
                    library,
                    &wires_weather,
                    case,
                    &fixed,
                    first,
                    budget,
                    flexible.as_ref(),
                    apart,
                );
                lifted.merge(&out.lifted);
                relieved.merge(std::mem::take(&mut out.relieved));
                own_pull.merge(&out.own_pull);
                broken_slack.merge(&out.broken_slack);
                turned.merge(std::mem::take(&mut out.turned));
                let (at, failed, missing, by_source) = larger_of(out, &line, acc.as_mut(), None);
                parts = by_source;
                (at.into_values().collect::<Vec<_>>(), failed, missing)
            }
            Some((section, broken)) => {
                // A solve per span broken; the worst of each component kept
                // (the envelope), and each break on its own when there are
                // several.
                let mut worst: BTreeMap<(String, String), AttachmentLoad> = BTreeMap::new();
                let (mut failed, mut missing) = (Vec::new(), Vec::new());
                for &one in broken {
                    let k = one.span;
                    let mut all = fixed.clone();
                    all.push((section.clone(), vec![one]));
                    let mut out = case_loads_spans(
                        solving,
                        library,
                        &wires_weather,
                        case,
                        &all,
                        Some(k),
                        budget,
                        flexible.as_ref(),
                        apart,
                    );
                    lifted.merge(&out.lifted);
                    relieved.merge(std::mem::take(&mut out.relieved));
                    own_pull.merge(&out.own_pull);
                    broken_slack.merge(&out.broken_slack);
                    turned.merge(std::mem::take(&mut out.turned));
                    let span = (broken.len() > 1).then_some(k + 1);
                    let (at, f, m, by_source) = larger_of(out, &line, acc.as_mut(), span);
                    parts.extend(by_source.into_iter().map(|p| PartLoads { span, ..p }));
                    if broken.len() > 1 {
                        each.push(BrokenLoads {
                            span: k + 1,
                            loads: at.values().cloned().collect(),
                        });
                    }
                    for x in f {
                        if !failed.contains(&x) {
                            failed.push(x);
                        }
                    }
                    for x in m {
                        if !missing.contains(&x) {
                            missing.push(x);
                        }
                    }
                    for (key, l) in at {
                        match worst.get_mut(&key) {
                            Some(e) => envelope(e, &l, &line),
                            None => {
                                worst.insert(key, l);
                            }
                        }
                    }
                }
                (worst.into_values().collect(), failed, missing)
            }
        };
        let level_loads = match (level, acc) {
            (Some(l), Some(acc)) => {
                let (at, notes_of) = acc.finish(l, &case.name);
                notes.extend(notes_of);
                Some(at)
            }
            _ => None,
        };
        // The structure groups: a structure not taking the case has no
        // loads in it.
        if sets.has_groups() {
            let takes = |s: &str| sets.takes(s, case.set_name());
            let mut out_of: Vec<&str> = loads
                .iter()
                .map(|l: &AttachmentLoad| l.structure.as_str())
                .chain(missing.iter().map(|m| m.structure.as_str()))
                .filter(|s| {
                    !takes(s)
                        && !sets.takes_none(s)
                        && !unknown.iter().any(|u| u.none_known && u.structure == *s)
                })
                .collect();
            out_of.sort_unstable();
            out_of.dedup();
            if !out_of.is_empty() {
                notes.push(format!(
                    "not taken by the groups of {} structure(s): {}",
                    out_of.len(),
                    out_of.join(", ")
                ));
            }
            loads.retain(|l| takes(&l.structure));
            lifted.retain(takes);
            relieved.retain(takes);
            own_pull.retain(takes);
            broken_slack.retain(takes);
            turned.retain(takes);
            missing.retain(|m| takes(&m.structure));
            for b in &mut each {
                b.loads.retain(|l| takes(&l.structure));
            }
        }
        notes.extend(relieved.note());
        notes.extend(broken_slack.note());
        notes.extend(turned.note());
        // Structures taking no load case at all: said with every case.
        let none = sets.without_load_cases();
        if !none.is_empty() {
            notes.push(format!(
                "{TAKES_NO_LOAD_CASE} ({} structure(s): no loads computed, no check made): {}",
                none.len(),
                none.join(", ")
            ));
        }
        if case.ices_or_snows(w) {
            notes.push(
                "ice and snow on the structures: on the members of the types' models (the \
                 finite-element check), the shafts of the poles (ice), and listed per structure \
                 (Compute structure loads); not in the allowable loads at the attachments"
                    .into(),
            );
        }
        let body = case.structure_wind(w);
        if case.on_structure.direction.is_some() && body.factored() > 0.0 {
            if w.wind_pressure.si() > 0.0 {
                notes.push(format!(
                    "the wind on the structure bodies {} (the wires' from the {})",
                    body.direction.words(),
                    case.wind_from.unwrap_or(w.wind_from).as_str()
                ));
            } else {
                // The body wind only (e.g. a wind along the line, 2026-11-15):
                // the wires take none — said, with what that leaves out.
                notes.push(format!(
                    "the wind on the structure bodies {}; the wires, strings and jumpers take no \
                     wind (weather case \"{}\" has none){}",
                    body.direction.words(),
                    w.name,
                    if body.has_longitudinal() {
                        " — a wind along the line on the wires is not modelled: exact on a \
                         straight line, NOT ON THE SAFE SIDE at a line angle (the spans' share \
                         of it, the strings' and jumpers' wind along the line left out, so \
                         the load along the line can be larger; not modelled yet: keep a \
                         margin at line angles)"
                    } else {
                        ""
                    }
                ));
            }
        }
        let mut out = CaseLoads {
            case: case.clone(),
            loads,
            failed,
            missing,
            structure_wind: body,
            broken_each: each,
            notes,
            unknown_sets: unknown.clone(),
            lifted,
            own_pull,
            broken_slack,
            level: level_loads,
            parts,
        };
        // A structure not taking the case: none of its loads in the
        // level's sets either.
        if sets.has_groups()
            && let Some(l) = out.level.as_mut()
        {
            let takes = |s: &str| sets.takes(s, case.set_name());
            l.rigid.retain(|x| takes(&x.structure));
            l.flexible.retain(|x| takes(&x.structure));
            for b in l.rigid_each.iter_mut().chain(l.flexible_each.iter_mut()) {
                b.loads.retain(|x| takes(&x.structure));
            }
        }
        Ok(out)
    };
    let mut out: Vec<Result<CaseLoads, String>> = cases.iter().map(one).collect();
    note_lifted(&mut out);
    own_pull::say(&line, out.iter_mut().flatten());
    out
}

/// The suspension strings the wire lifts (decision 2026-12-17), said once
/// for the run, in the notes of the first case with one; the others name
/// that case.
fn note_lifted(cases: &mut [Result<CaseLoads, String>]) {
    let mut run = ohl_line::solve::LiftedStrings::default();
    for c in cases.iter().flatten() {
        run.merge(&c.lifted);
    }
    let mut notes = run.notes();
    let mut first: Option<String> = None;
    for c in cases.iter_mut().flatten().filter(|c| !c.lifted.is_empty()) {
        match &first {
            None => {
                c.notes.append(&mut notes);
                first = Some(c.case.name.clone());
            }
            Some(first) => c.notes.push(format!(
                "the wire lifts {} suspension string(s) in this case: NOT ON THE SAFE SIDE, see \
                 the note of case \"{first}\"",
                c.lifted.len()
            )),
        }
    }
}

/// `cases` as a check with **Use local conditions** ticked takes them:
/// each with [`LoadCase::use_local`] (decided 2026-11-03: the switch and a
/// case's `use_local` mean the same — this case takes the structures'
/// local conditions; [`structure_loads`] then solves the wires on the
/// localized line and every body wind takes `wind_static` once, through
/// [`LoadCase::structure_wind_at`]). Unticked: the cases as written (a
/// case's own `use_local` kept).
pub fn with_local(cases: Vec<LoadCase>, ticked: bool) -> Vec<LoadCase> {
    if !ticked {
        return cases;
    }
    cases
        .into_iter()
        .map(|c| LoadCase {
            use_local: true,
            ..c
        })
        .collect()
}

/// A structure whose case set (its own, else its type's) names load cases
/// that are not in the line's load case library (renamed or deleted
/// there since): it is not checked in them (2026-11-14, never silently
/// absent).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownCases {
    /// The structure.
    pub structure: String,
    /// The names of its set not in the library, in the set's order.
    pub names: Vec<String>,
    /// No name of its set is in the library: it takes no case at all, has
    /// no loads and no check — listed as not checked.
    pub none_known: bool,
}

impl UnknownCases {
    /// `not checked: load case(s) ice ULS of its groups not in the library
    /// (…)`.
    pub fn describe(&self) -> String {
        format!(
            "{NOT_IN_LIBRARY}: load case(s) {} of its groups not in the library{}",
            self.names.join(", "),
            if self.none_known {
                " (it takes no other: no loads computed, no check made)"
            } else {
                " (not checked in them)"
            }
        )
    }
}

/// How a structure whose case set names cases not in the library is said
/// (in the usage, the notes, OHL-Structure's header).
pub const NOT_IN_LIBRARY: &str = "not checked";

/// The structures of `line` whose cases (the union of their groups',
/// `ohl_line::Line::case_sets`) name load cases not among `known` (the
/// names of the line's load case library), in the line's order
/// ([`UnknownCases`]). A structure taking no load case, or every case (in
/// no group), is never listed.
pub fn unknown_case_sets(line: &Line, known: &[String]) -> Vec<UnknownCases> {
    let sets = line.case_sets();
    line.structures
        .iter()
        .filter_map(|s| {
            let set = sets.of(&s.id).names();
            let names: Vec<String> = set.iter().filter(|n| !known.contains(n)).cloned().collect();
            (!names.is_empty()).then(|| UnknownCases {
                structure: s.id.clone(),
                none_known: names.len() == set.len(),
                names,
            })
        })
        .collect()
}

/// The unknown names of the structure groups (a group ticking a case not
/// among `known`, the names of the line's load case library), in words;
/// checked when the loads are computed (the library may change after the
/// groups were made). A structure taking only unknown cases is said NOT
/// CHECKED.
pub fn load_case_set_notes(line: &Line, known: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for g in &line.structure_groups {
        // A load case's own list of a case not in the library: its
        // picked structures are not checked in it (2026-11-15).
        if let Some(case) = &g.load_case {
            if !known.contains(case) && !g.structures.is_empty() {
                out.push(format!(
                    "load case \"{case}\" is not in the library: the structures its own list \
                     picks ({}) are not checked in it",
                    g.structures.join(", ")
                ));
            }
            continue;
        }
        let unknown: Vec<&str> = g
            .load_cases
            .iter()
            .filter(|n| !known.contains(n))
            .map(String::as_str)
            .collect();
        if !unknown.is_empty() {
            out.push(format!(
                "structure group \"{}\": load case(s) not in the library: {} (its structures \
                 are not checked in them)",
                g.name,
                unknown.join(", ")
            ));
        }
    }
    for u in unknown_case_sets(line, known)
        .into_iter()
        .filter(|u| u.none_known)
    {
        out.push(format!(
            "NOT CHECKED: structure {}: every load case of its groups is not in the library ({}): \
             no loads computed, no check made",
            u.structure,
            u.names.join(", ")
        ));
    }
    out
}

/// `line` without the sections of `removed` (removed conductors), the
/// jumpers with an end on a wire point only they have or on a span point
/// of theirs (and those on such jumpers), and the spacers on their span
/// points — said in `notes`. (Their strings stay on the structures and load
/// them: [`mod@unheld`].)
fn without_removed(line: &Line, removed: &[RemovedWire], notes: &mut Vec<String>) -> Line {
    let mut out = line.clone();
    let gone = |id: &str| removed.iter().any(|r| r.section == id);
    out.sections.retain(|s| !gone(&s.id));
    let kept_point = |p: &ohl_line::SectionPoint| out.sections.iter().any(|s| s.points.contains(p));
    let removed_point = |p: &ohl_line::SectionPoint| {
        line.sections
            .iter()
            .any(|s| gone(&s.id) && s.points.contains(p))
    };
    let mut jumpers_gone: Vec<String> = Vec::new();
    loop {
        let before = jumpers_gone.len();
        for j in &out.jumpers {
            if jumpers_gone.contains(&j.id) {
                continue;
            }
            let off = [&j.from, &j.to].into_iter().any(|end| match end {
                ohl_line::JumperEnd::Wire(p) => removed_point(p) && !kept_point(p),
                ohl_line::JumperEnd::Tap { tap } => match tap {
                    ohl_line::Tap::Span(r) => gone(&r.section),
                    ohl_line::Tap::Jumper { jumper, .. } => jumpers_gone.contains(jumper),
                },
            });
            if off {
                jumpers_gone.push(j.id.clone());
            }
        }
        if jumpers_gone.len() == before {
            break;
        }
    }
    out.jumpers.retain(|j| !jumpers_gone.contains(&j.id));
    let spacers = out.spacers.len();
    out.spacers
        .retain(|x| !gone(&x.a.section) && !gone(&x.b.section));
    notes.push(format!(
        "removed conductor(s): {} — not in the solve, no loads from {} on any structure; the \
         strings and counterweights there stay on the structures, with their weight and the wind \
         on the strings",
        removed
            .iter()
            .map(RemovedWire::describe)
            .collect::<Vec<_>>()
            .join(", "),
        if removed.len() == 1 { "it" } else { "them" }
    ));
    if !jumpers_gone.is_empty() {
        notes.push(format!(
            "jumper(s) on the removed wire(s) left out too: {}",
            jumpers_gone.join(", ")
        ));
    }
    if out.spacers.len() < spacers {
        notes.push(format!(
            "{} spacer(s) on the removed wire(s) left out",
            spacers - out.spacers.len()
        ));
    }
    out
}

/// Keeps in `e` the larger of each force component of `e` and `l` (by
/// size of the factored value, the sign kept; factored and unfactored
/// together) with the span giving it, the force in line axes made again
/// of the components kept (the envelope of a broken wire in every span: the
/// components may come from different spans and the smaller of a load down
/// and an uplift is not kept, so the checks take each break on its own,
/// [`CaseLoads::broken_each`]). The moment about its point too, each component
/// the larger of both: what that has more than the forces kept give at the
/// lever is in its own moment (2026-12-30; before, the first load's own
/// moment whatever the others had: not on the safe side).
fn envelope(e: &mut AttachmentLoad, l: &AttachmentLoad, line: &Line) {
    let (mut most, other) = (moments(e), moments(l));
    for i in 0..3 {
        if other[1][i].abs() > most[1][i].abs() {
            (most[0][i], most[1][i]) = (other[0][i], other[1][i]);
        }
    }
    let mut kept = e.broken_span.unwrap_or_default();
    let theirs = l.broken_span.unwrap_or_default();
    for i in 0..3 {
        if l.factored[i].abs() > e.factored[i].abs() {
            e.factored[i] = l.factored[i];
            e.local[i] = l.local[i];
            kept[i] = theirs[i];
            if i == 2 {
                e.span_verticals.clone_from(&l.span_verticals);
            }
            // The spans' pulls of the break giving the component: the
            // point's and each set's (a set without a pull in that
            // break: none).
            if i < 2 {
                e.pull_back[i] = l.pull_back[i];
                e.pull_ahead[i] = l.pull_ahead[i];
                for p in &mut e.pulls_by_set {
                    (p.back[i], p.ahead[i]) = (0.0, 0.0);
                }
                for theirs in &l.pulls_by_set {
                    let p = set_pulls(&mut e.pulls_by_set, theirs.set);
                    (p.back[i], p.ahead[i]) = (theirs.back[i], theirs.ahead[i]);
                }
            }
        }
    }
    e.broken_span = Some(kept);
    for s in &l.sections {
        if !e.sections.contains(s) {
            e.sections.push(s.clone());
        }
    }
    let (right, ahead) = axes(
        line.structure(&e.structure)
            .map_or(0.0, |s| s.orientation_deg),
    );
    e.force = [
        e.local[0] * right[0] + e.local[1] * ahead[0],
        e.local[0] * right[1] + e.local[1] * ahead[1],
        -e.local[2],
    ];
    let now = moments(e);
    for i in 0..3 {
        e.couple[i] += most[0][i] - now[0][i];
        e.couple_factored[i] += most[1][i] - now[1][i];
    }
}

/// The whole moment of `l` about its point, the force's at its lever and its
/// own, structure axes (right, ahead, up), N·m: unfactored and factored.
fn moments(l: &AttachmentLoad) -> [[f64; 3]; 2] {
    let of = |force: [f64; 3], own: [f64; 3]| {
        // (Down is positive in the loads, up in these axes.)
        let m = post_ice::cross(l.lever, [force[0], force[1], -force[2]]);
        [0, 1, 2].map(|i| m[i] + own[i])
    };
    [of(l.local, l.couple), of(l.factored, l.couple_factored)]
}

/// The loads by (structure, point).
type ByPoint = BTreeMap<(String, String), AttachmentLoad>;

/// What [`case_loads`] gives: the loads by (structure, point), the
/// sections and jumpers not solved (in words, and per structure), and the
/// loads by what they come from ([`CaseLoads::parts`]).
type Loads = (ByPoint, Vec<String>, Vec<MissingWire>, Vec<PartLoads>);

/// The loads at the structures' points of load case `case` in weather
/// case `w`, the wires of the spans `broken` (per section, spans from 0;
/// the whole phase or some subconductors, [`Break`]) broken together
/// when given; `named` the broken span the loads name
/// ([`AttachmentLoad::broken_span`], from 0); with the sections and
/// jumpers that did not solve; at the structures `apart` also by what they
/// come from ([`CaseLoads::parts`]). With posts that give way
/// ([`mod@post_deflection`]): the larger of that and of them rigid, a second
/// solve of the same kind; without one [`case_loads_once`] itself.
#[allow(clippy::too_many_arguments)]
fn case_loads(
    line: &Line,
    library: &ohl_cables::Library,
    w: &WeatherCase,
    case: &LoadCase,
    broken: &[(String, Vec<Break>)],
    named: Option<usize>,
    budget: &Budget,
    flexible: Option<&ohl_line::solve::flexible::Structures>,
    apart: Option<&std::collections::BTreeSet<String>>,
) -> CaseOut {
    let of = |line: &Line| {
        case_loads_once(
            line, library, w, case, broken, named, budget, flexible, apart,
        )
    };
    match ohl_line::post::deflection::rigid(line) {
        None => of(line),
        Some(rigid) => post_deflection::larger(of(line), of(&rigid), line),
    }
}

/// [`case_loads`] with the posts as `line` has them, one solve.
#[allow(clippy::too_many_arguments)]
fn case_loads_once(
    line: &Line,
    library: &ohl_cables::Library,
    w: &WeatherCase,
    case: &LoadCase,
    broken: &[(String, Vec<Break>)],
    named: Option<usize>,
    budget: &Budget,
    flexible: Option<&ohl_line::solve::flexible::Structures>,
    apart: Option<&std::collections::BTreeSet<String>>,
) -> CaseOut {
    let calculation = Calculation::ALL
        .into_iter()
        .find(|c| c.condition() == case.condition.condition() && c.method() == Method::Fe)
        .expect("every condition has an FE calculation");
    // Every section in the load case's condition, solved together where
    // they share strings.
    let mut solving = line.clone();
    for s in &mut solving.sections {
        s.calculation = calculation;
    }
    let spans: Vec<(&str, Vec<Break>)> = broken
        .iter()
        .map(|(s, k)| (s.as_str(), k.clone()))
        .collect();
    let span_of = if broken.is_empty() {
        None
    } else {
        named.map(|k| [k + 1; 3])
    };
    let lifted = std::cell::RefCell::new(ohl_line::solve::LiftedStrings::default());
    let relieved = std::cell::RefCell::new(post_ice::Relieved::default());
    let own_pull = std::cell::RefCell::new(own_pull::OwnPull::default());
    let broken_slack = std::cell::RefCell::new(broken_slack::BrokenSlack::default());
    let loads_of = |results: Vec<Result<ohl_line::solve::SectionShape, _>>| {
        // (A section that lost some of its wire gives no loads: 2026-12-29.)
        let results = implausible::as_solved(&solving, library, w, results);
        for shape in results.iter().flatten() {
            lifted.borrow_mut().add(&case.name, shape);
        }
        (broken_slack.borrow_mut()).add(&solving, results.iter().flatten());
        let pull = &mut own_pull.borrow_mut();
        let loads = loads_of(
            line, library, w, case, results, span_of, broken, apart, pull,
        );
        relieved.borrow_mut().add(line, w, case, loads.0.values());
        loads
    };
    // Calculation level 3: the line's coupled solve with the structures'
    // stiffness (its pass 0 the rigid solve, bit for bit).
    let mut level_failed = None;
    if let Some(structures) = flexible {
        let options = ohl_line::solve::flexible::FlexibleOptions::default();
        match ohl_line::solve::flexible::solve_line_flexible_broken(
            &solving, library, w, budget, structures, &options, &spans,
        ) {
            Ok(solved) => {
                let info = LevelInfo {
                    points: solved.points.clone(),
                    passes: solved.line_solves(),
                    elapsed: solved.elapsed,
                    full_failed: solved
                        .full_failed
                        .iter()
                        .map(|f| (f.structure.clone(), f.reason.clone()))
                        .collect(),
                    from_level3: solved.change_from_level3(),
                };
                // The loads act at the structures' points as drawn: the
                // points' moves are the structures' deflection, not a
                // lever (a post's lever comes back as drawn).
                let mut sections = solved.sections;
                let moved: BTreeMap<(&str, &str), Point> = info
                    .points
                    .iter()
                    .map(|p| ((p.structure.as_str(), p.label.as_str()), p.displacement))
                    .collect();
                for (section, shape) in solving.sections.iter().zip(sections.iter_mut()) {
                    let Ok(shape) = shape else { continue };
                    for (point, supports) in section.points.iter().zip(&mut shape.attachment_loads)
                    {
                        for s in supports {
                            if let Some(d) =
                                moved.get(&(point.structure.as_str(), s.label.as_str()))
                            {
                                for (at, by) in s.at.iter_mut().zip(d) {
                                    *at -= by;
                                }
                            }
                        }
                    }
                }
                return CaseOut {
                    rigid: loads_of(solved.rigid),
                    flexible: Some(Ok((loads_of(sections), info))),
                    lifted: lifted.take(),
                    relieved: relieved.take(),
                    own_pull: own_pull.take(),
                    broken_slack: broken_slack.take(),
                    turned: Default::default(),
                };
            }
            Err(f) if !f.rigid.is_empty() => {
                let why = f.reason.clone();
                return CaseOut {
                    rigid: loads_of(f.rigid),
                    flexible: Some(Err(why)),
                    lifted: lifted.take(),
                    relieved: relieved.take(),
                    own_pull: own_pull.take(),
                    broken_slack: broken_slack.take(),
                    turned: Default::default(),
                };
            }
            Err(f) => level_failed = Some(f.reason),
        }
    }
    let results = if broken.is_empty() {
        ohl_line::solve::solve_line_with(&solving, library, w, budget)
    } else {
        match ohl_line::solve::solve_line_breaks(&solving, library, w, &spans, budget) {
            Ok(r) => r,
            // Checked by the caller (the sections are there).
            Err(e) => {
                return CaseOut {
                    rigid: (BTreeMap::new(), vec![e.to_string()], Vec::new(), Vec::new()),
                    flexible: level_failed.map(Err),
                    lifted: Default::default(),
                    relieved: Default::default(),
                    own_pull: Default::default(),
                    broken_slack: Default::default(),
                    turned: Default::default(),
                };
            }
        }
    };
    CaseOut {
        rigid: loads_of(results),
        flexible: level_failed.map(Err),
        lifted: lifted.take(),
        relieved: relieved.take(),
        own_pull: own_pull.take(),
        broken_slack: broken_slack.take(),
        turned: Default::default(),
    }
}

/// [`case_loads`] for a case with its spans' own weather relative to each
/// structure ([`LoadCase::spans`], 2026-11-29): the line solved once per
/// group of structures ([`spans::plan`]), each structure keeping only its
/// own loads (and the wires missing there); the sections failed in any
/// solve listed once. Without such rules: [`case_loads`] (bit for bit).
///
/// Expected cost: one [`case_loads`] per group (at calculation level 2
/// about as many as the longest section has structures; at level 3 and 4
/// one per structure).
#[allow(clippy::too_many_arguments)]
fn case_loads_spans(
    line: &Line,
    library: &ohl_cables::Library,
    w: &WeatherCase,
    case: &LoadCase,
    broken: &[(String, Vec<Break>)],
    named: Option<usize>,
    budget: &Budget,
    flexible: Option<&ohl_line::solve::flexible::Structures>,
    apart: Option<&std::collections::BTreeSet<String>>,
) -> CaseOut {
    if case.spans.is_empty() {
        return case_loads(
            line, library, w, case, broken, named, budget, flexible, apart,
        );
    }
    let facts = spans::Facts::of(line, Some(library));
    let groups = spans::plan(line, &facts, case, flexible.is_some());
    let outs: Vec<(CaseOut, &std::collections::BTreeSet<String>)> = groups
        .iter()
        .map(|(l, own)| {
            (
                case_loads(l, library, w, case, broken, named, budget, flexible, apart),
                own,
            )
        })
        .collect();
    fn keep(into: &mut Loads, from: Loads, own: &std::collections::BTreeSet<String>) {
        let (at, failed, missing, parts) = from;
        into.0
            .extend(at.into_iter().filter(|((st, _), _)| own.contains(st)));
        for f in failed {
            if !into.1.contains(&f) {
                into.1.push(f);
            }
        }
        for m in missing {
            if own.contains(&m.structure) && !into.2.contains(&m) {
                into.2.push(m);
            }
        }
        for mut p in parts {
            p.loads.retain(|l| own.contains(&l.structure));
            if !p.loads.is_empty() {
                into.3.push(p);
            }
        }
    }
    let mut rigid = Loads::default();
    let mut flex: Option<Result<(Loads, LevelInfo), String>> = None;
    let mut lifted = ohl_line::solve::LiftedStrings::default();
    let mut relieved = post_ice::Relieved::default();
    let mut own_pull = own_pull::OwnPull::default();
    let mut broken_slack = broken_slack::BrokenSlack::default();
    let mut turned = post_deflection::Turned::default();
    for (mut out, own) in outs {
        out.lifted.retain(|s| own.contains(s));
        lifted.merge(&out.lifted);
        out.relieved.retain(|s| own.contains(s));
        relieved.merge(out.relieved);
        out.own_pull.retain(|s| own.contains(s));
        own_pull.merge(&out.own_pull);
        out.broken_slack.retain(|s| own.contains(s));
        broken_slack.merge(&out.broken_slack);
        out.turned.retain(|s| own.contains(s));
        turned.merge(out.turned);
        keep(&mut rigid, out.rigid, own);
        match (out.flexible, &mut flex) {
            (None, _) => {}
            (Some(Err(why)), f) => {
                if !matches!(f, Some(Err(_))) {
                    *f = Some(Err(why));
                }
            }
            (Some(Ok(_)), Some(Err(_))) => {}
            (Some(Ok((loads, info))), f) => {
                let acc = f.get_or_insert_with(|| {
                    Ok((
                        Loads::default(),
                        LevelInfo {
                            points: Vec::new(),
                            passes: 0,
                            elapsed: std::time::Duration::ZERO,
                            full_failed: Vec::new(),
                            from_level3: None,
                        },
                    ))
                });
                if let Ok((into, i)) = acc {
                    keep(into, loads, own);
                    i.points.extend(
                        info.points
                            .into_iter()
                            .filter(|p| own.contains(&p.structure)),
                    );
                    i.passes = i.passes.max(info.passes);
                    i.elapsed += info.elapsed;
                    for x in info.full_failed {
                        if own.contains(&x.0) && !i.full_failed.contains(&x) {
                            i.full_failed.push(x);
                        }
                    }
                    if i.from_level3.is_none() {
                        i.from_level3 = info.from_level3;
                    }
                }
            }
        }
    }
    CaseOut {
        rigid,
        flexible: flex,
        lifted,
        relieved,
        own_pull,
        broken_slack,
        turned,
    }
}

/// What a case's coupled solves gather ([`structure_loads_at`]).
#[derive(Default)]
struct LevelAcc {
    rigid: BTreeMap<(String, String), AttachmentLoad>,
    flexible: BTreeMap<(String, String), AttachmentLoad>,
    rigid_each: Vec<BrokenLoads>,
    flexible_each: Vec<BrokenLoads>,
    moves: BTreeMap<(String, String), [f64; 3]>,
    passes: usize,
    elapsed: std::time::Duration,
    failed: Option<String>,
    full_failed: Vec<(String, String)>,
    from_level3: Option<String>,
}

impl LevelAcc {
    /// The level's loads of the case, and its notes.
    fn finish(self, setup: &LoadsSetup, case: &str) -> (FlexibleLoads, Vec<String>) {
        let s = &setup.setup.structures;
        let n = setup.level().number();
        let mut notes = vec![if n == 4 {
            "calculation level 4 (in active development): the line solved with each flexible \
             structure in full in every pass (its own P-Delta, tension-only members and guys, \
             its own wind and ice of the case), from level 3's solution; structure flexibility \
             at unfactored loads, the case's factors on the resulting forces; the member and \
             code checks once, on the converged forces"
                .to_owned()
        } else {
            "calculation level 3 (in active development): the line solved with each flexible \
             structure a linear stiffness at its attachment points (linearised at the stringing \
             state) and its own wind and ice of the case in its deflection; structure \
             flexibility at unfactored loads, the case's factors on the resulting forces"
                .to_owned()
        }];
        notes.extend([
            "never below rigid (decided 2026-11-15): each load at a point is per component the \
             larger of the rigid and the flexible solve's, and the structures' checks take both \
             solves each on its own and keep the worse"
                .to_owned(),
            "the jumpers solved on the structures as drawn (their ends not moved by the \
             structures' deflection)"
                .to_owned(),
        ]);
        if !s.rigid.is_empty() {
            let mut first: Vec<String> = s
                .rigid
                .iter()
                .take(10)
                .map(|r| format!("{} ({})", r.structure, r.reason))
                .collect();
            if s.rigid.len() > 10 {
                first.push(format!("and {} more", s.rigid.len() - 10));
            }
            notes.push(format!("taken rigid at level {n}: {}", first.join("; ")));
        }
        notes.extend(s.notes.iter().cloned());
        if let Some(full) = &setup.full {
            for (id, why) in full.linear_only() {
                notes.push(format!(
                    "{id}: no full model at level 4 ({why}) — taken linear (level 3)"
                ));
            }
        }
        for (id, why) in &self.full_failed {
            notes.push(format!(
                "{id} failed at calculation level 4 in this case: {why} — taken linear (level 3) \
                 there; its usage in this case reported failing"
            ));
        }
        if let Some(why) = &self.failed {
            notes.push(format!(
                "calculation level {n} failed in this case: {why} — its loads there are the \
                 rigid solve's (calculation level 2)"
            ));
        } else if !s.flexible.is_empty() {
            let largest = self
                .moves
                .iter()
                .max_by(|a, b| norm(*a.1).total_cmp(&norm(*b.1)));
            if let Some(((st, p), m)) = largest {
                notes.push(format!(
                    "level {n}: {} structures flexible, {} line solves ({:.1?}); largest move \
                     {:.1} mm at {st} {p}",
                    s.flexible.len(),
                    self.passes,
                    self.elapsed,
                    norm(*m) * 1e3
                ));
            }
            if let Some(c) = &self.from_level3 {
                notes.push(format!("level 4 {c}"));
            }
        }
        let _ = case;
        let moves = self
            .moves
            .into_iter()
            .map(|((structure, point), local)| PointMove {
                structure,
                point,
                local,
            })
            .collect();
        (
            FlexibleLoads {
                level: n,
                rigid: self.rigid.into_values().collect(),
                flexible: self.flexible.into_values().collect(),
                rigid_each: self.rigid_each,
                flexible_each: self.flexible_each,
                moves,
                rigid_structures: s
                    .rigid
                    .iter()
                    .map(|r| (r.structure.clone(), r.reason.clone()))
                    .collect(),
                passes: self.passes,
                elapsed: self.elapsed,
                failed: self.failed,
                full_failed: self.full_failed,
            },
            notes,
        )
    }
}

/// The loads of one coupled solve of a case ([`case_loads`]): per point
/// and component the larger of the rigid and the flexible solve's (the
/// rule of 2026-11-15), both kept in `acc` (with a broken wire in every span,
/// as break `span`); without a flexible solve, the rigid loads.
fn larger_of(out: CaseOut, line: &Line, acc: Option<&mut LevelAcc>, span: Option<usize>) -> Loads {
    let (rigid, failed, missing, parts) = out.rigid;
    let Some(acc) = acc else {
        return (rigid, failed, missing, parts);
    };
    let keep = |into: &mut BTreeMap<(String, String), AttachmentLoad>,
                each: &mut Vec<BrokenLoads>,
                at: &BTreeMap<(String, String), AttachmentLoad>| {
        match span {
            Some(k) => each.push(BrokenLoads {
                span: k,
                loads: at.values().cloned().collect(),
            }),
            None => into.extend(at.iter().map(|(k, v)| (k.clone(), v.clone()))),
        }
    };
    keep(&mut acc.rigid, &mut acc.rigid_each, &rigid);
    match out.flexible {
        Some(Ok(((flexible, f_failed, f_missing, _), info))) => {
            keep(&mut acc.flexible, &mut acc.flexible_each, &flexible);
            acc.passes = acc.passes.max(info.passes);
            acc.elapsed += info.elapsed;
            for f in info.full_failed {
                if !acc.full_failed.contains(&f) {
                    acc.full_failed.push(f);
                }
            }
            if acc.from_level3.is_none() {
                acc.from_level3 = info.from_level3;
            }
            for p in info.points {
                let e = acc.moves.entry((p.structure, p.label)).or_insert([0.0; 3]);
                if norm(p.local) > norm(*e) {
                    *e = p.local;
                }
            }
            let mut at = rigid;
            for (key, l) in flexible {
                match at.get_mut(&key) {
                    Some(e) => {
                        let span = e.broken_span;
                        envelope(e, &l, line);
                        e.broken_span = span;
                    }
                    None => {
                        at.insert(key, l);
                    }
                }
            }
            let (mut failed, mut missing) = (failed, missing);
            for x in f_failed {
                if !failed.contains(&x) {
                    failed.push(x);
                }
            }
            for x in f_missing {
                if !missing.contains(&x) {
                    missing.push(x);
                }
            }
            (at, failed, missing, Vec::new())
        }
        Some(Err(why)) => {
            acc.failed.get_or_insert(why);
            (rigid, failed, missing, parts)
        }
        None => (rigid, failed, missing, parts),
    }
}

/// What [`case_loads`] gives: the rigid solve's loads and, at
/// calculation level 3, the flexible solve's with its points (or why the
/// loop failed: the rigid loads alone then).
struct CaseOut {
    rigid: Loads,
    /// The suspension strings the wire lifts, in both solves.
    lifted: ohl_line::solve::LiftedStrings,
    /// The posts whose own ice relieves their bases, in both solves.
    relieved: post_ice::Relieved,
    /// The jumpers whose own pull is missing, in both solves.
    own_pull: own_pull::OwnPull,
    /// The slack sections with a broken wire, in both solves.
    broken_slack: broken_slack::BrokenSlack,
    /// Where a load turns between the posts giving way and rigid.
    turned: post_deflection::Turned,
    flexible: Option<Result<(Loads, LevelInfo), String>>,
}

/// A coupled solve's points and passes ([`case_loads`]).
struct LevelInfo {
    points: Vec<ohl_line::solve::flexible::PointResult>,
    passes: usize,
    elapsed: std::time::Duration,
    full_failed: Vec<(String, String)>,
    from_level3: Option<String>,
}

/// The loads at the structures' points from the line solved in `w`
/// (`results`, one per section of `line`), for load case `case`;
/// `span_of` the broken span the loads name, `broken` the spans broken in
/// that solve. With the line's lookups open
/// (O17, item 14's question 31, 2026-12-11): the jumpers solved here (on
/// support clamps, at ends where no section ends, on posts) find their
/// sections and their cuts' keys through them instead of searching the
/// whole line; the same results. At the structures `apart` the loads also
/// by what they come from ([`CaseLoads::parts`]). Into `own_pull` the jumpers
/// whose own pull they lack.
#[allow(clippy::too_many_arguments)]
fn loads_of(
    line: &Line,
    library: &ohl_cables::Library,
    w: &WeatherCase,
    case: &LoadCase,
    results: Vec<Result<ohl_line::solve::SectionShape, ohl_line::LineError>>,
    span_of: Option<[usize; 3]>,
    broken: &[(String, Vec<Break>)],
    apart: Option<&std::collections::BTreeSet<String>>,
    own_pull: &mut own_pull::OwnPull,
) -> Loads {
    ohl_line::lookups::indexed(line, Some(library), || {
        loads_of_open(
            line, library, w, case, results, span_of, broken, apart, own_pull,
        )
    })
}

/// [`loads_of`] with the line's lookups open.
#[allow(clippy::too_many_arguments)]
fn loads_of_open(
    line: &Line,
    library: &ohl_cables::Library,
    w: &WeatherCase,
    case: &LoadCase,
    results: Vec<Result<ohl_line::solve::SectionShape, ohl_line::LineError>>,
    span_of: Option<[usize; 3]>,
    broken: &[(String, Vec<Break>)],
    apart: Option<&std::collections::BTreeSet<String>>,
    own_pull: &mut own_pull::OwnPull,
) -> Loads {
    let mut sums = Sums {
        line,
        case,
        at: BTreeMap::new(),
        apart,
        parts: BTreeMap::new(),
    };
    let mut failed = Vec::new();
    let mut missing = Vec::new();
    let mut solved = Vec::with_capacity(results.len());
    let mut pulls: Vec<PointPulls> = Vec::new();
    for (number, (section, result)) in line.sections.iter().zip(results).enumerate() {
        let shape = match result {
            Ok(shape) => shape,
            Err(e) => {
                failed.push(format!("{}: {e}", section.id));
                missing.extend(missing_wires(
                    line,
                    WireKind::Section,
                    &section.id,
                    &e.to_string(),
                ));
                continue;
            }
        };
        let breaks = broken
            .iter()
            .find(|(s, _)| *s == section.id)
            .map_or(&[][..], |(_, b)| b);
        let source = LoadSource::Section(section.id.clone());
        for (k, (point, supports)) in section
            .points
            .iter()
            .zip(&shape.attachment_loads)
            .enumerate()
        {
            let structure = line.structure(&point.structure);
            // The sets hanging on the same strings.
            let sets: Vec<u32> = structure
                .and_then(|s| {
                    let w = s.wire_at_set(point.set)?;
                    Some(
                        s.component(&w.label)
                            .wires
                            .iter()
                            .filter_map(|&i| s.wires[i].set)
                            .collect(),
                    )
                })
                .unwrap_or_else(|| vec![point.set]);
            pulls.push(PointPulls {
                section: number,
                structure: point.structure.clone(),
                set: point.set,
                sets: sets.clone(),
                labels: supports.iter().map(|s| s.label.clone()).collect(),
                pulls: span_pulls(&shape, k),
                verticals: span_verticals(&shape, k, section, library, w, breaks),
            });
            for support in supports {
                let place = Place {
                    structure: &point.structure,
                    label: &support.label,
                    at: support.at,
                };
                sums.add(place, support.force, &sets, &source);
                // A pivoting post's hinge holding it by friction: its
                // moment on the post's base (2026-11-15).
                if support.moment != [0.0; 3] {
                    sums.add_couple(place, support.moment, &source);
                }
            }
        }
        solved.push(shape);
    }
    fixed_posts(&mut sums, w, &mut failed);
    let section_point =
        |p: &ohl_line::SectionPoint| line.sections.iter().any(|s| s.points.contains(p));
    let fixed_post = |p: &ohl_line::SectionPoint| {
        let s = line.structure(&p.structure)?;
        let w = s.wire_at_set(p.set)?;
        Some((s, w, s.post_at(&w.label)?))
    };
    let takes = |j: &ohl_line::Jumper| {
        j.tension.is_some()
            || [&j.from, &j.to]
                .into_iter()
                .filter_map(|e| e.point())
                .any(|p| !section_point(p) || fixed_post(p).is_some())
    };
    // Their own pull goes on a section's clamp that cannot give way, whatever
    // the option (2026-12-29).
    let own_pull_on = |under: &Line, j: &ohl_line::Jumper| {
        under.solver.jumper_loads == ohl_line::JumperLoads::Estimate
            && (j.points()).any(|p| ohl_line::post::fixed_clamp(line, p))
    };
    // Jumpers' support clamps: their strings pull on their tops (the
    // string's force towards the clamp, half its weight and wind). On a
    // fixed post (2026-12-26): the jumper's force on the post's top, at the
    // post's base with its lever (its own weight and wind are added above).
    let jumpers = jumper_sets::lines(line);
    // Each jumper solved under its routes' parameters, those whose load is taken
    // here side by side (2026-12-29: before, one after the other, and every
    // jumper of the line once per set).
    let ends: Vec<ohl_line::jumper::EndLoads> = (jumpers.iter())
        .map(|(under, on)| {
            let ends = ohl_line::jumper::EndLoads::of(under, library, w, &solved);
            let wanted: Vec<usize> = (on.iter().copied())
                .filter(|&k| {
                    let j = &under.jumpers[k];
                    takes(j) || !j.supports().is_empty() || own_pull_on(under, j)
                })
                .collect();
            if !wanted.is_empty() {
                let shapes = jumper_sets::solve_these(under, library, w, ends.sections(), &wanted);
                for (k, shape) in shapes.into_iter().enumerate() {
                    if let Some(shape) = shape {
                        ends.know(k, shape);
                    }
                }
            }
            ends
        })
        .collect();
    let mut supported: Vec<(usize, usize)> = (jumpers.iter().enumerate())
        .flat_map(|(set, (_, on))| on.iter().map(move |&k| (k, set)))
        .filter(|(k, _)| !line.jumpers[*k].supports().is_empty())
        .collect();
    supported.sort_unstable();
    for (number, set) in supported {
        let j = &jumpers[set].0.jumpers[number];
        let shape = ends[set].shape(number);
        let shape = match &*shape {
            Ok(shape) => shape,
            Err(e) => {
                failed.push(format!("jumper {}: {e}", j.id));
                missing.extend(missing_wires(line, WireKind::Jumper, &j.id, &e.to_string()));
                continue;
            }
        };
        let source = LoadSource::Jumpers(vec![j.id.clone()]);
        for support in &shape.supports {
            let Some(structure) = line.structure(&support.structure) else {
                continue;
            };
            for x in &support.strings {
                let Some(string) = structure.string(&x.label) else {
                    continue;
                };
                if let Some(on) = x.on_post {
                    let place = Place {
                        structure: &support.structure,
                        label: &string.top,
                        at: structure
                            .wire(&support.wire)
                            .map_or(support.clamp, |w| w.position),
                    };
                    sums.add(place, on, &[], &source);
                    // Of a clamp held in one direction (2026-12-28).
                    if x.on_post_moment != [0.0; 3] {
                        sums.add_couple(place, x.on_post_moment, &source);
                    }
                    // On a top that gave way: its force there.
                    if let Some(m) = ohl_line::post::deflection::shifted(
                        line,
                        structure,
                        &support.wire,
                        support.clamp,
                        on,
                    ) {
                        sums.add_couple(place, m, &source);
                    }
                    continue;
                }
                // (One hanging from a section's clamp: that section has it.)
                if ohl_line::chained_top(line, structure, string).is_some() {
                    continue;
                }
                let towards = [0, 1, 2].map(|k| support.clamp[k] - x.top[k]);
                let d = towards.iter().map(|v| v * v).sum::<f64>().sqrt();
                let mut f = towards.map(|v| if d > 0.0 { v / d * x.force } else { 0.0 });
                f[2] -= string.weight / 2.0;
                // Half the wind on the string.
                let wind = ohl_line::jumper::wind_at_top(line, j, structure, string, x.top, w);
                for (f, wind) in f.iter_mut().zip(wind) {
                    *f += wind;
                }
                let place = Place {
                    structure: &support.structure,
                    label: &string.top,
                    at: x.top,
                };
                sums.add(place, f, &[], &source);
            }
        }
    }
    // Jumper ends where no section ends (risers since 2026-10-25, every
    // jumper since 2026-11-14 — before, a jumper from a section's clamp to
    // a post's top or to a wire point fixed to the structure lost its load
    // there: not on the safe side): their pull on the wire point, through
    // its strings to their tops, shared equally, each with its whole
    // weight and wind; on a wire point without strings, there; on a fixed post's
    // top, at the post's base with its lever. And on a fixed post's clamp
    // holding a jumper in a fixed direction, the jumper's moment
    // ([`AttachmentLoad::couple`]). Simplification: the jumper's ends are
    // its wire points as given (their strings are not swung by its pull).
    // Their own pull, whatever the option for the jumpers' loads (2026-12-29;
    // before, the estimate: not on the safe side).
    // What the sections and the supports have not (2026-12-27): on the
    // jumper's ends; at a section's clamp that cannot give way its own pull.
    let mut rests: Vec<ohl_line::jumper::EndRest> = Vec::new();
    // Those solved here, for what their own pull is ([`own_pull`]).
    let mut known: own_pull::Known = BTreeMap::new();
    // The wire points whose strings are in the loads already.
    let mut hung: std::collections::BTreeSet<(&str, &str)> = Default::default();
    for ((under, on), ends) in jumpers.iter().zip(&ends) {
        let under = &**under;
        let of_set = ends.rests_of(&|k| on.binary_search(&k).is_ok());
        let mut rests_of: BTreeMap<usize, Vec<&ohl_line::jumper::EndRest>> = BTreeMap::new();
        for rest in &of_set {
            rests_of.entry(rest.jumper).or_default().push(rest);
        }
        // The hinged posts holding jumpers only: every jumper's pull and
        // moment there summed, one solve of the post (2026-11-15).
        let mut on_hinged: BTreeMap<(String, String), HingedTop> = BTreeMap::new();
        for &number in on {
            let j = &under.jumpers[number];
            if !takes(j) && !own_pull_on(under, j) {
                continue;
            }
            let shape = ends.shape(number);
            if under.solver.jumper_loads == ohl_line::JumperLoads::Estimate {
                let of = shape.as_ref().as_ref();
                known.insert(number, of.cloned().map_err(|e| e.to_string()));
            }
            if !takes(j) {
                continue;
            }
            let shape = match &*shape {
                Ok(shape) => shape,
                Err(e) => {
                    // (One with support clamps is said above.)
                    if j.supports().is_empty() {
                        failed.push(format!("jumper {}: {e}", j.id));
                        missing.extend(missing_wires(
                            line,
                            WireKind::Jumper,
                            &j.id,
                            &e.to_string(),
                        ));
                    }
                    continue;
                }
            };
            let source = LoadSource::Jumpers(vec![j.id.clone()]);
            for (k, end) in [&j.from, &j.to].into_iter().enumerate() {
                let Some(point) = end.point() else {
                    continue;
                };
                // Its own pull; with what a jumper hanging on it leaves.
                let mut force = shape.end_forces[k];
                for rest in rests_of.get(&number).into_iter().flatten() {
                    if rest.at == *point {
                        force = [0, 1, 2].map(|c| force[c] + rest.force[c]);
                    }
                }
                if let Some((structure, wire, post)) = fixed_post(point) {
                    let place = || Place {
                        structure: &point.structure,
                        label: &post.top,
                        at: wire.position,
                    };
                    if shape.end_moments[k] != [0.0; 3] {
                        sums.add_couple(place(), shape.end_moments[k], &source);
                    }
                    if !section_point(point) {
                        sums.add(place(), force, &[point.set], &source);
                        // On a top that gave way: its force there.
                        let now = shape.points[if k == 0 { 0 } else { shape.points.len() - 1 }];
                        if let Some(m) = ohl_line::post::deflection::shifted(
                            line,
                            structure,
                            &wire.label,
                            now,
                            force,
                        ) {
                            sums.add_couple(place(), m, &source);
                        }
                    }
                    continue;
                }
                if section_point(point) {
                    continue;
                }
                let Some(structure) = line.structure(&point.structure) else {
                    continue;
                };
                let Some(wire) = structure.wire_at_set(point.set) else {
                    continue;
                };
                // A hinged post's clamp (2026-11-15): its jumpers' pulls and
                // moments summed, the post solved once below — a pivoting
                // one where it settled with its jumpers.
                if structure
                    .strings_to(&wire.label)
                    .any(|s| s.post && s.hinged)
                {
                    let e = on_hinged
                        .entry((point.structure.clone(), wire.label.clone()))
                        .or_insert_with(|| HingedTop {
                            set: point.set,
                            force: [0.0; 3],
                            moment: [0.0; 3],
                            pivot: None,
                            jumpers: Vec::new(),
                        });
                    // A pivoting post settled with the jumper's own pull:
                    // that pull on it, whatever the jumper loads option
                    // (one state with its balance).
                    let pivot = shape
                        .pivots
                        .iter()
                        .find(|p| p.structure == point.structure && p.set == point.set);
                    let force = if pivot.is_some() {
                        shape.end_forces[k]
                    } else {
                        force
                    };
                    for (c, f) in force.iter().enumerate() {
                        e.force[c] += f;
                        e.moment[c] += shape.end_moments[k][c];
                    }
                    if let Some(p) = pivot {
                        e.pivot = Some(p.clone());
                    }
                    e.jumpers.push(j.id.clone());
                    continue;
                }
                let strings: Vec<_> = structure.strings_to(&wire.label).collect();
                if strings.is_empty() {
                    let place = Place {
                        structure: &point.structure,
                        label: &wire.label,
                        at: wire.position,
                    };
                    sums.add(place, force, &[point.set], &source);
                    continue;
                }
                let share = 1.0 / strings.len() as f64;
                let first = hung.insert((&structure.id, &wire.label));
                for string in strings {
                    let Some(top) = structure.node(&string.top) else {
                        continue;
                    };
                    let mut f = force.map(|x| x * share);
                    // The string's weight and the wind on it, all of both
                    // here: the jumper's end force holds none of it
                    // (2026-12-24: the wind was left out before, not on the
                    // safe side), with the first jumper on it. (A fixed post's are
                    // added above.)
                    if first
                        && !string.post
                        && let Some((_, own)) = ohl_line::post::own_load(line, structure, string, w)
                    {
                        for (f, own) in f.iter_mut().zip(own) {
                            *f += own;
                        }
                    }
                    let place = Place {
                        structure: &point.structure,
                        label: &string.top,
                        at: top.position(),
                    };
                    sums.add(place, f, &[point.set], &source);
                }
            }
        }
        for ((id, wire), top) in &on_hinged {
            let Some(structure) = line.structure(id) else {
                continue;
            };
            let source = LoadSource::Jumpers(top.jumpers.clone());
            // The wind on its members (N per m² of wind area), as where it
            // settled with its jumpers.
            let wind = ohl_line::post::wind_on_members(line, structure, w);
            match ohl_line::post::hinged_post_loads(
                structure,
                wire,
                top.force,
                top.moment,
                top.pivot.as_ref(),
                wind,
                under.defaults.insulator_stiffness,
            ) {
                Ok((members, (base, base_at, force, moment))) => {
                    for m in members {
                        let place = Place {
                            structure: id,
                            label: &m.top,
                            at: m.at,
                        };
                        sums.add(place, m.on_top, &[top.set], &source);
                    }
                    let place = || Place {
                        structure: id,
                        label: &base,
                        at: base_at,
                    };
                    if force != [0.0; 3] {
                        sums.add(place(), force, &[top.set], &source);
                    }
                    if moment != [0.0; 3] {
                        sums.add_couple(place(), moment, &source);
                    }
                }
                Err(e) => failed.push(format!(
                    "jumper {}: the hinged post at {id} {wire}: {e} — free to pivot; its loads \
                     not computed",
                    source.name()
                )),
            }
        }
        rests.extend(of_set);
    }
    for rest in rests.iter().filter(|r| section_point(&r.at)) {
        let Some(structure) = line.structure(&rest.at.structure) else {
            continue;
        };
        if let Some(wire) = structure.wire_at_set(rest.at.set) {
            let source = LoadSource::Jumpers(vec![line.jumpers[rest.jumper].id.clone()]);
            let forces = [(wire.label.as_str(), rest.force.into())].into();
            unheld::carry(&mut sums, structure, forces, &[rest.at.set], &source);
            // On the top of a post that gave way: its force there.
            let post = structure.post_at(&wire.label);
            let now = solved.iter().find_map(|s| {
                let section = line.sections.iter().find(|x| x.id == s.section)?;
                let k = section.points.iter().position(|p| *p == rest.at)?;
                s.clamps.get(k).copied()
            });
            if let (Some(post), Some(now)) = (post, now)
                && let Some(m) = ohl_line::post::deflection::shifted(
                    line,
                    structure,
                    &wire.label,
                    now,
                    rest.force,
                )
            {
                let place = Place {
                    structure: &structure.id,
                    label: &post.top,
                    at: wire.position,
                };
                sums.add_couple(place, m, &source);
            }
        }
    }
    own_pull.add_with(line, library, w, &case.name, solved.iter(), &known);
    unheld::add(&mut sums, w, &solved, &missing, &mut failed);
    if span_of.is_some() {
        for l in sums.all() {
            l.broken_span = span_of;
        }
    }
    add_span_pulls(&mut sums, &pulls);
    let (at, parts) = sums.done();
    (at, failed, missing, parts)
}

/// Adds the fixed post insulators' own loads (decided 2026-11-14): their
/// weight and the wind on them (the line's, across it at the structure, its
/// local factor — as on the strings), with the case's ice on those that give
/// their ice diameter (2026-12-26), at their middle: the load of their base
/// point with that lever. (A hinged post is a member of its assembly: its
/// weight and wind are the solve's.)
fn fixed_posts(sums: &mut Sums, w: &WeatherCase, failed: &mut Vec<String>) {
    let line = sums.line;
    for structure in &line.structures {
        for x in structure.strings.iter().filter(|x| x.post && !x.hinged) {
            // Its assembly missing from the library (what it holds is
            // refused by the solves): its own weight and wind not known.
            if let Some(i) = x.insulator.as_deref().filter(|i| {
                !i.is_empty() && x.stiffness.is_none() && (x.weight == 0.0 || x.wind_area == 0.0)
            }) {
                failed.push(format!(
                    "post {} of structure {}: its insulator assembly \"{i}\" is not in the \
                     insulator library, so its own weight and the wind on it are not known",
                    x.label, structure.id
                ));
                continue;
            }
            let Some((middle, f)) = ohl_line::post::own_load(line, structure, x, w) else {
                continue;
            };
            if f.iter().all(|v| *v == 0.0) {
                continue;
            }
            let place = Place {
                structure: &structure.id,
                label: &x.top,
                at: middle,
            };
            sums.add(place, f, &[], &LoadSource::Post(x.label.clone()));
        }
    }
}

/// The loads at the points of a line as they are summed, and at the
/// structures `apart` also by what they come from.
struct Sums<'a> {
    line: &'a Line,
    case: &'a LoadCase,
    /// (structure, point) → load.
    at: ByPoint,
    apart: Option<&'a std::collections::BTreeSet<String>>,
    /// Per source, in the order they came, its share.
    parts: BTreeMap<LoadSource, (usize, ByPoint)>,
}

impl Sums<'_> {
    /// `f` on the loads, and on the share of `source` where `structure` is
    /// kept apart.
    fn each(&mut self, structure: &str, source: &LoadSource, f: impl Fn(&mut ByPoint)) {
        f(&mut self.at);
        if self.apart.is_some_and(|a| a.contains(structure)) {
            let n = self.parts.len();
            let part = self.parts.entry(source.clone());
            f(&mut part.or_insert_with(|| (n, BTreeMap::new())).1);
        }
    }

    /// [`add`] from `source`.
    fn add(&mut self, place: Place, f: Point, sets: &[u32], source: &LoadSource) {
        let (line, case, name) = (self.line, self.case, source.name());
        self.each(place.structure, source, |at| {
            add(at, line, case, place, f, sets, &name);
        });
    }

    /// [`add_couple`] from `source`.
    fn add_couple(&mut self, place: Place, m: Point, source: &LoadSource) {
        let (line, case, name) = (self.line, self.case, source.name());
        self.each(place.structure, source, |at| {
            add_couple(at, line, case, place, m, &name);
        });
    }

    /// Every load, the shares too.
    fn all(&mut self) -> impl Iterator<Item = &mut AttachmentLoad> {
        let shares = self.parts.values_mut().flat_map(|p| p.1.values_mut());
        self.at.values_mut().chain(shares)
    }

    /// The loads, and the shares in the order their sources came.
    fn done(self) -> (ByPoint, Vec<PartLoads>) {
        let mut parts: Vec<(LoadSource, (usize, ByPoint))> = self.parts.into_iter().collect();
        parts.sort_by_key(|p| p.1.0);
        let parts = (parts.into_iter())
            .filter(|p| !p.1.1.is_empty())
            .map(|(source, (_, at))| PartLoads {
                span: None,
                source,
                loads: at.into_values().collect(),
            })
            .collect();
        (self.at, parts)
    }
}

/// What the jumpers put on a hinged post's clamp where no section ends
/// (their sums, the whole bundle's; 2026-11-15).
struct HingedTop {
    /// The clamp's section point's set.
    set: u32,
    force: Point,
    moment: Point,
    /// A pivoting post as it settled with its jumpers.
    pivot: Option<ohl_line::post::PivotTurn>,
    jumpers: Vec<String>,
}

/// The spans' horizontal pulls on one section point's clamp, for
/// [`AttachmentLoad::pull_back`] and [`AttachmentLoad::pull_ahead`].
struct PointPulls {
    /// The section (its number in the line).
    section: usize,
    structure: String,
    /// The section point's set.
    set: u32,
    /// The sets hanging on the same strings.
    sets: Vec<u32>,
    /// The structure points the section reports its loads at there (none:
    /// another section sharing the strings reports them).
    labels: Vec<String>,
    /// Back, ahead: line axes (x, y), N.
    pulls: [[f64; 2]; 2],
    /// The vertical parts of the same spans.
    verticals: Vec<SpanVertical>,
}

/// The vertical part (down) of the end pull of the span before section
/// point `k` of `shape` (`section` solved in `w`, `breaks` broken) and of
/// the span after it.
fn span_verticals(
    shape: &ohl_line::solve::SectionShape,
    k: usize,
    section: &ohl_line::Section,
    library: &ohl_cables::Library,
    w: &WeatherCase,
    breaks: &[Break],
) -> Vec<SpanVertical> {
    // (Solved: its cable is there.)
    let Some(cable) = library.get(&section.cable) else {
        return Vec::new();
    };
    [(k.checked_sub(1), 1), (Some(k), 0)]
        .into_iter()
        .filter_map(|(span, end)| {
            let span = span?;
            Some(SpanVertical {
                section: shape.section.clone(),
                span,
                vertical: -shape.spans.get(span)?.end_pulls[end][2],
                per_metre: span_per_metre(section, cable, w, span, breaks),
                wind: section.case_span(span).map_or(1.0, |x| x.wind),
            })
        })
        .collect()
}

/// The horizontal pull on the clamp of section point `k` of `shape` from
/// the span before it and from the span after it (back, ahead; line axes
/// x, y; N, the whole bundle's): of each span's end pull
/// (`ohl_line::solve::SpanShape::end_pulls`) the part along the span in
/// plan, clamp to clamp — the wind across the span and the vertical load
/// are not in it. A section end has one side only (the other zero); a
/// broken span pulls nothing.
fn span_pulls(shape: &ohl_line::solve::SectionShape, k: usize) -> [[f64; 2]; 2] {
    let along = |pull: Point, here: Point, there: Point| {
        let d = [there[0] - here[0], there[1] - here[1]];
        let n = d[0].hypot(d[1]);
        if n <= 0.0 {
            return [0.0; 2];
        }
        let u = [d[0] / n, d[1] / n];
        let size = pull[0] * u[0] + pull[1] * u[1];
        [size * u[0], size * u[1]]
    };
    let clamp = |i: usize| shape.clamps.get(i).copied();
    let back = k
        .checked_sub(1)
        .and_then(|b| Some((shape.spans.get(b)?, clamp(k)?, clamp(b)?)))
        .map_or([0.0; 2], |(span, here, there)| {
            along(span.end_pulls[1], here, there)
        });
    let ahead = shape
        .spans
        .get(k)
        .and_then(|span| Some((span, clamp(k)?, clamp(k + 1)?)))
        .map_or([0.0; 2], |(span, here, there)| {
            along(span.end_pulls[0], here, there)
        });
    [back, ahead]
}

/// Puts the spans' pulls on the loads of the points holding their clamps
/// ([`AttachmentLoad::pull_back`], [`AttachmentLoad::pull_ahead`]; in the
/// structure's axes): each clamp's shared equally between the structure
/// points its section reports its loads at, or — a section sharing its
/// strings with one that reports them (a TAK) — between that one's. The
/// same pulls are kept per wire set of the clamp's section point
/// ([`AttachmentLoad::pulls_by_set`]), with the same shares.
fn add_span_pulls(sums: &mut Sums, pulls: &[PointPulls]) {
    let line = sums.line;
    for p in pulls {
        // The one reporting its loads.
        let by = if p.labels.is_empty() {
            pulls
                .iter()
                .find(|o| {
                    o.structure == p.structure && !o.labels.is_empty() && o.sets.contains(&p.set)
                })
                .unwrap_or(p)
        } else {
            p
        };
        if sums.apart.is_none() {
            add_point_pulls(&mut sums.at, line, p, &by.labels);
        } else {
            let source = LoadSource::Section(line.sections[by.section].id.clone());
            sums.each(&p.structure, &source, |at| {
                add_point_pulls(at, line, p, &by.labels);
            });
        }
    }
}

/// [`add_span_pulls`] of one point: `labels` the structure points its loads
/// are reported at.
fn add_point_pulls(at: &mut ByPoint, line: &Line, p: &PointPulls, labels: &[String]) {
    let (right, ahead) = axes(
        line.structure(&p.structure)
            .map_or(0.0, |s| s.orientation_deg),
    );
    let share = 1.0 / labels.len().max(1) as f64;
    for label in labels {
        // A post's load stands at its lever, under a key of its own.
        let key = (p.structure.clone(), label.clone());
        let e = if at.contains_key(&key) {
            at.get_mut(&key)
        } else {
            at.range_mut((p.structure.clone(), String::new())..)
                .take_while(|((s, _), _)| *s == p.structure)
                .map(|(_, l)| l)
                .find(|l| {
                    l.point == *label && p.verticals.iter().any(|v| l.sections.contains(&v.section))
                })
        };
        if let Some(e) = e {
            e.span_verticals
                .extend(p.verticals.iter().map(|v| SpanVertical {
                    vertical: share * v.vertical,
                    ..v.clone()
                }));
        }
        if p.pulls == [[0.0; 2]; 2] {
            continue;
        }
        let Some(e) = at.get_mut(&(p.structure.clone(), label.clone())) else {
            continue;
        };
        // In the structure's axes, this point's share.
        let local = |f: [f64; 2]| {
            [
                share * (f[0] * right[0] + f[1] * right[1]),
                share * (f[0] * ahead[0] + f[1] * ahead[1]),
            ]
        };
        let (back, forward) = (local(p.pulls[0]), local(p.pulls[1]));
        let of_set = set_pulls(&mut e.pulls_by_set, p.set);
        for i in 0..2 {
            e.pull_back[i] += back[i];
            e.pull_ahead[i] += forward[i];
            of_set.back[i] += back[i];
            of_set.ahead[i] += forward[i];
        }
    }
}

/// A point of a structure a load acts at.
#[derive(Clone, Copy)]
struct Place<'a> {
    structure: &'a str,
    label: &'a str,
    at: Point,
}

/// What the loads at point `label` with this lever are summed under.
fn point_key(label: &str, lever: [f64; 3]) -> String {
    if lever == [0.0; 3] {
        return label.to_owned();
    }
    let [x, y, z] = lever;
    format!("{label} @{x:.3},{y:.3},{z:.3}")
}

/// Adds force `f` (line axes, N, unfactored) at a point of a structure,
/// from `source` (a section or a jumper) and the wires of `sets`.
fn add(
    loads: &mut ByPoint,
    line: &Line,
    case: &LoadCase,
    place: Place,
    f: Point,
    sets: &[u32],
    source: &str,
) -> (String, String) {
    let structure = line.structure(place.structure);
    let (right, ahead) = axes(structure.map_or(0.0, |s| s.orientation_deg));
    // Acting away from its structure point (a post's top, its middle): a
    // load of its own with its lever, so the analysis takes its moment.
    let lever = structure
        .and_then(|s| Some((s.orientation_deg, s.point(place.label)?.position)))
        .map(|(o, q)| {
            let d = [0, 1, 2].map(|k| place.at[k] - q[k]);
            ohl_line::links::to_structure_axes(o, d)
        })
        .filter(|d| d.iter().map(|x| x * x).sum::<f64>().sqrt() > 1e-3)
        .unwrap_or([0.0; 3]);
    let label = if lever == [0.0; 3] {
        place.label.to_owned()
    } else {
        format!(
            "{} (post, {:.2} m)",
            place.label,
            lever.iter().map(|x| x * x).sum::<f64>().sqrt()
        )
    };
    let key = (place.structure.to_owned(), point_key(place.label, lever));
    let e = loads.entry(key.clone()).or_insert_with(|| AttachmentLoad {
        structure: place.structure.to_owned(),
        point: place.label.to_owned(),
        label,
        lever,
        sets: Vec::new(),
        sections: Vec::new(),
        at: place.at,
        force: [0.0; 3],
        local: [0.0; 3],
        factored: [0.0; 3],
        broken_span: None,
        pull_back: [0.0; 2],
        pull_ahead: [0.0; 2],
        pulls_by_set: Vec::new(),
        span_verticals: Vec::new(),
        couple: [0.0; 3],
        couple_factored: [0.0; 3],
    });
    if !source.is_empty() && !e.sections.iter().any(|s| s == source) {
        e.sections.push(source.to_owned());
    }
    for set in sets {
        if !e.sets.contains(set) {
            e.sets.push(*set);
        }
    }
    for (sum, x) in e.force.iter_mut().zip(f) {
        *sum += x;
    }
    let local = [
        f[0] * right[0] + f[1] * right[1],
        f[0] * ahead[0] + f[1] * ahead[1],
        -f[2],
    ];
    let factors = [case.transverse, case.longitudinal, case.vertical];
    for i in 0..3 {
        e.local[i] += local[i];
        e.factored[i] += local[i] * factors[i];
    }
    key
}

/// Adds moment `m` (line axes, N·m, unfactored) on a point of a structure
/// acting at `place.at` ([`AttachmentLoad::couple`]), from `source`.
fn add_couple(
    loads: &mut ByPoint,
    line: &Line,
    case: &LoadCase,
    place: Place,
    m: Point,
    source: &str,
) {
    let o = line
        .structure(place.structure)
        .map_or(0.0, |s| s.orientation_deg);
    let key = add(loads, line, case, place, [0.0; 3], &[], source);
    let local = ohl_line::links::to_structure_axes(o, m);
    let factor = case.transverse.max(case.longitudinal).max(case.vertical);
    if let Some(e) = loads.get_mut(&key) {
        for (i, m) in local.iter().enumerate() {
            e.couple[i] += m;
            e.couple_factored[i] += m * factor;
        }
    }
}

/// Adds the wind on the structures themselves to `results`: for every
/// structure whose type gives wind bands (`[[wind.band]]`), one load per
/// band — the structures' wind pressure of the load case × drag × area,
/// from the case's direction for the bodies (by default the wires':
/// across from their side, or at an angle), at the band's
/// mid-height on the structure's centre line — without a point, labelled
/// "wind on the structure". Factored by the structures' wind factor. Both
/// are [`LoadCase::structure_wind`]: the case's `[case.structure]` values
/// where given, else the weather case's pressure and the transverse
/// factor (as before).
///
/// A structure standing on a height extension stands its `dz` higher:
/// the bands (heights above the ground of the structure as written) rise
/// by `dz` with it — the rule of the structure application's results.
/// The force does not change (the pressure is the weather case's, the
/// same at every height); the extension's own piece below the feet has
/// no band (its members take the member wind of the `fe` check).
///
/// Version 4: the wind blows from the case's direction
/// ([`BodyWind::direction`]): along the line, or at an angle to it, the
/// band's force has a longitudinal part. A band holds one area (the area
/// facing a wind across the line); a wind from another direction takes
/// that same area, all along the direction it blows (|F| = q·c·A) —
/// an approximation, not on the safe side where the structure shows
/// more area along the line (crossarms seen in full; theory: Structure
/// wind). With [`LoadCase::use_local`] the pressure is times the
/// structure's local `wind_static`. A structure not taking the case
/// (its groups, `ohl_line::Line::case_sets`) gets none.
pub fn add_structure_wind(
    results: &mut [CaseLoads],
    line: &Line,
    types: &ohl_structures::StructureLibrary,
    weather: &[WeatherCase],
) {
    let read = route_types::reading_types(line);
    let line = &*read;
    let sets = line.case_sets();
    for r in results {
        let Some(w) = weather.iter().find(|w| w.name == r.case.weather) else {
            continue;
        };
        if r.case.structure_wind(w).pressure <= 0.0 {
            continue;
        }
        for s in &line.structures {
            if !sets.takes(&s.id, r.case.set_name()) {
                continue;
            }
            // A wind relative to the line, in a turned structure's axes.
            let turned = r.case.in_structure_axes(w, line, s);
            let body = turned
                .as_ref()
                .unwrap_or(&r.case)
                .structure_wind_at(w, Some(s));
            let q = body.pressure;
            let [tx, ty] = body.towards_xy();
            let Some(t) = s.structure_type.as_deref().and_then(|t| types.get(t)) else {
                continue;
            };
            let Some(bands) = t.wind.as_ref() else {
                continue;
            };
            let dz = s
                .extension
                .as_deref()
                .and_then(|e| t.extension(e))
                .map_or(0.0, |e| e.dz.si());
            let (right, ahead) = axes(s.orientation_deg);
            for b in &bands.bands {
                let (from, to) = (b.from.si() + dz, b.to.si() + dz);
                // Along where it blows (wind from the right: towards −x).
                let f = q * b.drag * b.area.si();
                let local = [f * tx, f * ty, 0.0];
                r.loads.push(AttachmentLoad {
                    structure: s.id.clone(),
                    point: String::new(),
                    // With a part along the line: the band's one area (the
                    // one across) — said not on the safe side (2026-11-08).
                    label: if body.has_longitudinal() {
                        format!(
                            "wind on the structure ({from}–{to} m; NOT ON THE SAFE SIDE: the \
                             band's area across the line taken for a wind with a part along it; \
                             the area along the line can be larger, so this wind can be too \
                             small; a structure model gives the wind per direction)"
                        )
                    } else {
                        format!("wind on the structure ({from}–{to} m)")
                    },
                    sets: Vec::new(),
                    sections: Vec::new(),
                    at: [
                        s.position[0],
                        s.position[1],
                        s.position[2] + 0.5 * (from + to),
                    ],
                    force: [
                        local[0] * right[0] + local[1] * ahead[0],
                        local[0] * right[1] + local[1] * ahead[1],
                        0.0,
                    ],
                    local,
                    factored: [local[0] * body.factor, local[1] * body.factor, 0.0],

                    broken_span: None,
                    pull_back: [0.0; 2],
                    pull_ahead: [0.0; 2],
                    pulls_by_set: Vec::new(),
                    span_verticals: Vec::new(),
                    lever: [0.0; 3],
                    couple: [0.0; 3],
                    couple_factored: [0.0; 3],
                });
            }
        }
    }
}

/// The loads as CSV (one row per load case and point; forces in N):
/// `case,structure,point,label,sets,x,y,z,transverse,longitudinal,
/// vertical,factored_transverse,factored_longitudinal,factored_vertical,
/// broken_span,factored_moment_transverse,factored_moment_longitudinal,
/// factored_moment_vertical` (`sets` separated by spaces; `broken_span`: in
/// a broken-wire case the broken span giving each component, transverse
/// longitudinal vertical, separated by spaces — the same three for one
/// span; empty otherwise; the factored moments, N·m, about the point in
/// the structure's axes, of a load acting away from it — a post
/// insulator's, with a jumper's moment on its clamp — 0 for the others;
/// 2026-11-14, columns added at the end).
pub fn to_csv(results: &[CaseLoads]) -> String {
    let mut out = String::from(
        "case,structure,point,label,sets,x,y,z,transverse,longitudinal,vertical,\
         factored_transverse,factored_longitudinal,factored_vertical,broken_span,\
         factored_moment_transverse,factored_moment_longitudinal,factored_moment_vertical\n",
    );
    let quote = ohl_core::text::csv_field;
    for r in results {
        for l in &r.loads {
            let moment = capacity::lever_moment(l);
            let _ = writeln!(
                out,
                "{},{},{},{},{},{:.3},{:.3},{:.3},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{},{:.1},{:.1},{:.1}",
                quote(&r.case.name),
                quote(&l.structure),
                quote(&l.point),
                quote(&l.label),
                l.sets
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(" "),
                l.at[0],
                l.at[1],
                l.at[2],
                l.local[0],
                l.local[1],
                l.local[2],
                l.factored[0],
                l.factored[1],
                l.factored[2],
                l.broken_span
                    .map_or(String::new(), |k| format!("{} {} {}", k[0], k[1], k[2])),
                moment[0],
                moment[1],
                moment[2],
            );
        }
    }
    out
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod broken_tests;

#[cfg(test)]
mod default_tests;

#[cfg(test)]
mod each_set_tests;
#[cfg(test)]
mod route_jumper_tests;

#[cfg(test)]
mod not_safe_tests;

#[cfg(test)]
mod v4_tests;

#[cfg(test)]
mod direction_tests;

#[cfg(test)]
mod local_tests;

#[cfg(test)]
mod post_tests;

#[cfg(test)]
mod balance_tests;
#[cfg(test)]
mod pull_tests;
#[cfg(test)]
mod string_wind_tests;
#[cfg(test)]
mod two_jumpers_tests;
#[cfg(test)]
mod unheld_tests;

#[cfg(test)]
mod kept_moment_tests;
#[cfg(test)]
mod level_tests;

#[cfg(test)]
mod feet_tests;
#[cfg(test)]
mod legs_tests;
#[cfg(test)]
mod reference_each_tests;
#[cfg(test)]
mod reference_tests;
#[cfg(test)]
mod route_types_tests;
#[cfg(test)]
mod span_tests;
#[cfg(test)]
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;
