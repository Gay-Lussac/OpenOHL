// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Line data model: structures with their strings, wire sections.
//!
//! A [`Line`] is stored as JSON (`*.ohl.json`, the open exchange format of
//! ADR-0004). Coordinates are numbers in metres in the line's coordinate
//! reference system (`crs`, e.g. `"EPSG:2056"`); x east, y north, z up.
//!
//! - [`Structure`]: a tower or pole with what hangs on it, given
//!   explicitly ([`assembly`]): **points** on the structure, **strings**
//!   from a point or another string's wire point to a wire point, and
//!   **wire points** — those with a **set** number are where wires end. A
//!   V-string is two strings to one wire point; strings hang from strings
//!   (a V with a string below, a TAK).
//! - [`Section`]: one wire (or bundle) strung through wire points (structure
//!   and set), with its cable and stringing. Spans are between consecutive
//!   points.
//!
//! - [`Jumper`]: a slack cable joining two wire points — the ends of two
//!   sections at a dead-end, or a tap from a branch to a through wire —
//!   optionally held by a support string, or by support clamps on a
//!   structure's strings ([`JumperClamp`]); solved by [`jumper`].
//!
//! [`solve`] turns a section into a finite-element model (exact catenary
//! elements, insulator strings) and solves it in any weather state.

pub mod assembly;
pub mod bimetallic;
pub mod bundles;
pub mod circuits;
pub mod condition;
pub mod diff;
pub mod electrical;
pub mod export;
pub mod feet;
pub mod finite;
pub mod groups;
pub mod incremental;
pub mod index;
pub mod insulator_ice;
pub mod jumper;
pub mod legacy;
pub mod library;
#[cfg(test)]
mod link_tests;
pub mod links;
pub mod local;
pub mod lookups;
pub mod objects;
pub mod parameters;
pub mod part;
pub mod post;
pub mod reference;
pub mod reverse;
mod rod;
pub mod route;
pub mod route_libraries;
pub mod sagging;
pub mod solve;
pub mod staking;
pub mod stationing;
pub mod validate;
#[cfg(test)]
mod validate_reference;
#[cfg(test)]
mod validate_tests;
pub mod wind;

pub use bimetallic::bimetallic_notes;
pub use groups::{CaseSet, CaseSets, CaseWhy, Facts, Given, GroupRules, GroupWhy, StructureGroup};
pub use objects::{
    Axis, ClampFor, LineObject, ObjectKind, ObjectLibrary, ObjectType, Shape, SpreadObject,
    TypeKind,
};

pub use assembly::{
    AttachmentV1, InsulatorString, StringLimits, StructurePoint, Swing, WirePoint, swing,
};
pub use route::{
    Alignment, AlignmentPoint, AlignmentView, NEAR_ALIGNMENT, OldPoint, Route, Station,
};
pub use stationing::{StationEquation, Stationing};

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use legacy::{SpanLoad, SpreadLoad};

/// File format identifier.
pub const LINE_FILE_FORMAT: &str = "ohl-line";
/// Latest line file version: 27 adds what a string's ratings are (a
/// string's `ratings`: `"failing_load"` or `"design_value"`,
/// [`InsulatorString::ratings`]; decided 2026-12-08), written only by a
/// line that states one (else 26 or older, [`Line::to_json`]: an older
/// program must not read a design value as a failing load and divide it
/// again — nor the other way round); 26 adds the
/// sections' display settings (a section's `display_cases` by name and
/// `display_temperature_c`: [`Section::display_cases`]; decided
/// 2026-12-06), written only by a line that has one (else 25 or older,
/// [`Line::to_json`]: an older program refuses the unknown fields); 25
/// adds an alignment's start station and station equations
/// (`start_station`, `station_equations`: [`Alignment`]; roadmap O35,
/// 2026-12-06), written only by a line that has one (else 24 or older,
/// [`Line::to_json`]); 24 adds the reference state of the
/// structures with each section in its own case (`reference.each_section`,
/// the state's `sections` and `structure_cases`, its fingerprint's
/// `cases`: [`reference::StructureReference::each_section`]; decided
/// 2026-11-29), written only by a line that has it (else 23 or older,
/// [`Line::to_json`]: an older program must not read such a reference as
/// one weather case); 23 adds the measured movements of a placed
/// structure's feet (`foot_movements`, [`feet::FootMovements`]; decided
/// 2026-11-16), written only by a line that has some (else 22 or older,
/// [`Line::to_json`]: an older program must not read such a line with
/// its structures as designed); 22 adds the reference case of the
/// structures and the state solved in it (`reference`,
/// [`reference::StructureReference`]; plan of 2026-11-15, phase 5b),
/// written only by a line that has one (else 21 or older,
/// [`Line::to_json`]); 21 adds the structures in the wire solve
/// (`solver.structures`: rigid, linear or full — the calculation level of
/// the checks that take it, [`StructuresInSolve`]; plan of 2026-11-15,
/// phase 5), written only by a line that is not rigid (else 20 or older,
/// [`Line::to_json`]: an older program must not read such a line as
/// rigid); 20 adds the calculation options of a wind
/// at an angle on the wires (`solver.wind`: the law and the friction
/// along the wire, [`wind::WireWindOptions`]; decided 2026-11-15), written
/// only by a line that changes them (else 19 or older, [`Line::to_json`]);
/// 19 adds a hinged post's hinge friction (a
/// string's `hinge_friction_nm`: [`InsulatorString::hinge_friction_nm`];
/// decided 2026-11-15), written only by a line that has one (else 18 or
/// older, [`Line::to_json`]: an older program must not read such a post as
/// frictionless); 18 adds the structure groups (`structure_groups`:
/// [`StructureGroup`], which load cases each structure takes; decided
/// 2026-11-15) and, the same unreleased raise, a load case's own list (a
/// group's `load_case` and `excluded`, its `name` optional for it: the
/// Load cases form's Applies to), written only by a line that has one (else 17 or older,
/// [`Line::to_json`]: an older program must not read such a line and give
/// every structure every case); 17 adds the post insulators (a string's
/// `post`, `cantilever_load`, `exit_angle_deg`, `exit_direction_deg`:
/// [`InsulatorString`]; decided 2026-11-14; `hinged` in the same
/// unreleased raise), written only by a line that has one (else 16 or older, [`Line::to_json`]); 16 adds an object's tap or spacer clamp use
/// and one on each subconductor (`clamp_for`, `per_subconductor`:
/// [`LineObject`]; decided 2026-11-14), written only by a line that uses
/// them (else 15 or older, [`Line::to_json`]); 15 adds a system's highest operating voltage
/// and insulation level (`highest_voltage_kv`, `insulation_level`,
/// [`electrical::System`]; decided 2026-11-11) and a section's stringing
/// given in a final condition (`condition`: after creep or after load,
/// [`StrungAt`]) or by its catenary constant
/// (`kind = "catenary_constant"`, [`Stringing::CatenaryConstant`]; roadmap
/// O22 item 3, the same raise) and a constant horizontal force on a span
/// point's object (`force_across`, `force_along`,
/// [`LineObject::force_across`]; roadmap O22 item 7, the same raise) and
/// the time at high temperature of the creep-stretch criteria
/// (`creep_stretch.hot`, [`condition::CreepStretch::hot`]; roadmap O22
/// item 6, the same raise), written only by a line that uses one of them
/// (else 14 or older, [`Line::to_json`]: an older program must not read
/// such a stringing as an initial one); 14 adds a structure that takes no load case
/// (`no_load_cases`, [`Structure::no_load_cases`]; decided 2026-11-10),
/// written only by a line with one (else 13 or older, [`Line::to_json`]:
/// an older program must not read such a line and compute loads for that
/// structure); 13 adds a system's operating current
/// (`current_a`, [`electrical::System::current_a`]; decided 2026-11-04),
/// written only by a line with one (else 12 or older, [`Line::to_json`]);
/// 12 adds the torus among a string's own
/// volumes (`kind = "torus"`, `tube`: a grading ring; decided 2026-10-31),
/// written only by a line with one (else 11 or older, [`Line::to_json`]);
/// 11 adds the line's electrical settings
/// (`electrical`: soil resistivity, earth return method, the wires' height
/// in a span; [`electrical::ElectricalSettings`], roadmap O18, 2026-10-27),
/// written only when they are not the defaults (else 10 or older,
/// [`Line::to_json`]); 10 adds the in-the-blocks model of the line's
/// calculation options (`solver.blocks`, [`SolverOptions::blocks`], written
/// only when the simplified equal-H model is chosen; decision
/// 2026-10-25) and a jumper given by its tension (`tension`,
/// [`Jumper::tension`], the riser; the same raise), written only by a line
/// that uses one (else 9, 8 or 7, [`Line::to_json`]); 9 adds a section's local winds
/// (`wind_factors`, [`Section::wind_factors`]; roadmap O15, 2026-10-25)
/// and the broken-wire load cases sent to the structures
/// (`structure_loads.broken_cases`, [`StructureLoads::broken_cases`];
/// roadmap O9, the same raise), written only by a line that has some
/// (else 8 or 7, [`Line::to_json`]);
/// 8 adds a string's own volumes (`shapes`,
/// [`InsulatorString::shapes`]; roadmap O6, 2026-10-25), written only by a
/// line that has some (else 7, [`Line::to_json`]); 7 adds the optional `height_datum`
/// ([`HeightDatum`]), an attachment point's link to its joint (`joint`,
/// `offset`, `unlinked`: [`StructurePoint`]; 2026-10-21, the same unreleased
/// raise) and the circuits as objects (`circuits`: [`circuits::Circuit`];
/// 2026-10-21, the same raise); 6 adds a string's optional limits, not
/// checked by OpenOHL (`max_load`, `max_swing_deg`,
/// `max_swing_across_deg`, `max_swing_along_deg`: [`StringLimits`]); 5 writes a jumper's tap end as its `from` /
/// `to` ([`JumperEnd`]), its supports as points holding a held clamp
/// ([`objects::Hold`]) and a place with one key ([`SpanPlace`],
/// [`JumperPlace`]); 4 gave alignments points of their own, 3 routes with
/// alignments, 2 structures as points and strings. Older files are read
/// into the current form. 28 adds a route's own parameters
/// (`parameters` on a route: [`route::Route::parameters`],
/// [`parameters::Parameters`]; roadmap O17, the one country-wide model's
/// C3, decided 2026-12-09 and 2026-12-10), written only by a line with a
/// route carrying them (else 27 or older, [`Line::to_json`]: an older
/// program must not solve such a route's sections under the line's
/// criteria). 29 adds each leg's own leg extension on a placed structure
/// (`legs`: [`Structure::legs`]; roadmap O30.4 (a), decided 2026-12-13),
/// written only by a line with a structure choosing one (else 28 or
/// older: an older program refuses the file rather than model the legs
/// equal). 30 adds to the reference state what the weather of the creep
/// and load cases was (its fingerprint's `stretch`:
/// [`reference::ReferenceFingerprint::stretch`]; decided 2026-12-23),
/// written only by a line with such a state (else 29 or older: an older
/// program refuses the unknown field). 31 adds the foundation and the
/// ground of a placed structure (`foundation`: [`StructureFoundation`];
/// decided 2026-12-23), written only by a line with a structure that has
/// one (else 30 or older: an older program refuses the file rather than
/// drop the link unseen). 32 adds a fixed post insulator's ice diameter
/// (`ice_diameter`: [`InsulatorString::ice_diameter`]; 2026-12-26), written
/// only by a line with a string giving one (else 31 or older: an older
/// program refuses the file rather than leave the post's ice out unsaid).
/// 33 adds a fixed post insulator's deflection (`deflection`:
/// [`InsulatorString::deflection`]; 2026-12-28), written only by a line with a
/// string giving one (else 32 or older: an older program refuses the file
/// rather than take the post as rigid unsaid).
pub const LINE_FILE_VERSION: u32 = 33;

/// The version before a fixed post's deflection (`deflection`; 2026-12-28):
/// what a line without one is written as (when a post gives its ice diameter).
const BEFORE_DEFLECTION_VERSION: u32 = 32;

/// The version before a fixed post's ice diameter (`ice_diameter`;
/// 2026-12-26): what a line without one is written as (when a structure has a
/// foundation or its ground).
const BEFORE_ICE_DIAMETER_VERSION: u32 = 31;

/// The longest span worked out, m in the plan (100 km, 2026-12-24; the
/// longest built are some 5 km): what lies farther apart is a typing error
/// in a coordinate, and is said as one instead of solved.
pub const LONGEST_SPAN: f64 = 1e5;

/// The version before the foundation and the ground of a structure
/// (`foundation`; decided 2026-12-23): what a line without them is written
/// as (when its reference state says what the weather of the creep and
/// load cases was).
const BEFORE_FOUNDATIONS_VERSION: u32 = 30;

/// The version before the weather of the creep and load cases in a
/// reference state (decided 2026-12-23): what a line without it is written
/// as (when a structure chooses its legs).
const BEFORE_STRETCH_VERSION: u32 = 29;

/// The version before each leg's own leg extension (`legs` on a
/// structure; decided 2026-12-13): what a line without them is written as
/// (when a route carries its own parameters).
const BEFORE_LEGS_VERSION: u32 = 28;

/// The version before a route's own parameters (`parameters` on a route;
/// decided 2026-12-10): what a line without them is written as (when it
/// has a string's ratings).
const BEFORE_ROUTE_PARAMETERS_VERSION: u32 = 27;

/// The version before what a string's ratings are (`ratings`; decided
/// 2026-12-08): what a line without them is written as (when it has a
/// section's display settings).
const BEFORE_RATINGS_VERSION: u32 = 26;

/// The version before the sections' display settings
/// (`display_cases`, `display_temperature_c`; decided 2026-12-06): what a
/// line without them is written as (when it has an alignment's start
/// station or station equations).
const BEFORE_DISPLAY_VERSION: u32 = 25;

/// The version before an alignment's start station and station equations
/// (roadmap O35): what a line without them is written as (when it has a
/// reference state with each section in its own case).
const BEFORE_STATIONING_VERSION: u32 = 24;

/// The version before the reference state with each section in its own
/// case (`reference.each_section`; decided 2026-11-29): what a line
/// without it is written as (when it has foot movements).
const BEFORE_OWN_CASES_VERSION: u32 = 23;

/// The version before the foot movements (`foot_movements`; decided
/// 2026-11-16): what a line without them is written as (when it has a
/// reference case).
const BEFORE_FEET_VERSION: u32 = 22;

/// The version before the reference case of the structures
/// (`reference`; plan of 2026-11-15, phase 5b): what a line without one
/// is written as (when its structures are not rigid in the wire solve).
const BEFORE_REFERENCE_VERSION: u32 = 21;

/// The version before the structures in the wire solve
/// (`solver.structures`, the calculation level; plan of 2026-11-15, phase
/// 5): what a line without them is written as (when it has the oblique-wind
/// options).
const BEFORE_STRUCTURES_VERSION: u32 = 20;

/// The version before the oblique-wind options (`solver.wind`; decided
/// 2026-11-15): what a line without them is written as (when it has a
/// hinge friction).
const BEFORE_WIND_OPTIONS_VERSION: u32 = 19;

/// The version before a hinged post's hinge friction (`hinge_friction_nm`;
/// decided 2026-11-15): what a line without one is written as (when it has
/// structure groups).
const BEFORE_HINGE_FRICTION_VERSION: u32 = 18;

/// The version before the structure groups (`structure_groups`; decided
/// 2026-11-15): what a line without them is written as (when it has a post
/// insulator).
const BEFORE_GROUPS_VERSION: u32 = 17;

/// The version before the post insulators (`post`, `cantilever_load`,
/// `exit_angle_deg`, `exit_direction_deg` on a string; decided 2026-11-14):
/// what a line without them is written as.
const BEFORE_POST_VERSION: u32 = 16;

/// The version before an object's tap or spacer clamp use and one on each
/// subconductor (`clamp_for`, `per_subconductor`: [`LineObject`]; decided
/// 2026-11-14): what a line without them is written as.
const BEFORE_CLAMP_FOR_VERSION: u32 = 15;

/// The version before a system's highest operating voltage and insulation
/// level, and before a stringing in a final condition or by catenary
/// constant: what a line without them is written as (when a structure
/// takes no load case).
const BEFORE_SYSTEM_VOLTAGES_VERSION: u32 = 14;

/// The version before a structure taking no load case: what a line
/// without one is written as (when a system has an operating current).
const BEFORE_NO_LOAD_CASES_VERSION: u32 = 13;

/// The version before the systems' operating current: what a line
/// without one is written as (when it has a torus).
const BEFORE_CURRENT_VERSION: u32 = 12;

/// The version before the torus: what a line without one is written as
/// (when it has electrical settings).
const BEFORE_TORUS_VERSION: u32 = 11;

/// The version before the electrical settings: what a line without them
/// is written as (when it has the in-the-blocks option or a jumper given
/// by its tension).
const BEFORE_ELECTRICAL_VERSION: u32 = 10;

/// The version before the in-the-blocks option and the jumpers given by
/// their tension: what a line without them is written as (when it has
/// local winds).
const BEFORE_SHEAVES_VERSION: u32 = 9;

/// The version before the local winds: what a line without them is
/// written as (when it has strings' own volumes).
const BEFORE_WIND_FACTORS_VERSION: u32 = 8;

/// The version before the strings' own volumes: what a line without them
/// (and without local winds) is written as.
const BEFORE_SHAPES_VERSION: u32 = 7;

fn default_format() -> String {
    LINE_FILE_FORMAT.to_owned()
}

/// A file without a version is of the first one.
fn default_version() -> u32 {
    1
}

/// A point in the line's coordinate system, metres.
pub type Point = [f64; 3];

/// A transmission or distribution line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    /// `"ohl-line"`.
    #[serde(default = "default_format")]
    pub format: String,
    /// Format version.
    #[serde(default = "default_version")]
    pub version: u32,
    /// Line name.
    pub name: String,
    /// Coordinate reference system, e.g. `"EPSG:2056"` (informative).
    #[serde(default)]
    pub crs: String,
    /// The heights' vertical datum, e.g. `LN02` with EPSG:5728 (version
    /// 7; none: not given — the sheets then take the vertical part of
    /// `crs`, else their template's text for an empty field).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_datum: Option<HeightDatum>,
    /// Files of version 2 and before: the line's own alignment, used when
    /// it had no routes ([`Line::upgrade_routes`] makes it the route and
    /// alignment `main`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alignment: Vec<OldPoint>,
    /// Routes: paths of the line, each made of alignments; see [`route`].
    #[serde(default)]
    pub routes: Vec<Route>,
    /// Alignments, in their order along their routes; each belongs to
    /// one route and goes through alignment points, by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alignments: Vec<Alignment>,
    /// Alignment points (PIs), each on any number of alignments (none:
    /// placed, not used by an alignment yet).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alignment_points: Vec<AlignmentPoint>,
    /// Structures.
    pub structures: Vec<Structure>,
    /// Wire sections.
    pub sections: Vec<Section>,
    /// Jumpers between attachment points.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jumpers: Vec<Jumper>,
    /// Interphase spacers: strings between two conductors in a span,
    /// clamped at span points ([`Spacer`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spacers: Vec<Spacer>,
    /// Electrical systems (phases or poles with their voltage); sections
    /// refer to them ([`electrical`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub systems: Vec<electrical::System>,
    /// Circuits: named groups of conductor paths, defined by the user
    /// (version 7, 2026-10-21); a section's `circuit_name` says which it is
    /// in ([`circuits`]). Files before: one circuit per name found on the
    /// sections ([`Line::adopt_circuits`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub circuits: Vec<circuits::Circuit>,
    /// Display settings (phase colours).
    #[serde(default, skip_serializing_if = "Display::is_default")]
    pub display: Display,
    /// Weather cases for the permanent stretch due to creep and load
    /// (Criteria › Creep-Stretch), by name.
    #[serde(default, skip_serializing_if = "condition::CreepStretch::is_empty")]
    pub creep_stretch: condition::CreepStretch,
    /// What the outer strands of its bimetallic cables do above the
    /// transition temperature, for the cables whose wire library entry
    /// does not say (Criteria › Bimetallic conductor model).
    #[serde(
        default,
        skip_serializing_if = "ohl_cables::BimetallicModel::is_default"
    )]
    pub bimetallic: ohl_cables::BimetallicModel,
    /// How the calculations are done (Criteria › Calculation options).
    #[serde(default, skip_serializing_if = "SolverOptions::is_default")]
    pub solver: SolverOptions,
    /// The project's default values (Criteria › Default values): what new
    /// objects start with.
    #[serde(default, skip_serializing_if = "Defaults::is_default")]
    pub defaults: Defaults,
    /// The ends of electrical circuits (conductor paths) that are starts
    /// (power flows in); a circuit none of whose ends is listed runs along
    /// the line, from its end that comes first ([`electrical::circuits`]).
    /// The roles order its sections and jumpers; nothing physical depends
    /// on them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub circuit_starts: Vec<SectionPoint>,
    /// The settings of Line › Criteria › Loads for structures of before
    /// 2026-11-15, kept as read: the weather cases sent, the wires'
    /// condition, the broken-wire cases sent (no longer used:
    /// [`Line::unused_structure_loads_note`]) and the types' load case sets
    /// (read into [`Line::structure_groups`]).
    #[serde(default, skip_serializing_if = "StructureLoads::is_default")]
    pub structure_loads: StructureLoads,
    /// The structure groups (decided 2026-11-15; line file version 18):
    /// which load cases of the library each structure takes — the union of
    /// its groups' ([`Line::case_sets`]; in no group: every case).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub structure_groups: Vec<StructureGroup>,
    /// Electrical settings: soil resistivity, earth return method, the
    /// wires' height in a span (line file version 11 when not the
    /// defaults; [`electrical::ElectricalSettings`]).
    #[serde(
        default,
        skip_serializing_if = "electrical::ElectricalSettings::is_default"
    )]
    pub electrical: electrical::ElectricalSettings,
    /// The reference case of the structures and the state solved in it
    /// (plan of 2026-11-15, phase 5b; line file version 22 when set,
    /// [`mod@reference`]): the level-2 solves take the structures as
    /// deflected there while it is current. None: as drawn (as before).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<reference::StructureReference>,
    /// The structures with their measured foot movements alone
    /// ([`Structure::foot_movements`]; decided 2026-11-16): solved without
    /// loads by the program that checks the reference state
    /// (`ohl_loads::reference::check_reference`), used by the level-2
    /// solves when no reference state is (no reference case, or one not
    /// solved or out of date). Never stored; equal in every line (the
    /// program's knowledge, not the line's content).
    #[serde(skip)]
    pub feet_state: reference::FeetState,
    /// Those weather cases themselves, given by the program solving the
    /// line ([`crate::Line::set_weather_cases`]); not stored.
    #[serde(skip)]
    pub condition_cases: condition::ConditionCases,
    /// The routes' own library sets (O17, C3's question 16;
    /// [`route_libraries`]), given by the program reading the line from a
    /// model whose routes are pinned to releases of their own; not stored
    /// in the line file. Empty: every route takes the model's library.
    #[serde(skip)]
    pub route_libraries: std::sync::Arc<route_libraries::RouteLibraries>,
}

/// The vertical datum the heights of a project are in: a name (`LN02`,
/// `LHN95`…) and the EPSG code of its vertical coordinate system when it
/// has one (`5728`), either or both. Informative: nothing is converted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightDatum {
    /// Its name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The EPSG code of its vertical coordinate system.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epsg: Option<u32>,
}

impl HeightDatum {
    /// From a name and an EPSG code as typed (`5728`, `EPSG:5728`; empty:
    /// none): none when both are empty.
    pub fn parse(name: &str, epsg: &str) -> Result<Option<Self>, String> {
        let name = name.trim().to_owned();
        let code = epsg.trim();
        let code = code
            .strip_prefix("EPSG:")
            .or_else(|| code.strip_prefix("epsg:"))
            .unwrap_or(code)
            .trim();
        let epsg = if code.is_empty() {
            None
        } else {
            match code.parse::<u32>() {
                Ok(c) if c > 0 => Some(c),
                _ => {
                    return Err(format!(
                        "height datum: \"{}\" is not an EPSG code (a number, e.g. 5728)",
                        epsg.trim()
                    ));
                }
            }
        };
        Ok((!name.is_empty() || epsg.is_some()).then_some(Self { name, epsg }))
    }

    /// Neither a name nor a code.
    pub fn is_empty(&self) -> bool {
        self.name.trim().is_empty() && self.epsg.is_none()
    }

    /// In words, as the sheets write it: `LN02 (EPSG:5728)`, `LHN95`,
    /// `EPSG:5728`.
    pub fn label(&self) -> String {
        let name = self.name.trim();
        match (name.is_empty(), self.epsg) {
            (false, Some(c)) => format!("{name} (EPSG:{c})"),
            (false, None) => name.to_owned(),
            (true, Some(c)) => format!("EPSG:{c}"),
            (true, None) => String::new(),
        }
    }
}

/// The settings of Line › Criteria › Loads for structures of before
/// 2026-11-15 (decided 2026-11-15: the menu is gone; a placed structure
/// gets its library cases only), kept as read so that nothing is dropped
/// silently: the weather cases that were sent unfactored, the wires'
/// condition in them and the broken-wire cases sent — no longer used,
/// said once ([`Line::unused_structure_loads_note`]) — and the case sets
/// of the structure types, read into groups on reading
/// ([`Line::adopt_structure_groups`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructureLoads {
    /// The load cases sent, by name; none: all of them. Not used since
    /// 2026-10-25 (the line sends weather cases only, the factors are the
    /// structure load cases'); kept as read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load_cases: Option<Vec<String>>,
    /// The weather cases that were sent, by name (default none): each gave
    /// the forces at the structures unfactored, a wind case twice. Kept as
    /// read, no longer used since 2026-11-15.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weather_cases: Vec<String>,
    /// The wires' condition in them: `initial` (as strung, the default),
    /// `creep`, `load`, `max_sag` (2026-10-25). Kept as read, no longer
    /// used since 2026-11-15.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
    /// The line's load cases with a broken wire sent, by name (roadmap O9;
    /// default none, line file 9): each the weather case it names with
    /// that wire broken, unfactored, in the condition above — a line
    /// result `<weather case> — <section> span <n> broken` (a wind case
    /// twice). Kept as read, no longer used since 2026-11-15: a broken-wire
    /// case reaches a structure through its groups like every other.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub broken_cases: Vec<String>,
    /// Per structure type (by id), its default load cases (decided
    /// 2026-11-03, per-pylon sets, until 2026-11-15): read into a group
    /// `type X` of rule type X ([`Line::adopt_structure_groups`]) and
    /// emptied.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub type_load_cases: BTreeMap<String, Vec<String>>,
}

impl StructureLoads {
    /// Nothing kept.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The stringing temperature the program gives new data, °C: a new
/// section's stringing condition, a new jumper's temperature (the
/// decision 2026-10-21; before, 15 °C). Values given in data are kept.
pub const DEFAULT_STRINGING_TEMPERATURE: f64 = 20.0;

/// A jumper's temperature in a line file that does not give one, °C. It
/// stays 15 °C, as files were written with it: an old file reads as it
/// did (OpenOHL always writes the temperature; only hand-written files
/// leave it out). New jumpers made by the program take
/// [`DEFAULT_STRINGING_TEMPERATURE`].
fn default_jumper_temperature() -> f64 {
    15.0
}

fn half() -> f64 {
    0.5
}

/// How the line's calculations are done (Criteria › Calculation
/// options); every section is solved again when they change.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SolverOptions {
    /// What of the jumpers the sections carry at their clamps.
    #[serde(default)]
    pub jumper_loads: JumperLoads,
    /// How a jumper starting from a point (a tap) and what it hangs on
    /// are solved.
    #[serde(default, skip_serializing_if = "TapLoads::is_default")]
    pub taps: TapLoads,
    /// Per what metre of the wire the finite elements carry the ice and
    /// wind (decision 2026-10-21): the stretched (real) wire, exact,
    /// the default; or the unstretched wire, the former treatment, as
    /// other programs appear to do it.
    #[serde(default, skip_serializing_if = "LoadsPer::is_default")]
    pub loads_per: LoadsPer,
    /// How a section in the blocks shares its wire between its spans
    /// (decision 2026-10-25, line file version 10 when not the
    /// default): over frictionless sheaves, the wire's tension equal on
    /// both sides of each (the default); or the simplified model, one
    /// horizontal tension for every span. A file without it: the default.
    #[serde(default, skip_serializing_if = "InTheBlocks::is_default")]
    pub blocks: InTheBlocks,
    /// How a span takes its two structures' local factors (decided
    /// 2026-11-03; [`local::SpanRule`]): the worst, the default, or the
    /// mean.
    #[serde(default, skip_serializing_if = "local::SpanRule::is_default")]
    pub local_spans: local::SpanRule,
    /// A wind at an angle on the wires (decided 2026-11-15; line file
    /// version 20 when not the defaults): the law of the force normal to a
    /// wire at an angle (the projected area by default) and the friction
    /// along it (none by default). No effect on a case without a direction
    /// ([`wind::WireWindOptions`]).
    #[serde(default, skip_serializing_if = "wind::WireWindOptions::is_default")]
    pub wind: wind::WireWindOptions,
    /// The structures in the wire solve — the calculation level of the
    /// checks that take it (plan of 2026-11-15, phase 5; line file version
    /// 21 when not the default): rigid (levels 1–2, the default), a
    /// linear stiffness at their attachment points (level 3), or their
    /// full models (level 4, [`StructuresInSolve::level`]). A file without
    /// it: rigid.
    #[serde(default, skip_serializing_if = "StructuresInSolve::is_default")]
    pub structures: StructuresInSolve,
}

/// The structures in the wire solve ([`SolverOptions::structures`]; plan
/// of 2026-11-15, phase 5): which calculation level the checks that take
/// it solve the line at. Each check's results say the level used; the
/// checks that do not take it yet say they are rigid.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StructuresInSolve {
    /// Rigid (calculation levels 1 and 2; the default): every structure
    /// point a fixed node of the wire model.
    #[default]
    Rigid,
    /// Linear stiffness (calculation level 3): each structure with a
    /// computable model a linear stiffness at its attachment points,
    /// condensed at the stringing state; the others rigid, said.
    Linear,
    /// Full structures (calculation level 4): the structures' non-linear
    /// models in every pass of the coupled solve (P-Delta, tension-only
    /// members and guys), from level 3's solution; the others rigid, said.
    Full,
}

impl StructuresInSolve {
    /// Every choice.
    pub const ALL: [Self; 3] = [Self::Rigid, Self::Linear, Self::Full];

    /// The default.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// As written in files and on the command line.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rigid => "rigid",
            Self::Linear => "linear",
            Self::Full => "full",
        }
    }

    /// From its written name.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|j| j.as_str() == text)
    }

    /// The calculation level's number (2, 3 or 4).
    pub fn number(self) -> u8 {
        match self {
            Self::Rigid => 2,
            Self::Linear => 3,
            Self::Full => 4,
        }
    }

    /// In words, for report headers.
    pub fn describe(self) -> &'static str {
        match self {
            Self::Rigid => "structures rigid (calculation level 2)",
            Self::Linear => {
                "structures as a linear stiffness at their attachment points (calculation \
                 level 3)"
            }
            Self::Full => {
                "full structures: each structure's full non-linear model at its attachment \
                 points (calculation level 4)"
            }
        }
    }

    /// The calculation level a run solves at.
    pub fn level(self) -> solve::flexible::CalculationLevel {
        match self {
            Self::Rigid => solve::flexible::CalculationLevel::Rigid,
            Self::Linear => solve::flexible::CalculationLevel::Linear,
            Self::Full => solve::flexible::CalculationLevel::Full,
        }
    }

    /// The setting of calculation level `level`.
    pub fn of_level(level: solve::flexible::CalculationLevel) -> Self {
        match level {
            solve::flexible::CalculationLevel::Rigid => Self::Rigid,
            solve::flexible::CalculationLevel::Linear => Self::Linear,
            solve::flexible::CalculationLevel::Full => Self::Full,
        }
    }
}

/// The note of a check that does not take the line's calculation level
/// yet, when the line asks for another than rigid (plan of 2026-11-15,
/// §6.2); none when the line's structures are rigid.
pub fn rigid_check_note(line: &Line) -> Option<String> {
    (!line.solver.structures.is_default()).then(|| {
        format!(
            "calculation level 2 (structures rigid): this check does not take the line's level \
             yet (the line asks for {})",
            line.solver.structures.describe()
        )
    })
}

/// How a section in the blocks shares its unstressed length between its
/// spans in each weather case ([`SolverOptions::blocks`]; decision
/// 2026-10-25). The section's length is the same either way: every span
/// sagged at the stringing tension (the horizontal tension in the ruling
/// span) with the strings plumb, at the stringing temperature.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InTheBlocks {
    /// Over frictionless sheaves at the suspension clamps, the default: the
    /// wire's tension along it is equal on both sides of each sheave, the
    /// strings swing along the line to the sheaves' resultant (the
    /// sheave's size and friction left out).
    #[default]
    Sheaves,
    /// Simplified (equal H): every span the same horizontal tension, the
    /// strings plumb along the line (the model before 2026-10-25). On
    /// unequal or inclined spans the spans' tensions differ from the
    /// sheaves' by about the load per metre times the difference of their
    /// ends' heights above their low points.
    EqualH,
}

impl InTheBlocks {
    /// Every choice.
    pub const ALL: [Self; 2] = [Self::Sheaves, Self::EqualH];

    /// The default.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// As written in files and on the command line.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sheaves => "sheaves",
            Self::EqualH => "equal_h",
        }
    }

    /// From its written name.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|j| j.as_str() == text)
    }

    /// In words, for report headers.
    pub fn describe(self) -> &'static str {
        match self {
            Self::Sheaves => {
                "in the blocks over frictionless sheaves (equal tension along the wire)"
            }
            Self::EqualH => "in the blocks simplified (equal H in every span)",
        }
    }
}

/// Per what metre of the wire the finite elements carry the ice and wind
/// ([`SolverOptions::loads_per`]; decision 2026-10-21). The own
/// weight is per metre of unstressed wire either way (it is conserved);
/// the closed forms (ruling span, the sag-tension job) always carry the
/// ice and wind per metre of the stretched catenary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadsPer {
    /// Per metre of the stretched (real) wire, the default and exact: ice
    /// and wind act on the conductor as it is, longer by its elastic
    /// strain (each element's load times its stretch \( L/L_0 \), a fixed
    /// point).
    #[default]
    Stretched,
    /// Per metre of the unstretched wire (the former treatment, as other
    /// programs appear to do it): about \( T/EA \approx 0.1 \% \) less
    /// ice and wind, so slightly less sag and swing than the exact
    /// treatment — on the unsafe side for clearances. A Simplification,
    /// for comparison with other programs.
    Unstretched,
}

impl LoadsPer {
    /// Every choice.
    pub const ALL: [Self; 2] = [Self::Stretched, Self::Unstretched];

    /// The default.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// As written in files and on the command line.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stretched => "stretched",
            Self::Unstretched => "unstretched",
        }
    }

    /// From its written name.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|j| j.as_str() == text)
    }

    /// In words, for report headers: "ice and wind per stretched metre
    /// (exact)".
    pub fn describe(self) -> &'static str {
        match self {
            Self::Stretched => "ice and wind per stretched metre (exact)",
            Self::Unstretched => {
                "ice and wind per unstretched metre (as other programs; a simplification, \
                 about T/EA ≈ 0.1 % less, unsafe side)"
            }
        }
    }
}

/// How taps are solved ([`Tap`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TapLoads {
    /// The full loop (the default): the jumper's own force at its tap put
    /// on the wire (or jumper) it hangs on, both solved in turn until the
    /// tap no longer moves.
    #[default]
    Loop,
    /// One calculation: the wire it hangs on carries the jumper's
    /// estimate (its weight, ice and wind up to its first support, half
    /// without), then the jumper is solved once.
    Once,
}

impl TapLoads {
    /// Every choice.
    pub const ALL: [Self; 2] = [Self::Loop, Self::Once];

    /// The default.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// As written in files.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Loop => "loop",
            Self::Once => "once",
        }
    }

    /// From its written name.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|j| j.as_str() == text)
    }
}

/// A point a jumper starts (or ends) at instead of a section's end: a
/// clamp object on a span point or on another jumper's point — a hinge,
/// forces only.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Tap {
    /// A span point of a section.
    Span(SpanPointRef),
    /// A point of another jumper.
    Jumper {
        /// The jumper's id.
        jumper: String,
        /// Its point's label.
        point: String,
    },
}

impl Tap {
    /// In words.
    pub fn text(&self) -> String {
        match self {
            Tap::Span(r) => format!("{} point {}", r.section, r.point),
            Tap::Jumper { jumper, point } => format!("jumper {jumper} point {point}"),
        }
    }
}

impl SolverOptions {
    /// Nothing changed from the defaults.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// What of a jumper the sections at its ends carry at their clamps (on
/// clamps hanging from strings; a wire clamped to the structure leaves it
/// to the structure). The ruling-span method leaves jumpers out either
/// way, as every point load.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JumperLoads {
    /// An estimate (the default): each end carries the weight, ice and
    /// wind (across the line from the weather case's side, as on the
    /// jumper itself) of the jumper up to its first support, half of it
    /// without supports.
    #[default]
    Estimate,
    /// The jumper's own pull: the force the solved jumper exerts on each
    /// clamp (its tension at the end, with its stiffness), the sections
    /// and the jumpers solved in turn until the clamps no longer move.
    Pull,
}

impl JumperLoads {
    /// Every choice.
    pub const ALL: [Self; 2] = [Self::Estimate, Self::Pull];

    /// As written in files.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Estimate => "estimate",
            Self::Pull => "pull",
        }
    }

    /// From its written name.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|j| j.as_str() == text)
    }
}

/// Values of table columns added by plugins (e.g. a design code's
/// insulation level), by `plugin.column`: kept with the object and saved
/// with it, used by the plugin, and shown (unused) where the plugin is
/// not installed.
pub type Fields = std::collections::BTreeMap<String, String>;

/// A jumper: a slack cable from the wire point of one attachment to that of
/// another (solved clamp positions when the points belong to sections).
/// Its cut length is given, or follows from a sag in still air.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "JumperFile")]
pub struct Jumper {
    /// What it is, in words (free text).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Unique id.
    pub id: String,
    /// Cable id in the wire libraries.
    pub cable: String,
    /// First end: a section's wire point, or a tap.
    pub from: JumperEnd,
    /// Second end.
    pub to: JumperEnd,
    /// Unstressed (cut) length, m, at `temperature`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// Or: largest vertical distance below the end-to-end chord, m, in
    /// still air at `temperature` (jumpers without support only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sag: Option<f64>,
    /// Or: the pull it is tensioned to, N per subconductor, at its higher
    /// end (its `from` end when both are level), in still air at
    /// `temperature`: a taut jumper (a riser, dead-ended between two
    /// strain points, any direction, vertical included), solved as a taut
    /// wire ([`jumper`], decision 2026-10-25; line file version 10).
    /// Its cut length is found from it in its design case and kept, as
    /// for a sag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tension: Option<f64>,
    /// Temperature of `length` / `sag` / `tension`, °C.
    #[serde(default = "default_jumper_temperature")]
    pub temperature: f64,
    /// A rigid jumper (a tube or bar): the straight member between its
    /// solved clamps, without length or sag; never taut, no thermal change.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rigid: bool,
    /// Bending stiffness EI of the cable, N·m²: the jumper leaves a
    /// section's end clamp along the conductor's axis and bends away from
    /// it, instead of hanging from a hinge. Default: estimated from the
    /// cable with `stiffness_factor`
    /// ([`jumper::estimated_bending_stiffness`]); 0: hinged ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bending_stiffness: Option<f64>,
    /// Reduction factor of the estimated EI: the jumper's uniform effective
    /// stiffness as a share of the cable's solid-bar stiffness, 0–1;
    /// default [`jumper::DEFAULT_STIFFNESS_FACTOR`]. Unused when
    /// `bending_stiffness` is given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stiffness_factor: Option<f64>,
    /// Angle at which the jumper leaves the clamp at `from`, degrees, from
    /// its tension string's line (clamp towards the string's top; two
    /// strings: the middle of their tops; none: the conductor's axis),
    /// turned within the conductor's plane towards the weather case's load
    /// (0: along the string; negative: the other way); default
    /// [`jumper::DEFAULT_TERMINAL_ANGLE_DEG`]. Used where `from` is a
    /// section's end clamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle_from_deg: Option<f64>,
    /// The same at `to`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle_to_deg: Option<f64>,
    /// Labelled points along it, each with its object (a body, a clamp)
    /// or bare. A clamp held up by strings is a support
    /// ([`objects::Hold`], [`Jumper::supports`], [`Jumper::support`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<JumperPoint>,
    /// Display colour (`#rrggbb`); default: the colour of the section at
    /// `from`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Subconductors; default: the bundle of the section at `from`
    /// ([`Line::jumper_bundle`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle: Option<u32>,
    /// Distance between neighbouring subconductors, m; default: that of the
    /// section at `from`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_spacing: Option<f64>,
    /// Rotation of the bundle, degrees; default: that of the section at
    /// `from`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_rotation_deg: Option<f64>,
    /// Values of columns added by plugins, by `plugin.column`
    /// ([`Fields`]).
    #[serde(default, skip_serializing_if = "Fields::is_empty")]
    pub fields: Fields,
}

/// One end of a jumper: a section's wire point (structure + set), written
/// `{"structure": "T3", "set": 2}`, or a tap (a clamp object on a span
/// point or another jumper's point), written `{"tap": {"span": …}}`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum JumperEnd {
    /// A section's wire point.
    Wire(SectionPoint),
    /// A tap.
    Tap {
        /// Where.
        tap: Tap,
    },
}

impl JumperEnd {
    /// At the wire point with set `set` of structure `structure`.
    pub fn wire(structure: impl Into<String>, set: u32) -> Self {
        Self::Wire(SectionPoint::new(structure, set))
    }

    /// On tap `tap`.
    pub fn tap(tap: Tap) -> Self {
        Self::Tap { tap }
    }

    /// Its wire point, if at one.
    pub fn point(&self) -> Option<&SectionPoint> {
        match self {
            Self::Wire(p) => Some(p),
            Self::Tap { .. } => None,
        }
    }

    /// Its tap, if on one.
    pub fn as_tap(&self) -> Option<&Tap> {
        match self {
            Self::Tap { tap } => Some(tap),
            Self::Wire(_) => None,
        }
    }

    /// Whether it is at wire point `p`.
    pub fn is_at(&self, p: &SectionPoint) -> bool {
        self.point() == Some(p)
    }

    /// Its wire point, to change.
    pub fn point_mut(&mut self) -> Option<&mut SectionPoint> {
        match self {
            Self::Wire(p) => Some(p),
            Self::Tap { .. } => None,
        }
    }

    /// Its tap, to change.
    pub fn tap_mut(&mut self) -> Option<&mut Tap> {
        match self {
            Self::Tap { tap } => Some(tap),
            Self::Wire(_) => None,
        }
    }

    /// The structure of its wire point (none on a tap).
    pub fn structure(&self) -> Option<&str> {
        self.point().map(|p| p.structure.as_str())
    }
}

impl fmt::Display for JumperEnd {
    /// `T3 set 2`, `tap S1 P4` or `tap J2 K`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wire(p) => write!(f, "{} set {}", p.structure, p.set),
            Self::Tap { tap: Tap::Span(r) } => write!(f, "tap {} {}", r.section, r.point),
            Self::Tap {
                tap: Tap::Jumper { jumper, point },
            } => write!(f, "tap {jumper} {point}"),
        }
    }
}

impl PartialEq<SectionPoint> for JumperEnd {
    fn eq(&self, p: &SectionPoint) -> bool {
        self.is_at(p)
    }
}

impl PartialEq<JumperEnd> for SectionPoint {
    fn eq(&self, end: &JumperEnd) -> bool {
        end.is_at(self)
    }
}

impl From<SectionPoint> for JumperEnd {
    fn from(p: SectionPoint) -> Self {
        Self::Wire(p)
    }
}

impl From<Tap> for JumperEnd {
    fn from(tap: Tap) -> Self {
        Self::Tap { tap }
    }
}

impl Jumper {
    /// Its support clamps on a structure's strings ([`objects::Hold::Strings`]),
    /// in order from `from`, each labelled by its point.
    pub fn supports(&self) -> Vec<JumperClamp> {
        let mut out: Vec<JumperClamp> = self
            .points
            .iter()
            .filter_map(|p| {
                let o = p.object.as_ref()?;
                let objects::Hold::Strings { structure, wire } = o.hold.as_ref()? else {
                    return None;
                };
                Some(JumperClamp {
                    label: p.label.clone(),
                    structure: structure.clone(),
                    wire: wire.clone(),
                    at: p.at.share(),
                    clamp_length: o.clamp_length.unwrap_or(DEFAULT_CLAMP_LENGTH),
                })
            })
            .collect();
        out.sort_by(|a, b| a.at.total_cmp(&b.at));
        out
    }

    /// Its support string from a fixed point ([`objects::Hold::String`]).
    pub fn support(&self) -> Option<JumperSupport> {
        self.points.iter().find_map(|p| {
            let o = p.object.as_ref()?;
            let objects::Hold::String {
                point,
                length,
                weight,
            } = o.hold.as_ref()?
            else {
                return None;
            };
            Some(JumperSupport {
                point: *point,
                length: *length,
                weight: *weight,
                fraction: p.at.share(),
            })
        })
    }

    /// Gives it the support clamps `clamps` (instead of those it has):
    /// points by their labels (new ones `C1`, `C2`…) holding a clamp on
    /// the strings, at their fraction.
    pub fn set_supports(&mut self, clamps: Vec<JumperClamp>) {
        let held = |p: &JumperPoint, strings: bool| {
            p.object
                .as_ref()
                .and_then(|o| o.hold.as_ref())
                .is_some_and(|h| matches!(h, objects::Hold::Strings { .. }) == strings)
        };
        let old: Vec<JumperPoint> = self
            .points
            .iter()
            .filter(|p| held(p, true))
            .cloned()
            .collect();
        self.points.retain(|p| !held(p, true));
        for c in clamps {
            let label = if !c.label.is_empty() && self.points.iter().all(|p| p.label != c.label) {
                c.label
            } else {
                free_point_label(&self.points, "C")
            };
            let before = old.iter().find(|p| p.label == label);
            let mut object = before
                .and_then(|p| p.object.clone())
                .unwrap_or_else(|| LineObject::clamp(0.0));
            object.clamp_length = Some(c.clamp_length);
            object.hold = Some(objects::Hold::Strings {
                structure: c.structure,
                wire: c.wire,
            });
            self.points.push(JumperPoint {
                label,
                at: JumperPlace::Fraction(c.at),
                description: before.map(|p| p.description.clone()).unwrap_or_default(),
                object: Some(object),
            });
        }
    }

    /// Changes its support clamps with `f` ([`Jumper::supports`],
    /// [`Jumper::set_supports`]).
    pub fn edit_supports(&mut self, f: impl FnOnce(&mut Vec<JumperClamp>)) {
        let mut clamps = self.supports();
        f(&mut clamps);
        self.set_supports(clamps);
    }

    /// Changes its support string with `f` ([`Jumper::support`],
    /// [`Jumper::set_support`]).
    pub fn edit_support(&mut self, f: impl FnOnce(&mut Option<JumperSupport>)) {
        let mut s = self.support();
        f(&mut s);
        self.set_support(s);
    }

    /// Gives it the support string `support` (or none), instead of the
    /// one it has: a point (`S1`) holding a clamp on the string.
    pub fn set_support(&mut self, support: Option<JumperSupport>) {
        let is_string = |p: &JumperPoint| {
            p.object
                .as_ref()
                .and_then(|o| o.hold.as_ref())
                .is_some_and(|h| matches!(h, objects::Hold::String { .. }))
        };
        let at = self.points.iter().position(is_string);
        let old = at.map(|k| self.points.remove(k));
        self.points.retain(|p| !is_string(p));
        let Some(s) = support else {
            return;
        };
        let mut object = old
            .as_ref()
            .and_then(|p| p.object.clone())
            .unwrap_or_else(|| LineObject::clamp(0.0));
        object.hold = Some(objects::Hold::String {
            point: s.point,
            length: s.length,
            weight: s.weight,
        });
        let point = JumperPoint {
            label: old
                .as_ref()
                .map_or_else(|| free_point_label(&self.points, "S"), |p| p.label.clone()),
            at: JumperPlace::Fraction(s.fraction),
            description: old.map(|p| p.description).unwrap_or_default(),
            object: Some(object),
        };
        self.points.push(point);
    }

    /// Its taps (none, one or both ends).
    pub fn taps(&self) -> impl Iterator<Item = &Tap> {
        [&self.from, &self.to]
            .into_iter()
            .filter_map(JumperEnd::as_tap)
    }

    /// Whether an end is a tap.
    pub fn on_tap(&self) -> bool {
        self.taps().next().is_some()
    }

    /// Whether an end is at wire point `p`.
    pub fn is_at(&self, p: &SectionPoint) -> bool {
        self.from.is_at(p) || self.to.is_at(p)
    }

    /// Its ends' wire points (not its taps).
    pub fn points(&self) -> impl Iterator<Item = &SectionPoint> {
        [&self.from, &self.to]
            .into_iter()
            .filter_map(JumperEnd::point)
    }
}

/// A jumper as written in files, older ones included: before version 5 a
/// tap end was `from_tap` / `to_tap` beside a placeholder `from` / `to`,
/// and its supports were `support` / `supports` of their own.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JumperFile {
    #[serde(default)]
    description: String,
    id: String,
    cable: String,
    from: Option<JumperEnd>,
    to: Option<JumperEnd>,
    #[serde(default)]
    length: Option<f64>,
    #[serde(default)]
    sag: Option<f64>,
    #[serde(default)]
    tension: Option<f64>,
    #[serde(default = "default_jumper_temperature")]
    temperature: f64,
    #[serde(default)]
    rigid: bool,
    #[serde(default)]
    support: Option<JumperSupport>,
    #[serde(default)]
    supports: Vec<JumperClamp>,
    #[serde(default)]
    bending_stiffness: Option<f64>,
    #[serde(default)]
    stiffness_factor: Option<f64>,
    #[serde(default)]
    angle_from_deg: Option<f64>,
    #[serde(default)]
    angle_to_deg: Option<f64>,
    #[serde(default)]
    points: Vec<JumperPoint>,
    #[serde(default)]
    from_tap: Option<Tap>,
    #[serde(default)]
    to_tap: Option<Tap>,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    bundle: Option<u32>,
    #[serde(default)]
    bundle_spacing: Option<f64>,
    #[serde(default)]
    bundle_rotation_deg: Option<f64>,
    #[serde(default)]
    fields: Fields,
}

impl From<JumperFile> for Jumper {
    fn from(f: JumperFile) -> Self {
        // A tap given the old way wins over the placeholder beside it.
        let end = |end: Option<JumperEnd>, tap: Option<Tap>| match tap {
            Some(tap) => JumperEnd::Tap { tap },
            None => end.unwrap_or_else(|| JumperEnd::wire("", 0)),
        };
        let mut j = Jumper {
            description: f.description,
            id: f.id,
            cable: f.cable,
            from: end(f.from, f.from_tap),
            to: end(f.to, f.to_tap),
            length: f.length,
            sag: f.sag,
            tension: f.tension,
            temperature: f.temperature,
            rigid: f.rigid,
            bending_stiffness: f.bending_stiffness,
            stiffness_factor: f.stiffness_factor,
            angle_from_deg: f.angle_from_deg,
            angle_to_deg: f.angle_to_deg,
            points: f.points,
            color: f.color,
            bundle: f.bundle,
            bundle_spacing: f.bundle_spacing,
            bundle_rotation_deg: f.bundle_rotation_deg,
            fields: f.fields,
        };
        // Supports given on their own before version 5: points holding
        // a held clamp.
        if !f.supports.is_empty() {
            j.set_supports(f.supports);
        }
        if f.support.is_some() {
            j.set_support(f.support);
        }
        j
    }
}

/// A string holding a jumper at one point (DESIGN_GOALS §6), from a fixed
/// point: kept as a jumper point holding a clamp held by the string
/// ([`Jumper::support`]); version 4 files gave it as `support`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JumperSupport {
    /// Attachment point of the string on the structure, m.
    pub point: Point,
    /// String length, m.
    pub length: f64,
    /// String weight, N.
    #[serde(default)]
    pub weight: f64,
    /// Where the string holds the jumper: fraction of the jumper's length
    /// from `from`, 0–1.
    #[serde(default = "half")]
    pub fraction: f64,
}

/// Default length of a jumper's support clamp, m.
pub const DEFAULT_CLAMP_LENGTH: f64 = 0.1;

fn default_clamp_length() -> f64 {
    DEFAULT_CLAMP_LENGTH
}

/// A support clamp on a jumper, hanging on the strings of a structure:
/// one string (an I) or two strings from structure points (a V) to a wire
/// point without a set. The clamp is a straight rigid piece of the
/// jumper, `clamp_length` long, held at its middle. It swings and turns
/// freely; the jumper leaves it in the direction it enters. Kept as a
/// jumper point holding a clamp held by the strings
/// ([`Jumper::supports`]); version 4 files listed them as `supports`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JumperClamp {
    /// The label of its point on the jumper (none given: one is chosen).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// The structure holding it; default: that of the jumper's `from`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structure: Option<String>,
    /// The wire point its strings hold (no set: not a section's or a
    /// jumper's end).
    pub wire: String,
    /// Where the clamp's middle is: fraction of the jumper's length from
    /// `from`, 0–1.
    pub at: f64,
    /// Length of the clamp, m (default [`DEFAULT_CLAMP_LENGTH`]).
    #[serde(default = "default_clamp_length")]
    pub clamp_length: f64,
}

impl JumperClamp {
    /// A clamp at `at` on wire point `wire` of the `from` end's structure.
    pub fn new(wire: impl Into<String>, at: f64) -> Self {
        JumperClamp {
            label: String::new(),
            structure: None,
            wire: wire.into(),
            at,
            clamp_length: DEFAULT_CLAMP_LENGTH,
        }
    }

    /// The structure holding the clamp: its own, else that of `jumper`'s
    /// `from` end.
    pub fn structure_id<'a>(&'a self, jumper: &'a Jumper) -> &'a str {
        self.structure
            .as_deref()
            .or_else(|| jumper.from.structure())
            .unwrap_or("")
    }
}

/// The strings holding a jumper's support clamp: the clamp's wire point
/// and its strings (one: an I; two: a V), each from a structure point or
/// from another string's wire point (a string below a string: its top is
/// where that wire point is solved, [`chained_top`]). An error says what
/// is wrong with the clamp's wire point.
pub fn clamp_strings<'a>(
    structure: &'a Structure,
    wire: &str,
) -> Result<(&'a WirePoint, Vec<&'a InsulatorString>), String> {
    let id = &structure.id;
    let w = structure
        .wire(wire)
        .ok_or_else(|| format!("no wire point \"{wire}\" on structure {id}"))?;
    if let Some(set) = w.set {
        return Err(format!(
            "wire point {wire} on structure {id} has set {set}: a support clamp hangs on a wire point without a set"
        ));
    }
    let strings: Vec<&InsulatorString> = structure
        .strings
        .iter()
        .filter(|s| s.wire == wire)
        .collect();
    if strings.is_empty() {
        return Err(format!(
            "no string holds wire point {wire} on structure {id}"
        ));
    }
    if strings.len() > 2 {
        return Err(format!(
            "{} strings hold wire point {wire} on structure {id}: a support clamp hangs on one string (I) or two (V)",
            strings.len()
        ));
    }
    // A top the structure does not have (yet): a typed structure as
    // stored, its type giving the point (checked once merged, where the
    // strings are checked in full).
    let from_type = |s: &InsulatorString| {
        structure.structure_type.is_some() && structure.node(&s.top).is_none()
    };
    if let Some(s) = strings.iter().find(|s| {
        structure.point(&s.top).is_none() && structure.wire(&s.top).is_none() && !from_type(s)
    }) {
        return Err(format!(
            "string {} to wire point {wire} on structure {id} hangs from \"{}\": no such point \
             or wire point",
            s.label, s.top
        ));
    }
    if let Some(s) = strings.iter().find(|s| s.top == wire) {
        return Err(format!(
            "string {} on structure {id} hangs from its own wire point {wire}",
            s.label
        ));
    }
    if structure.strings.iter().any(|s| s.top == wire) {
        return Err(format!(
            "strings hang from wire point {wire} on structure {id}: a support clamp's wire point holds nothing else"
        ));
    }
    Ok((w, strings))
}

/// The wire point with a set a string hangs from, when it hangs below
/// another string at a wire point where a section is clamped (a jumper's
/// helping string under a conductor's suspension clamp): that section's
/// clamp carries the string's pull. None from a structure point, or from a
/// wire point no section is clamped at.
pub fn chained_top(
    line: &Line,
    structure: &Structure,
    string: &InsulatorString,
) -> Option<SectionPoint> {
    let set = structure.wire(&string.top)?.set?;
    let p = SectionPoint::new(structure.id.clone(), set);
    line.sections
        .iter()
        .any(|s| s.points.contains(&p))
        .then_some(p)
}

/// Default wire colours by phase number (1, 2, 3, then repeating); phase 0
/// (e.g. shield wires) is grey. Red / yellow / blue reads well on dark and
/// light backgrounds; utilities' own conventions go in [`Display`].
pub const DEFAULT_PHASE_COLORS: [&str; 3] = ["#e4572e", "#f2c14e", "#4c9be8"];
/// Colour of phase 0 wires.
pub const NEUTRAL_COLOR: &str = "#b0b8c0";

/// Display settings of a line.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Display {
    /// Wire colours (`#rrggbb`) by section phase label, e.g.
    /// `{"L1": "#8b4513", "L2": "#202020", "L3": "#808080"}`.
    #[serde(default)]
    pub phase_colors: BTreeMap<String, String>,
    /// Angles in plan around a structure (string directions, the compass)
    /// turn clockwise seen from above; this is the angle that means ahead
    /// along the line, degrees (default 0: ahead 0°, right 90°; e.g. 270:
    /// right 0°, ahead 270°).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ahead_deg: f64,
}

impl Display {
    fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

pub(crate) fn is_hex_color(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Checks a section's stringing condition for its `spans`: tensions,
/// sags and lengths above 0, temperatures above absolute zero, as many
/// lengths as spans, a sagged span among them.
fn check_stringing(stringing: &Stringing, spans: usize) -> Result<(), String> {
    let t = stringing.temperature();
    if !(t.is_finite() && t > -273.15) {
        return Err(format!("stringing temperature {t} °C is not a temperature"));
    }
    match stringing {
        Stringing::Tension {
            horizontal_tension, ..
        } => {
            if !(horizontal_tension.is_finite() && *horizontal_tension > 0.0) {
                return Err("the stringing tension must be above 0".to_owned());
            }
        }
        Stringing::Sag { sag, span, .. } => {
            if !(sag.is_finite() && *sag > 0.0) {
                return Err("sag must be above 0".to_owned());
            }
            if let Some(k) = span
                && *k >= spans
            {
                return Err(format!("sag in span {} of {spans}", k + 1));
            }
        }
        Stringing::CatenaryConstant { constant, .. } => {
            if !(constant.is_finite() && *constant > 0.0) {
                return Err("the catenary constant must be above 0 m".to_owned());
            }
        }
        Stringing::UnstressedLengths {
            lengths, sagged, ..
        } => {
            if lengths.len() != spans {
                return Err(format!("{} lengths for {spans} spans", lengths.len()));
            }
            if lengths.iter().any(|l| !(l.is_finite() && *l > 0.0)) {
                return Err("unstressed lengths must be above 0".to_owned());
            }
            if let Some(s) = sagged {
                check_stringing(s, spans).map_err(|m| format!("sagged before: {m}"))?;
            }
        }
    }
    Ok(())
}

/// A structure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "StructureFile")]
pub struct Structure {
    /// Unique id, e.g. `"T12"`.
    pub id: String,
    /// Structure origin (centre at ground), metres.
    pub position: Point,
    /// Orientation of the structure's local x axis (to the right of the line
    /// looking ahead), degrees counter-clockwise from east. Used to place a
    /// structure type.
    pub orientation_deg: f64,
    /// Structure type id from the structure library (`.ohls`); its points,
    /// strings and wire points are generated by [`Line::resolve`].
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub structure_type: Option<String>,
    /// Height extension of the structure type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extension: Option<String>,
    /// Each leg's own leg extension (decided 2026-12-13, line file 29;
    /// [`ohl_structures::LegChoice`]): leg `A`–`D` or a joint id → the name
    /// of one of the type's `[[leg_extension]]`s. Empty: the legs as the
    /// extension makes them. The attachment points do not move; the
    /// legs' supports go lower ([`ohl_structures::StructureType::extended_legs`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub legs: ohl_structures::LegChoice,
    /// What it is, in words (free text).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Typed structures: how far the type's feet stand above the ground at
    /// `position` (foundations), metres; may be negative.
    #[serde(skip_serializing_if = "is_zero")]
    pub height_adjust: f64,
    /// Points on the structure where strings hang ([`assembly`]); for typed
    /// structures they replace the type's with the same label.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<StructurePoint>,
    /// Strings; for typed structures they replace the type's with the same
    /// label.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub strings: Vec<InsulatorString>,
    /// Wire points; for typed structures they replace the type's with the
    /// same label, and a wire point with a set replaces the type's with that
    /// set (and the strings only it hangs on).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wires: Vec<WirePoint>,
    /// Typed structures: points, strings or wire points of the type left
    /// out, by label.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub omit: Vec<String>,
    /// Typed structures: the type's wire points with these sets left out,
    /// with the strings only they hang on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub omit_sets: Vec<u32>,
    /// Stick drawing (polylines, metres): from the structure type when it
    /// is placed, or given; for views and drawings only.
    /// Held as polylines through points held once
    /// ([`ohl_structures::Stick`], 2026-12-19), written as lists of points.
    #[serde(skip_serializing_if = "ohl_structures::Stick::is_empty")]
    pub members: ohl_structures::Stick,
    /// The routes it is on, given: needed for a structure away from every
    /// alignment (a crossing line); empty: those of the alignments it
    /// stands on ([`Line::structure_routes`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<String>,
    /// Its weather case groups (of the weather case file, by name): a
    /// check at structures with the structure override ticked takes here
    /// only its cases that are in these groups (decided 2026-10-25; e.g. a
    /// wind study's lower winds; none: the check's cases). Nothing is
    /// solved again for them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weather_groups: Vec<String>,
    /// The soil resistivity measured at the structure, Ω·m (decided
    /// 2026-10-27); none: not measured. The line parameters take on each
    /// span the geometric mean of its two structures' (one measured: that
    /// one; none: the line's [`electrical::ElectricalSettings`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soil_resistivity_ohm_m: Option<f64>,
    /// The resistance of its earthing (footing) to remote earth, Ω (decided
    /// 2026-10-29); none: the line's
    /// ([`electrical::ElectricalSettings::earthing_resistance_ohm`]). The
    /// magnetic field's earth wire network takes it: the current a tower
    /// leads from the earth wires into the ground.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earthing_resistance_ohm: Option<f64>,
    /// Its local conditions (decided 2026-11-03; [`local::LocalConditions`]):
    /// factors on the wind and ice there and its snow, taken by the checks
    /// with Use local conditions ticked.
    #[serde(default, skip_serializing_if = "local::LocalConditions::is_empty")]
    pub local: local::LocalConditions,
    /// Its own load cases (decided 2026-11-03, until 2026-11-15): names of
    /// cases of the line's load case library. Read into a group picking
    /// it ([`Line::adopt_structure_groups`]) and emptied: since 2026-11-15
    /// a structure takes the cases of its groups
    /// ([`Line::structure_groups`], [`Line::case_sets`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub load_cases: Vec<String>,
    /// It took **no** load case (decided 2026-11-10, line file 14; until
    /// 2026-11-15): read into the group `no load case`, which ticks none
    /// ([`Line::adopt_structure_groups`]), and set back to false. With it,
    /// `load_cases` must be empty (refused: a list and none contradict).
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_load_cases: bool,
    /// The measured movements of its feet from the design, with their
    /// source and date (decided 2026-11-16; line file 23,
    /// [`feet::FootMovements`]): the structure is modelled from its plans
    /// and moved by them (none: as designed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foot_movements: Option<feet::FootMovements>,
    /// The foundation it stands on and the ground there (decided
    /// 2026-12-23; line file 31, [`StructureFoundation`]): links to files
    /// of the foundation and ground libraries; no wire, structure or
    /// clearance calculation reads them (none: not said).
    #[serde(default, skip_serializing_if = "no_foundation")]
    pub foundation: Option<Box<StructureFoundation>>,
    /// Values of columns added by plugins, by `plugin.column`
    /// ([`Fields`]).
    #[serde(default, skip_serializing_if = "Fields::is_empty")]
    pub fields: Fields,
}

/// The foundation a placed structure stands on and the ground there, as
/// links to files of the project's foundation and ground libraries
/// (`.ohlfo`, `.ohlgr`), by the `id` each file says — not by its file name.
/// Each part may stand alone. Whether the files are there is not looked at
/// here: a link to a missing file is kept as written, and who reads it says
/// what is missing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructureFoundation {
    /// The foundation type: the `id` of a `.ohlfo` file.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub foundation_type: Option<String>,
    /// The ground: the `id` of a `.ohlgr` file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground: Option<String>,
    /// The ground was looked at and confirmed for this structure.
    #[serde(
        default,
        deserialize_with = "read_confirmed",
        skip_serializing_if = "Option::is_none"
    )]
    pub confirmed: Option<GroundConfirmed>,
}

/// That a ground was confirmed for a structure: which ground, and where the
/// structure stood then. It holds for that ground at that place only, so a
/// structure copied, moved or given another ground is not confirmed
/// ([`StructureFoundation::confirmed_at`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroundConfirmed {
    /// The ground confirmed: the `id` of a `.ohlgr` file.
    pub ground: String,
    /// The structure's position when it was confirmed, metres.
    pub at: Point,
}

/// A confirmation as files give it. One that lacks the ground or the place
/// (two versions of a line merged field by field) confirms nothing: none.
fn read_confirmed<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<GroundConfirmed>, D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Parts {
        #[serde(default)]
        ground: Option<String>,
        #[serde(default)]
        at: Option<Point>,
    }
    let parts = Option::<Parts>::deserialize(d)?;
    Ok(parts.and_then(|p| {
        Some(GroundConfirmed {
            ground: p.ground?,
            at: p.at?,
        })
    }))
}

impl StructureFoundation {
    /// Nothing said.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Where the structure stood when the ground it has now was confirmed
    /// (none: not confirmed, or another ground was). How far it may stand
    /// from there now is for who asks.
    pub fn confirmed_at(&self) -> Option<Point> {
        let c = self.confirmed.as_ref()?;
        (self.ground.as_ref() == Some(&c.ground)).then_some(c.at)
    }

    /// What is wrong with it (none: it can be kept).
    pub fn problem(&self) -> Option<String> {
        let confirmed = self.confirmed.as_ref();
        for (what, id) in [
            ("type", self.foundation_type.as_deref()),
            ("ground", self.ground.as_deref()),
            ("confirmed ground", confirmed.map(|c| c.ground.as_str())),
        ] {
            if id.is_some_and(|id| id.trim().is_empty()) {
                return Some(format!(
                    "foundation: the {what} is empty; leave it out where there is none"
                ));
            }
        }
        (confirmed.is_some_and(|c| c.at.iter().any(|x| !x.is_finite())))
            .then(|| "foundation: the place it was confirmed at is not a number".to_owned())
    }
}

/// Whether a structure says nothing of its foundation (not written then).
fn no_foundation(f: &Option<Box<StructureFoundation>>) -> bool {
    f.as_ref().is_none_or(|f| f.is_empty())
}

impl Structure {
    /// Where it stood when its ground was confirmed, whatever ground that
    /// was: a point of the line, moved with its coordinates.
    fn confirmed_place(&self) -> Option<Point> {
        Some(self.foundation.as_ref()?.confirmed.as_ref()?.at)
    }

    /// [`Structure::confirmed_place`] to write.
    fn confirmed_place_mut(&mut self) -> Option<&mut Point> {
        Some(&mut self.foundation.as_mut()?.confirmed.as_mut()?.at)
    }

    /// Whether it says what it stands on ([`Structure::foundation`]).
    pub fn has_foundation(&self) -> bool {
        !no_foundation(&self.foundation)
    }

    /// Whether `other` is the same but for the foundation and the ground
    /// ([`Structure::foundation`]), which no wire, structure or clearance
    /// calculation reads: nothing is solved again for them.
    pub fn same_but_foundation(&self, other: &Structure) -> bool {
        if self.foundation == other.foundation {
            return self == other;
        }
        *self.without_foundation() == *other.without_foundation()
    }

    /// The structure without its foundation and ground (itself when it has
    /// none).
    pub fn without_foundation(&self) -> std::borrow::Cow<'_, Structure> {
        if self.foundation.is_none() {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut s = self.clone();
        s.foundation = None;
        std::borrow::Cow::Owned(s)
    }
}

/// A structure as files give it: the current fields, or (version 1)
/// `attachments` and `omit` as `[set, phase]`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StructureFile {
    id: String,
    position: Point,
    #[serde(default)]
    orientation_deg: f64,
    #[serde(default, rename = "type")]
    structure_type: Option<String>,
    #[serde(default)]
    extension: Option<String>,
    #[serde(default)]
    legs: ohl_structures::LegChoice,
    #[serde(default)]
    description: String,
    #[serde(default)]
    height_adjust: f64,
    #[serde(default)]
    points: Vec<StructurePoint>,
    #[serde(default)]
    strings: Vec<InsulatorString>,
    #[serde(default)]
    wires: Vec<WirePoint>,
    #[serde(default)]
    attachments: Vec<AttachmentV1>,
    #[serde(default)]
    omit: Vec<OmitFile>,
    #[serde(default)]
    omit_sets: Vec<u32>,
    #[serde(default)]
    members: ohl_structures::Stick,
    #[serde(default)]
    routes: Vec<String>,
    #[serde(default)]
    weather_groups: Vec<String>,
    #[serde(default)]
    soil_resistivity_ohm_m: Option<f64>,
    #[serde(default)]
    earthing_resistance_ohm: Option<f64>,
    #[serde(default)]
    local: local::LocalConditions,
    #[serde(default)]
    load_cases: Vec<String>,
    #[serde(default)]
    no_load_cases: bool,
    #[serde(default)]
    foot_movements: Option<feet::FootMovements>,
    #[serde(default)]
    foundation: Option<Box<StructureFoundation>>,
    #[serde(default)]
    fields: Fields,
}

/// An `omit` entry: a label, or (version 1) `[set, phase]`.
#[derive(Deserialize)]
#[serde(untagged)]
enum OmitFile {
    Label(String),
    SetPhase([u32; 2]),
}

impl From<StructureFile> for Structure {
    fn from(f: StructureFile) -> Self {
        let (mut points, mut strings, mut wires) = (f.points, f.strings, f.wires);
        if !f.attachments.is_empty() {
            let (p, s, w) = assembly::from_v1(&f.attachments);
            points.extend(p);
            strings.extend(s);
            wires.extend(w);
        }
        let mut omit = Vec::new();
        let mut omit_sets = f.omit_sets;
        for o in f.omit {
            match o {
                OmitFile::Label(l) => omit.push(l),
                OmitFile::SetPhase([set, phase]) => {
                    omit_sets.push(assembly::set_from_v1(set, phase))
                }
            }
        }
        Structure {
            id: f.id,
            position: f.position,
            orientation_deg: f.orientation_deg,
            structure_type: f.structure_type,
            extension: f.extension,
            legs: f.legs,
            description: f.description,
            height_adjust: f.height_adjust,
            points,
            strings,
            wires,
            omit,
            omit_sets,
            members: f.members,
            routes: f.routes,
            weather_groups: f.weather_groups,
            soil_resistivity_ohm_m: f.soil_resistivity_ohm_m,
            earthing_resistance_ohm: f.earthing_resistance_ohm,
            local: f.local,
            load_cases: f.load_cases,
            no_load_cases: f.no_load_cases,
            foot_movements: f.foot_movements,
            // (An empty table: none.)
            foundation: f.foundation.filter(|x| !x.is_empty()),
            fields: f.fields,
        }
    }
}

/// One end of a section's span, or of a jumper: the wire point with set
/// `set` on a structure.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(from = "SectionPointFile")]
pub struct SectionPoint {
    /// Structure id.
    pub structure: String,
    /// Set number of the wire point.
    pub set: u32,
}

/// A section point as files give it (version 1 adds a phase:
/// [`assembly::set_from_v1`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionPointFile {
    structure: String,
    set: u32,
    #[serde(default)]
    phase: Option<u32>,
}

impl From<SectionPointFile> for SectionPoint {
    fn from(f: SectionPointFile) -> Self {
        SectionPoint {
            structure: f.structure,
            set: f.phase.map_or(f.set, |p| assembly::set_from_v1(f.set, p)),
        }
    }
}

impl SectionPoint {
    /// The point at set `set` of structure `structure`.
    pub fn new(structure: impl Into<String>, set: u32) -> Self {
        Self {
            structure: structure.into(),
            set,
        }
    }
}

/// How a section is strung, and its status.
///
/// `tension` and `sag` are sagging conditions of a section **in the
/// blocks** (unclipped): the wire rolls over the suspension clamps, so in
/// every weather case all its spans carry the same horizontal tension and
/// share the section's unstressed length (ruling-span behaviour); moving a
/// structure sags it again to its condition. `unstressed_lengths` is a
/// section **clipped in**: each span keeps its own unstressed length, so a
/// structure moved changes the spans next to it and the suspension strings
/// swing to balance them (the effect fades along the section).
///
/// A value in the blocks holds in a **condition** ([`StrungAt`]): as
/// strung (initial, the default), or after creep or after load — the
/// initial stringing is then worked back from it
/// ([`solve::worked_back`]), and it is higher than the value given.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Stringing {
    /// In the blocks: horizontal tension of every span at a temperature
    /// (still air).
    Tension {
        /// Horizontal tension per wire, N.
        horizontal_tension: f64,
        /// Cable temperature, °C.
        temperature: f64,
        /// The condition the tension holds in.
        #[serde(default, skip_serializing_if = "StrungAt::is_initial")]
        condition: StrungAt,
    },
    /// In the blocks: sagged to a catenary constant \\( C = H / w \\) at a
    /// temperature (still air): the horizontal tension is the constant
    /// times the bare weight per metre of the cable as strung (at the
    /// stringing temperature, [`solve::strung_cable`]), the same in every
    /// span.
    CatenaryConstant {
        /// Catenary constant, m.
        constant: f64,
        /// Cable temperature, °C.
        temperature: f64,
        /// The condition the constant holds in.
        #[serde(default, skip_serializing_if = "StrungAt::is_initial")]
        condition: StrungAt,
    },
    /// In the blocks: sagged to a sag at a temperature (still air) — in
    /// the ruling span (no `span`), or in span `span` (0 = first) — with
    /// the same horizontal tension in every span.
    Sag {
        /// Sag, m (largest vertical distance from the chord).
        sag: f64,
        /// Cable temperature, °C.
        temperature: f64,
        /// The span sagged (index); none: the ruling span.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<usize>,
        /// The condition the sag holds in.
        #[serde(default, skip_serializing_if = "StrungAt::is_initial")]
        condition: StrungAt,
    },
    /// Clipped in: the unstressed length of each span (per wire), at a
    /// temperature.
    UnstressedLengths {
        /// One length per span, metres.
        lengths: Vec<f64>,
        /// Temperature at which the lengths apply, °C.
        temperature: f64,
        /// The condition it was sagged to before clipping in (to go back
        /// to the blocks).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sagged: Option<Box<Stringing>>,
    },
}

impl Stringing {
    /// Whether the section is clipped in (else it is in the blocks).
    pub fn clipped(&self) -> bool {
        matches!(self, Stringing::UnstressedLengths { .. })
    }

    /// Temperature of the condition, °C.
    pub fn temperature(&self) -> f64 {
        match self {
            Stringing::Tension { temperature, .. }
            | Stringing::Sag { temperature, .. }
            | Stringing::CatenaryConstant { temperature, .. }
            | Stringing::UnstressedLengths { temperature, .. } => *temperature,
        }
    }

    /// A horizontal tension (N) at a temperature (°C), as strung (the
    /// initial condition).
    pub fn tension(horizontal_tension: f64, temperature: f64) -> Self {
        Stringing::Tension {
            horizontal_tension,
            temperature,
            condition: StrungAt::Initial,
        }
    }

    /// The condition its value holds in (a clipped-in section's lengths
    /// are always the initial cut lengths).
    pub fn condition(&self) -> StrungAt {
        match self {
            Stringing::Tension { condition, .. }
            | Stringing::Sag { condition, .. }
            | Stringing::CatenaryConstant { condition, .. } => *condition,
            Stringing::UnstressedLengths { .. } => StrungAt::Initial,
        }
    }

    /// Whether it needs line file version 15: a value in a final
    /// condition or a catenary constant (also in what a clipped-in section
    /// was sagged to before).
    pub fn since_version_15(&self) -> bool {
        match self {
            Stringing::CatenaryConstant { .. } => true,
            Stringing::Tension { condition, .. } | Stringing::Sag { condition, .. } => {
                !condition.is_initial()
            }
            Stringing::UnstressedLengths { sagged, .. } => {
                sagged.as_ref().is_some_and(|s| s.since_version_15())
            }
        }
    }
}

/// The condition a stringing value holds in (roadmap O22 item 3): written
/// `"initial"` (the default, not written), `"creep"` or `"load"`. The
/// weather cases of the final conditions are the line's creep-stretch
/// criteria ([`condition::CreepStretch`]). (Max Sag is a choice per
/// weather case, not a state a wire can be strung to.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrungAt {
    /// As strung.
    #[default]
    Initial,
    /// After the permanent stretch due to creep.
    Creep,
    /// After the permanent stretch due to the heaviest load.
    Load,
}

impl StrungAt {
    /// Whether it is the initial condition (the default).
    pub fn is_initial(&self) -> bool {
        *self == StrungAt::Initial
    }

    /// Its name in texts: `initial`, `after creep`, `after load`.
    pub fn label(self) -> &'static str {
        match self {
            StrungAt::Initial => "initial",
            StrungAt::Creep => "after creep",
            StrungAt::Load => "after load",
        }
    }

    /// Its name in files: `initial`, `creep`, `load`.
    pub fn name(self) -> &'static str {
        match self {
            StrungAt::Initial => "initial",
            StrungAt::Creep => "creep",
            StrungAt::Load => "load",
        }
    }

    /// From its name in files.
    pub fn parse(text: &str) -> Option<Self> {
        [StrungAt::Initial, StrungAt::Creep, StrungAt::Load]
            .into_iter()
            .find(|c| c.name() == text.trim())
    }

    /// The cable condition it is.
    pub fn as_condition(self) -> condition::Condition {
        match self {
            StrungAt::Initial => condition::Condition::Initial,
            StrungAt::Creep => condition::Condition::Creep,
            StrungAt::Load => condition::Condition::Load,
        }
    }
}

/// A place along a jumper, from its `from` end: a fraction of its length,
/// a length along it (m), or a horizontal distance along the line (m,
/// from `from`'s clamp). Written `{"fraction": 0.5}`, `{"length": 3}` or
/// `{"distance": 2.5}`; files before version 5 could give several, read
/// by their priority (a distance over a length over the fraction).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "JumperPlaceFile")]
pub enum JumperPlace {
    /// Fraction of its length from `from`, 0–1.
    Fraction(f64),
    /// Length along it from `from`, m.
    Length(f64),
    /// Horizontal distance from `from`'s clamp along the line, m.
    Distance(f64),
}

impl Default for JumperPlace {
    fn default() -> Self {
        Self::Fraction(0.0)
    }
}

/// A jumper place as files give it (one key, or several before
/// version 5).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JumperPlaceFile {
    #[serde(default)]
    fraction: f64,
    #[serde(default)]
    length: Option<f64>,
    #[serde(default)]
    distance: Option<f64>,
}

impl From<JumperPlaceFile> for JumperPlace {
    fn from(f: JumperPlaceFile) -> Self {
        match (f.distance, f.length) {
            (Some(d), _) => Self::Distance(d),
            (None, Some(l)) => Self::Length(l),
            (None, None) => Self::Fraction(f.fraction),
        }
    }
}

impl JumperPlace {
    /// The place given by a fraction, a length and a distance as files
    /// before version 5 could: a distance over a length over the
    /// fraction.
    pub fn from_parts(fraction: f64, length: Option<f64>, distance: Option<f64>) -> Self {
        JumperPlaceFile {
            fraction,
            length,
            distance,
        }
        .into()
    }

    /// Its fraction, when given by one (a support's), else 0.
    pub fn share(&self) -> f64 {
        match *self {
            Self::Fraction(f) => f,
            Self::Length(_) | Self::Distance(_) => 0.0,
        }
    }

    /// It holds: a fraction 0–1, a length or a distance ≥ 0.
    pub fn is_valid(&self) -> bool {
        match *self {
            Self::Distance(d) | Self::Length(d) => d.is_finite() && d >= 0.0,
            Self::Fraction(f) => (0.0..=1.0).contains(&f),
        }
    }

    /// Readable: `0.25`, `3 m along` or `2.5 m from the clamp`.
    pub fn text(&self) -> String {
        match self {
            Self::Distance(d) => format!("{d} m from the clamp"),
            Self::Length(l) => format!("{l} m along"),
            Self::Fraction(f) => format!("{f}"),
        }
    }
}

/// A labelled point along a jumper, with its object or bare.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JumperPoint {
    /// Label, unique on the jumper.
    pub label: String,
    /// Where along it.
    pub at: JumperPlace,
    /// What it is, in words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The object on it (one per point).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object: Option<LineObject>,
}

/// A place along a span: a horizontal fraction of it from its back point,
/// a horizontal distance from that point (m), or a station of the line
/// (m, along the alignment the span's structures stand on). Written
/// `{"fraction": 0.4}`, `{"distance": 30}` or `{"station": 1520}`; files
/// before version 5 could give several, read by their priority (a station
/// over a distance over the fraction).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "SpanPlaceFile")]
pub enum SpanPlace {
    /// Horizontal fraction of the span from its back point, 0–1.
    Fraction(f64),
    /// Horizontal distance from the back point, m.
    Distance(f64),
    /// Station of the line, m ([`Line::span_stations`]).
    Station(f64),
}

impl Default for SpanPlace {
    fn default() -> Self {
        Self::Fraction(0.0)
    }
}

/// A span place as files give it (one key, or several before version 5).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpanPlaceFile {
    #[serde(default)]
    fraction: f64,
    #[serde(default)]
    distance: Option<f64>,
    #[serde(default)]
    station: Option<f64>,
}

impl From<SpanPlaceFile> for SpanPlace {
    fn from(f: SpanPlaceFile) -> Self {
        match (f.station, f.distance) {
            (Some(s), _) => Self::Station(s),
            (None, Some(d)) => Self::Distance(d),
            (None, None) => Self::Fraction(f.fraction),
        }
    }
}

impl SpanPlace {
    /// At `fraction` of the span.
    pub fn at_fraction(fraction: f64) -> Self {
        Self::Fraction(fraction)
    }

    /// The place given by a fraction, a distance and a station as files
    /// before version 5 could: a station over a distance over the
    /// fraction.
    pub fn from_parts(fraction: f64, distance: Option<f64>, station: Option<f64>) -> Self {
        SpanPlaceFile {
            fraction,
            distance,
            station,
        }
        .into()
    }

    /// At `distance` m from the back point.
    pub fn at_distance(distance: f64) -> Self {
        Self::Distance(distance)
    }

    /// At station `station` m of the line.
    pub fn at_station(station: f64) -> Self {
        Self::Station(station)
    }

    /// The fraction, when given by one.
    pub fn fraction(&self) -> Option<f64> {
        match self {
            Self::Fraction(f) => Some(*f),
            _ => None,
        }
    }

    /// The distance, when given by one.
    pub fn distance(&self) -> Option<f64> {
        match self {
            Self::Distance(d) => Some(*d),
            _ => None,
        }
    }

    /// The station, when given by one.
    pub fn station(&self) -> Option<f64> {
        match self {
            Self::Station(s) => Some(*s),
            _ => None,
        }
    }

    /// Its fraction of a span `horizontal` m long (a station: turned into
    /// a fraction first, [`Line::section_with_fractions`]; 0 here).
    pub fn fraction_of(&self, horizontal: f64) -> f64 {
        match *self {
            Self::Fraction(f) => f,
            Self::Distance(d) if horizontal > 0.0 => d / horizontal,
            Self::Distance(_) | Self::Station(_) => 0.0,
        }
    }

    /// Readable: `0.25`, `120 m` or `st. 1520 m`.
    pub fn text(&self) -> String {
        match self {
            Self::Station(s) => format!("st. {s} m"),
            Self::Distance(d) => format!("{d} m"),
            Self::Fraction(f) => format!("{f}"),
        }
    }
}

/// A point on a span of a section: where a spacer (or later another
/// string) is clamped on the conductor ([`Spacer`]).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpanPoint {
    /// Label, unique on the section.
    pub label: String,
    /// Span index (0 = first span of the section).
    pub span: usize,
    /// Where along the span.
    pub at: SpanPlace,
    /// What it is, in words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The object on it (one per point): a body or a clamp; none: a bare
    /// point (the end of a spread object, a spacer's end).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object: Option<LineObject>,
}

/// A span point of a section, by the section's id and the point's label.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpanPointRef {
    /// Section id.
    pub section: String,
    /// The span point's label.
    pub point: String,
}

/// An interphase spacer: an insulator string between span points of two
/// conductors of the same span, keeping them apart. Fitted after
/// stringing; the sections it joins are solved together, by finite
/// elements only (not the ruling span).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spacer {
    /// Unique id.
    pub id: String,
    /// What it is, in words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// One end.
    pub a: SpanPointRef,
    /// The other end.
    pub b: SpanPointRef,
    /// Insulator library label (`.ohli`): its weight, wind area, stiffness.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insulator: Option<String>,
    /// Its length, m (none: the distance between its ends where the
    /// wires hang at stringing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// Weight, N (half at each end).
    #[serde(default)]
    pub weight: f64,
    /// Wind area, m².
    #[serde(default)]
    pub wind_area: f64,
    /// Axial stiffness EA, N (none: the insulator's, else the default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stiffness: Option<f64>,
    /// Compression it may take, N (none: tension only); beyond, flagged.
    /// New spacers take the project's default ([`Defaults`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compression: Option<f64>,
    /// Values of columns added by plugins, by `plugin.column`.
    #[serde(default, skip_serializing_if = "Fields::is_empty")]
    pub fields: Fields,
}

/// The default spacer compression limit, N.
pub const DEFAULT_SPACER_COMPRESSION: f64 = 10_000.0;

/// The project's default values (Criteria › Default values): what new
/// objects start with and what the calculations take where an object, a
/// cable, a case or a rule file gives no value of its own; exported and
/// imported as a file ([`DEFAULTS_FILE_FORMAT`]). Every value is listed
/// in [`DEFAULT_FIELDS`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Defaults {
    /// A new spacer's compression limit, N.
    pub spacer_compression: f64,
    /// The angle a jumper leaves its clamps at, from its tension string,
    /// turned towards the load, °.
    pub jumper_exit_angle_deg: f64,
    /// A jumper's estimated bending stiffness: this share of its cable's
    /// solid-bar stiffness, 0–1.
    pub jumper_stiffness_factor: f64,
    /// A new jumper support clamp's length, m.
    pub jumper_clamp_length: f64,
    /// An insulator string's (or spacer's) axial stiffness EA, N.
    pub insulator_stiffness: f64,
    /// A weather case's air density factor Q (P = Q·V²), Pa/(m/s)².
    pub air_density_factor: f64,
    /// A conductor's emissivity (thermal rating).
    pub thermal_emissivity: f64,
    /// A conductor's solar absorptivity.
    pub thermal_absorptivity: f64,
    /// A conductor's surface roughness R_s (CIGRE).
    pub thermal_roughness: f64,
    /// The ground's albedo (CIGRE solar heating).
    pub thermal_albedo: f64,
    /// The time step of thermal transients, s.
    pub thermal_time_step: f64,
    /// Clearance windows: the step of the wind pressure, Pa.
    pub clearance_wind_step: f64,
    /// Clearances to points: the horizontal band of vertical clearances, m.
    pub clearance_vertical_band: f64,
    /// Clearances: the search margin around the wires, m.
    pub clearance_search_margin: f64,
    /// Vertical clearance zones: the half width across the line, m.
    pub clearance_zone_width: f64,
    /// Vertical clearance zones: the depth of a slice along the line, m.
    pub clearance_zone_depth: f64,
}

impl Defaults {
    /// The program's values (the one place they are given; `ohl_thermal`
    /// and `ohl_clearance` take theirs from here).
    pub const PROGRAM: Self = Self {
        spacer_compression: DEFAULT_SPACER_COMPRESSION,
        jumper_exit_angle_deg: jumper::DEFAULT_TERMINAL_ANGLE_DEG,
        jumper_stiffness_factor: jumper::DEFAULT_STIFFNESS_FACTOR,
        jumper_clamp_length: DEFAULT_CLAMP_LENGTH,
        insulator_stiffness: solve::DEFAULT_INSULATOR_STIFFNESS,
        air_density_factor: ohl_weather::DEFAULT_AIR_DENSITY_FACTOR,
        thermal_emissivity: 0.8,
        thermal_absorptivity: 0.8,
        thermal_roughness: 0.1,
        thermal_albedo: 0.1,
        thermal_time_step: 10.0,
        clearance_wind_step: 50.0,
        clearance_vertical_band: 0.5,
        clearance_search_margin: 5.0,
        clearance_zone_width: 1.0,
        clearance_zone_depth: 0.2,
    };
}

impl Default for Defaults {
    fn default() -> Self {
        Self::PROGRAM
    }
}

/// One of the project's default values: where it is in the file, its
/// unit, its range, in words; read and written through `get` / `set`.
#[derive(Clone, Copy)]
pub struct DefaultField {
    /// Its section of the file (`[jumper]`).
    pub section: &'static str,
    /// Its key there.
    pub key: &'static str,
    /// Its unit in the file and the window (empty: a number).
    pub unit: &'static str,
    /// Lowest value; `low_open`: the lowest itself not allowed.
    pub low: f64,
    /// The lowest value is not allowed.
    pub low_open: bool,
    /// Highest value (allowed).
    pub high: f64,
    /// Title in the window.
    pub title: &'static str,
    /// What it is.
    pub help: &'static str,
    /// Reads it.
    pub get: fn(&Defaults) -> f64,
    /// Sets it.
    pub set: fn(&mut Defaults, f64),
}

impl std::fmt::Debug for DefaultField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.section, self.key)
    }
}

macro_rules! default_field {
    ($section:literal, $key:literal, $field:ident, $unit:literal, $low:expr, $open:expr, $high:expr, $title:literal, $help:literal) => {
        DefaultField {
            section: $section,
            key: $key,
            unit: $unit,
            low: $low,
            low_open: $open,
            high: $high,
            title: $title,
            help: $help,
            get: |d| d.$field,
            set: |d, v| d.$field = v,
        }
    };
}

/// Every default value of a project, in the order of the file and the
/// window.
pub const DEFAULT_FIELDS: &[DefaultField] = &[
    default_field!(
        "spacer",
        "compression",
        spacer_compression,
        "N",
        0.0,
        false,
        f64::INFINITY,
        "spacer compression limit",
        "The compression a new spacer may take; beyond, it is flagged"
    ),
    default_field!(
        "jumper",
        "exit_angle",
        jumper_exit_angle_deg,
        "°",
        0.0,
        false,
        90.0,
        "jumper exit angle",
        "The angle a jumper leaves its clamps at, from its tension string, turned towards the load (a jumper giving none)"
    ),
    default_field!(
        "jumper",
        "stiffness_factor",
        jumper_stiffness_factor,
        "",
        0.0,
        true,
        1.0,
        "jumper stiffness factor",
        "A jumper's estimated bending stiffness: this share of its wire's solid-bar stiffness (a jumper giving no EI nor factor)"
    ),
    default_field!(
        "jumper",
        "clamp_length",
        jumper_clamp_length,
        "m",
        0.0,
        true,
        1.0,
        "jumper support clamp length",
        "The length a new support clamp of a jumper starts with"
    ),
    default_field!(
        "insulator",
        "stiffness",
        insulator_stiffness,
        "N",
        0.0,
        true,
        f64::INFINITY,
        "insulator stiffness EA",
        "Axial stiffness of a string or a spacer giving none (nor its insulator)"
    ),
    default_field!(
        "weather",
        "air_density_factor",
        air_density_factor,
        "",
        0.0,
        true,
        10.0,
        "air density factor Q",
        "P = Q·V², Pa/(m/s)², for a weather case giving none: its wind velocity from its pressure"
    ),
    default_field!(
        "thermal",
        "emissivity",
        thermal_emissivity,
        "",
        0.0,
        false,
        1.0,
        "emissivity",
        "A conductor's emissivity, when neither its wire type nor the ambient case gives one"
    ),
    default_field!(
        "thermal",
        "absorptivity",
        thermal_absorptivity,
        "",
        0.0,
        false,
        1.0,
        "solar absorptivity",
        "A conductor's solar absorptivity, when neither its wire type nor the ambient case gives one"
    ),
    default_field!(
        "thermal",
        "roughness",
        thermal_roughness,
        "",
        0.0,
        false,
        10.0,
        "surface roughness",
        "A conductor's surface roughness R_s (CIGRE), when the ambient case gives none"
    ),
    default_field!(
        "thermal",
        "albedo",
        thermal_albedo,
        "",
        0.0,
        false,
        1.0,
        "ground albedo",
        "The ground's albedo (CIGRE solar heating), when the ambient case gives none"
    ),
    default_field!(
        "thermal",
        "time_step",
        thermal_time_step,
        "s",
        0.0,
        true,
        3600.0,
        "transient time step",
        "Time step of thermal transients"
    ),
    default_field!(
        "clearance",
        "wind_step",
        clearance_wind_step,
        "Pa",
        0.0,
        true,
        10_000.0,
        "wind pressure step",
        "Clearance windows, stepped wind: the step of the wind pressure, when the rule file's [wind] gives none"
    ),
    default_field!(
        "clearance",
        "vertical_band",
        clearance_vertical_band,
        "m",
        0.0,
        false,
        1000.0,
        "vertical band",
        "Vertical clearances to points: the horizontal band around the wire, when a rule gives none"
    ),
    default_field!(
        "clearance",
        "search_margin",
        clearance_search_margin,
        "m",
        0.0,
        false,
        1000.0,
        "search margin",
        "Clearances: the margin around the wires the targets are searched in, when a rule gives none"
    ),
    default_field!(
        "clearance",
        "zone_width",
        clearance_zone_width,
        "m",
        0.0,
        true,
        1000.0,
        "zone half width",
        "Vertical clearance windows: the zone's half width across the line a new window starts with"
    ),
    default_field!(
        "clearance",
        "zone_depth",
        clearance_zone_depth,
        "m",
        0.0,
        true,
        1000.0,
        "zone slice depth",
        "Vertical clearance windows: the depth of a slice along the line a new window starts with"
    ),
];

/// File format id of exported default values.
pub const DEFAULTS_FILE_FORMAT: &str = "ohl-defaults";
/// Newest version read.
pub const DEFAULTS_FILE_VERSION: u32 = 1;
/// File extension of exported default values.
pub const DEFAULTS_FILE_EXTENSION: &str = "ohldef";

impl Defaults {
    /// Nothing changed from the program's.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// As a file (TOML): every value, by section, in its unit, with what
    /// it is.
    pub fn to_text(&self) -> String {
        use std::fmt::Write as _;
        let mut out = format!(
            "# Default values of an OpenOHL project (Criteria › Default values).\n\
             format = \"{DEFAULTS_FILE_FORMAT}\"\nversion = {DEFAULTS_FILE_VERSION}\n"
        );
        let mut section = "";
        for f in DEFAULT_FIELDS {
            if f.section != section {
                section = f.section;
                let _ = write!(out, "\n[{section}]\n");
            }
            let v = (f.get)(self);
            let _ = writeln!(out, "# {}.", f.help);
            if f.unit.is_empty() {
                let _ = writeln!(out, "{} = {v:?}", f.key);
            } else {
                let _ = writeln!(out, "{} = \"{v} {}\"", f.key, f.unit);
            }
        }
        out
    }

    /// Reads a file; values not given keep the program's defaults.
    pub fn parse(text: &str) -> Result<Self, String> {
        let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        ohl_core::files::check_header(
            table.get("format").and_then(|v| v.as_str()),
            table
                .get("version")
                .and_then(toml::Value::as_integer)
                .map(|v| v as u32),
            DEFAULTS_FILE_FORMAT,
            DEFAULTS_FILE_VERSION,
            "default values",
        )?;
        let mut d = Self::default();
        for (key, value) in &table {
            if key == "format" || key == "version" {
                continue;
            }
            let Some(section) = value.as_table() else {
                return Err(format!("unknown key \"{key}\""));
            };
            for (k, v) in section {
                let f = DEFAULT_FIELDS
                    .iter()
                    .find(|f| f.section == key && f.key == k)
                    .ok_or_else(|| format!("unknown default value [{key}] {k}"))?;
                let what = format!("[{key}] {k}");
                let number = match v {
                    toml::Value::Float(x) => *x,
                    toml::Value::Integer(i) => *i as f64,
                    toml::Value::String(s) => {
                        use ohl_core::units::{Force, Length, Stress};
                        let as_unit = |v: &toml::Value| -> Option<f64> {
                            match f.unit {
                                "N" => v.clone().try_into::<Force>().ok().map(|x| x.si()),
                                "m" => v.clone().try_into::<Length>().ok().map(|x| x.si()),
                                "Pa" => v.clone().try_into::<Stress>().ok().map(|x| x.si()),
                                _ => None,
                            }
                        };
                        let t = s.trim();
                        let plain = if f.unit.is_empty() {
                            t
                        } else {
                            t.strip_suffix(f.unit).unwrap_or(t).trim_end()
                        };
                        match plain.parse::<f64>() {
                            Ok(x) => x,
                            Err(_) => as_unit(v).ok_or_else(|| {
                                format!("{what}: \"{s}\" is not a number of {}", f.unit)
                            })?,
                        }
                    }
                    _ => return Err(format!("{what}: give a number")),
                };
                (f.set)(&mut d, number);
            }
        }
        d.validate()?;
        Ok(d)
    }

    /// The values hold (each in its range).
    pub fn validate(&self) -> Result<(), String> {
        for f in DEFAULT_FIELDS {
            let v = (f.get)(self);
            let low_ok = if f.low_open { v > f.low } else { v >= f.low };
            if !(v.is_finite() && low_ok && v <= f.high) {
                let low = if f.low_open { ">" } else { "≥" };
                let high = if f.high.is_finite() {
                    format!(" and ≤ {}", f.high)
                } else {
                    String::new()
                };
                return Err(format!("the {} must be {low} {}{high}", f.title, f.low));
            }
        }
        Ok(())
    }
}

fn is_false(x: &bool) -> bool {
    !*x
}

pub(crate) fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

/// `prefix` and the first number for which `is_taken` is false.
fn first_free_label(prefix: &str, is_taken: impl Fn(&str) -> bool) -> String {
    (1..)
        .map(|k| format!("{prefix}{k}"))
        .find(|l| !is_taken(l))
        .expect("a free label")
}

/// `prefix` and the first number not a label of `taken`.
fn free_label(taken: &[SpanPoint], prefix: &str) -> String {
    first_free_label(prefix, |l| taken.iter().any(|p| p.label == l))
}

/// A label `{prefix}1`, `{prefix}2`… not taken by `taken` (a jumper's
/// points).
fn free_point_label(taken: &[JumperPoint], prefix: &str) -> String {
    first_free_label(prefix, |l| taken.iter().any(|p| p.label == l))
}

/// A section's own conditions for display ([`Section::own_conditions`];
/// decided 2026-12-06).
#[derive(Debug, Clone, PartialEq)]
pub enum OwnConditions {
    /// Its conditions: its first display case, or still air without ice,
    /// its conductor temperature replaced by its display temperature when
    /// it has one (then named after it: "max temperature at 26.5 °C",
    /// "still air at 26.5 °C").
    Case(ohl_weather::WeatherCase),
    /// Neither a display case nor a display temperature.
    None,
    /// Its first display case is not among the weather cases (its name):
    /// nothing is put in its place.
    Unknown(String),
}

/// The name of still air without ice at a section's display temperature
/// ([`Section::own_conditions`]).
pub fn still_air_name(celsius: f64) -> String {
    format!("still air at {celsius} °C")
}

impl Section {
    /// Whether it has a display setting saved with the line (display
    /// cases or a display temperature; line file version 26).
    pub fn has_display(&self) -> bool {
        !self.display_cases.is_empty() || self.display_temperature_c.is_some()
    }

    /// Its own conditions for display among the weather cases `weather`
    /// (decided 2026-12-06): its first display case if it has one, else
    /// still air without ice (standard air: no air density factor, no
    /// ambient temperature) — with its conductor temperature replaced by
    /// its display temperature when it has one, the case then named after
    /// it (`"<case> at T °C"`, [`still_air_name`]; T as written, so two
    /// temperatures never share a name). A first display case not among
    /// `weather`: [`OwnConditions::Unknown`], nothing in its place.
    pub fn own_conditions(&self, weather: &[ohl_weather::WeatherCase]) -> OwnConditions {
        let base = match self.display_cases.first() {
            Some(name) => match weather.iter().find(|w| w.name == *name) {
                Some(w) => Some(w.clone()),
                None => return OwnConditions::Unknown(name.clone()),
            },
            None => None,
        };
        match (base, self.display_temperature_c) {
            (Some(w), None) => OwnConditions::Case(w),
            (Some(mut w), Some(t)) => {
                w.name = format!("{} at {t} °C", w.name);
                w.temperature = ohl_core::units::Temperature::from_celsius(t);
                OwnConditions::Case(w)
            }
            (None, Some(t)) => OwnConditions::Case(ohl_weather::WeatherCase::still(
                &still_air_name(t),
                ohl_core::units::Temperature::from_celsius(t),
            )),
            (None, None) => OwnConditions::None,
        }
    }

    /// Adds point load `l` (as older files gave it): a point labelled
    /// `L1`, `L2`… holding its object, its label as the point's
    /// description.
    pub fn add_point_load(&mut self, l: &SpanLoad) -> String {
        let label = free_label(&self.span_points, "L");
        self.span_points.push(SpanPoint {
            label: label.clone(),
            span: l.span,
            at: l.place(),
            description: l.label.clone(),
            object: Some(l.object()),
        });
        label
    }

    /// Adds spread load `l` (as older files gave it): two bare points at
    /// its ends and a spread object between them.
    pub fn add_spread_load(&mut self, l: &SpreadLoad) {
        let mut ends = Vec::new();
        for at in [l.start, l.end] {
            let label = free_label(&self.span_points, "S");
            self.span_points.push(SpanPoint {
                label: label.clone(),
                span: l.span,
                at,
                description: String::new(),
                object: None,
            });
            ends.push(label);
        }
        self.spreads.push(SpreadObject {
            label: l.label.clone(),
            from: ends[0].clone(),
            to: ends[1].clone(),
            type_id: None,
            load: l.load,
            per_subconductor: false,
        });
    }

    /// Its points' objects, to change them.
    pub fn objects_mut(&mut self) -> impl Iterator<Item = &mut LineObject> {
        self.span_points
            .iter_mut()
            .filter_map(|p| p.object.as_mut())
    }

    /// Removes its points holding a body (its point loads).
    pub fn clear_point_loads(&mut self) {
        self.span_points.retain(|p| {
            !p.object
                .as_ref()
                .is_some_and(|o| o.kind == ObjectKind::Body)
        });
    }

    /// The points with a body or a clamp: (span, place, object).
    pub fn objects(&self) -> impl Iterator<Item = (&SpanPoint, &LineObject)> {
        self.span_points
            .iter()
            .filter_map(|p| p.object.as_ref().map(|o| (p, o)))
    }

    /// Its spread objects as loads between the places of their points,
    /// each on the whole bundle ([`SpreadObject::bundle_load`]: a load
    /// on each subconductor times the bundle); those whose points are not
    /// on one span left out (the validation refuses them).
    pub fn spread_loads(&self) -> Vec<objects::SpreadStretch> {
        self.spreads
            .iter()
            .enumerate()
            .filter_map(|(index, s)| {
                let p = |l: &str| self.span_points.iter().find(|p| p.label == l);
                let (a, b) = (p(&s.from)?, p(&s.to)?);
                (a.span == b.span).then(|| objects::SpreadStretch {
                    span: a.span,
                    start: a.at,
                    end: b.at,
                    load: s.bundle_load(self.bundle),
                    label: s.label.clone(),
                    index,
                })
            })
            .collect()
    }

    /// The indices of its spread objects starting or ending at point
    /// `label`.
    pub fn spreads_at(&self, label: &str) -> Vec<usize> {
        self.spreads
            .iter()
            .enumerate()
            .filter(|(_, s)| s.from == label || s.to == label)
            .map(|(k, _)| k)
            .collect()
    }
}

/// A wire section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "SectionFile")]
pub struct Section {
    /// What it is, in words (free text).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Unique id.
    pub id: String,
    /// Cable id in the wire libraries (`.ohlw`).
    pub cable: String,
    /// The name of the circuit ([`circuits::Circuit`], one of the line's
    /// `circuits`) its conductor path is in (all its sections give the
    /// same; empty: none). Files before version 5: `circuit`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub circuit_name: String,
    /// Phase label.
    #[serde(default)]
    pub phase_label: String,
    /// Electrical system (id in the line's `systems`) whose phase
    /// `phase_label` this section carries — given once per conductor path
    /// (sections joined by jumpers follow). None on the whole path: earthed
    /// (earth wire, OPGW). See [`electrical`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// Subconductors per phase (1 = single wire). Each subconductor carries
    /// the same tension and loads; the solve follows one subconductor (the
    /// bundle's centre line) with its share of the insulator weight.
    #[serde(default = "one")]
    pub bundle: u32,
    /// Bundles: distance between neighbouring subconductors, m (e.g. 0.4).
    /// They sit evenly on a circle around the centre line, in the plane
    /// across the wire ([`Section::bundle_offsets`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_spacing: Option<f64>,
    /// Bundles: rotation of the arrangement, degrees counter-clockwise
    /// looking ahead (default 0: a flat bottom — two side by side, three
    /// with one on top, four in a square).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_rotation_deg: Option<f64>,
    /// Attachment points in line order (first and last: strain points).
    pub points: Vec<SectionPoint>,
    /// Stringing.
    pub stringing: Stringing,
    /// Labelled points on its spans, each with its object (a body, a
    /// clamp) or bare.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub span_points: Vec<SpanPoint>,
    /// Objects spread between two of its points.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spreads: Vec<SpreadObject>,
    /// Display colour (`#rrggbb`), overriding the phase colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Cable condition and method it is solved with (default Initial FE).
    #[serde(default, skip_serializing_if = "condition::Calculation::is_default")]
    pub calculation: condition::Calculation,
    /// Its weather case groups (of the weather case file, by name): a
    /// check with the section override ticked takes on it only its cases
    /// that are in these groups (decided 2026-10-25: e.g. the snow load
    /// varying along the line; none: the check's cases). Nothing is
    /// solved again for them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weather_groups: Vec<String>,
    /// Local winds (roadmap O15, decided 2026-10-25: "a factor, for every
    /// wind case"): spans whose wind is the weather case's times a factor
    /// of their own (e.g. 1.2 on an exposed ridge, 0.7 in a sheltered
    /// valley), in every weather case with wind, wherever the case's wind
    /// acts on the wires ([`Section::wind_factor`]). A span not listed
    /// takes the case's wind (factor 1). Line file version 9.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wind_factors: Vec<SpanWind>,
    /// Local ice (decided 2026-11-03, with the structures' local
    /// conditions): spans whose ice (and wet snow) is the weather case's
    /// times a factor of their own, in every case with ice
    /// ([`Section::ice_factor`]); a span not listed takes the case's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ice_factors: Vec<SpanWind>,
    /// Values of columns added by plugins, by `plugin.column`
    /// ([`Fields`]).
    #[serde(default, skip_serializing_if = "Fields::is_empty")]
    pub fields: Fields,
    /// The weather cases it is drawn in (by name, of the weather case
    /// file; decided 2026-12-06): the first gives its own conditions in
    /// the case "Each section's own case (Sections table)" and the
    /// reference state of that name ([`Section::own_conditions`]); the
    /// others are drawn beside it. Display only: nothing solved for the
    /// checks reads it. A name not among the weather cases is listed
    /// where it is used, nothing put in its place. Line file version 26,
    /// written only when set.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub display_cases: Vec<String>,
    /// Its conductor temperature for display, °C (decided 2026-12-06:
    /// e.g. a thermal calculation of the conductor at the time of a
    /// scan): in its own conditions it replaces the temperature of its
    /// first display case — of still air without ice when it has none.
    /// Display only. Line file version 26, written only when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_temperature_c: Option<f64>,
    /// A load case's own weather on some of its spans, for one solve
    /// (decided 2026-11-29, a load case's `[[case.spans]]` in `ohl_loads`:
    /// unbalanced ice and wind, relative to the structure the loads are
    /// for). **Never in files**: empty in every line read, set only on a
    /// copy of the line a load case solves. Read by the finite-element
    /// solve as each span's own case (clipped in, as
    /// [`solve::SpanCases`]): its ice and wind times these factors over its
    /// local ones, and an added weight; and by the jumpers at its ends
    /// ([`Line::jumper_case_factors`]). The final state (creep, load) and
    /// the ruling span take the line's own factors only. Empty: the
    /// section solved as before, bit for bit.
    #[serde(skip)]
    pub case_spans: Vec<CaseSpan>,
}

/// A span's weather in one load case ([`Section::case_spans`]): factors
/// on the case's ice load and wind pressure there (over its local ones),
/// and an added vertical load.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaseSpan {
    /// The span (0 = the section's first).
    pub span: usize,
    /// The factor on the ice **load** (weight per metre of wire): a load
    /// given scaled; a thickness made the one whose ice weighs that much
    /// on the wire at the same density
    /// ([`ohl_weather::WeatherCase::with_ice_load_factor`]), so the iced
    /// diameter the wind meets follows.
    pub ice: f64,
    /// The factor on the wind pressure.
    pub wind: f64,
    /// An added downward load, N per metre of each subconductor (as cut,
    /// as its own weight), with no wind area (e.g. a fictitious overload
    /// of a code's longitudinal security case).
    pub weight: f64,
}

/// A span's local wind ([`Section::wind_factors`]): the factor on the
/// weather case's wind pressure there.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpanWind {
    /// The span (0 = the section's first, as span points count them).
    pub span: usize,
    /// The factor on the case's wind pressure, 0 to
    /// [`MAX_WIND_FACTOR`].
    pub factor: f64,
}

/// The largest local wind factor a span may be given.
pub const MAX_WIND_FACTOR: f64 = 10.0;

/// Local winds as written in words ([`Section::wind_factors_text`]):
/// `2–4: 1.2; 6: 0.7` — spans counted from 1, a run `a–b` (or `a-b`), a
/// factor each, separated by `;`; empty: none. Spans past `spans` (the
/// section's number of spans), a factor out of 0 to [`MAX_WIND_FACTOR`]
/// or a span given twice are refused, saying which. A factor of 1 is
/// left out (the case's wind).
pub fn parse_wind_factors(text: &str, spans: usize) -> Result<Vec<SpanWind>, String> {
    let mut out: Vec<SpanWind> = Vec::new();
    for part in text.split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let (range, factor) = part
            .split_once(':')
            .ok_or_else(|| format!("\"{part}\": write span: factor, e.g. 2–4: 1.2"))?;
        let factor: f64 = factor
            .trim()
            .parse()
            .map_err(|_| format!("\"{part}\": the factor is not a number"))?;
        if !(factor.is_finite() && (0.0..=MAX_WIND_FACTOR).contains(&factor)) {
            return Err(format!("\"{part}\": a factor from 0 to {MAX_WIND_FACTOR}"));
        }
        let range = range.trim().replace('–', "-");
        let (a, b) = match range.split_once('-') {
            Some((a, b)) => (a.trim().to_owned(), b.trim().to_owned()),
            None => (range.clone(), range.clone()),
        };
        let span = |t: &str| -> Result<usize, String> {
            t.parse::<usize>()
                .ok()
                .filter(|n| (1..=spans).contains(n))
                .ok_or_else(|| format!("\"{part}\": spans 1 to {spans}"))
        };
        let (a, b) = (span(&a)?, span(&b)?);
        if a > b {
            return Err(format!("\"{part}\": the first span after the last"));
        }
        for s in a - 1..b {
            if out.iter().any(|w| w.span == s) {
                return Err(format!("span {} given twice", s + 1));
            }
            if factor != 1.0 {
                out.push(SpanWind { span: s, factor });
            }
        }
    }
    out.sort_by_key(|w| w.span);
    Ok(out)
}

/// Span factors in words (`2–4: 1.2; 6: 0.7`, spans counted from 1,
/// runs of equal factors joined).
fn span_factors_text(factors: &[SpanWind]) -> String {
    let mut runs: Vec<(usize, usize, f64)> = Vec::new();
    for w in factors {
        match runs.last_mut() {
            Some((_, last, f)) if *last + 1 == w.span && *f == w.factor => *last = w.span,
            _ => runs.push((w.span, w.span, w.factor)),
        }
    }
    runs.iter()
        .map(|(a, b, f)| {
            if a == b {
                format!("{}: {f}", a + 1)
            } else {
                format!("{}–{}: {f}", a + 1, b + 1)
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// Local ice as written in words ([`Section::ice_factors_text`]): the
/// format and limits of [`parse_wind_factors`] (a factor on the case's
/// ice and wet snow, 1 left out).
pub fn parse_ice_factors(text: &str, spans: usize) -> Result<Vec<SpanWind>, String> {
    parse_wind_factors(text, spans)
}

fn one() -> u32 {
    1
}

/// A section as written in files, older ones included: point loads and
/// spread loads of their own (before points and objects) are read into
/// points with objects ([`Section`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionFile {
    #[serde(default)]
    description: String,
    id: String,
    cable: String,
    #[serde(default, alias = "circuit")]
    circuit_name: String,
    #[serde(default)]
    phase_label: String,
    #[serde(default)]
    system: Option<String>,
    #[serde(default = "one")]
    bundle: u32,
    #[serde(default)]
    bundle_spacing: Option<f64>,
    #[serde(default)]
    bundle_rotation_deg: Option<f64>,
    points: Vec<SectionPoint>,
    stringing: Stringing,
    #[serde(default)]
    loads: Vec<SpanLoad>,
    #[serde(default)]
    spread_loads: Vec<SpreadLoad>,
    #[serde(default)]
    span_points: Vec<SpanPoint>,
    #[serde(default)]
    spreads: Vec<SpreadObject>,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    calculation: condition::Calculation,
    #[serde(default)]
    weather_groups: Vec<String>,
    #[serde(default)]
    wind_factors: Vec<SpanWind>,
    #[serde(default)]
    ice_factors: Vec<SpanWind>,
    #[serde(default)]
    fields: Fields,
    #[serde(default)]
    display_cases: Vec<String>,
    #[serde(default)]
    display_temperature_c: Option<f64>,
}

impl From<SectionFile> for Section {
    fn from(f: SectionFile) -> Self {
        let mut s = Section {
            description: f.description,
            id: f.id,
            cable: f.cable,
            circuit_name: f.circuit_name,
            phase_label: f.phase_label,
            system: f.system,
            bundle: f.bundle,
            bundle_spacing: f.bundle_spacing,
            bundle_rotation_deg: f.bundle_rotation_deg,
            points: f.points,
            stringing: f.stringing,
            span_points: f.span_points,
            spreads: f.spreads,
            color: f.color,
            calculation: f.calculation,
            weather_groups: f.weather_groups,
            wind_factors: f.wind_factors,
            ice_factors: f.ice_factors,
            fields: f.fields,
            display_cases: f.display_cases,
            display_temperature_c: f.display_temperature_c,
            case_spans: Vec::new(),
        };
        for l in f.loads {
            s.add_point_load(&l);
        }
        for l in f.spread_loads {
            s.add_spread_load(&l);
        }
        s
    }
}

impl Structure {
    /// The structure moved to `position`, with its points, wire points and
    /// stick drawing.
    pub fn moved_to(&self, position: Point) -> Structure {
        let d = [
            position[0] - self.position[0],
            position[1] - self.position[1],
            position[2] - self.position[2],
        ];
        let mut moved = self.clone();
        moved.position = position;
        for p in moved.points_mut() {
            for k in 0..3 {
                p[k] += d[k];
            }
        }
        moved
    }
}

/// The position of a subconductor at `offset` (across, up — see
/// [`Section::bundle_offsets`]) from the centre-line point `q` of a wire
/// running from `a` to `b`: across is horizontal, to the right looking from
/// `a` to `b`; up is the vertical made square to the wire.
pub fn bundle_point(q: Point, a: Point, b: Point, offset: [f64; 2]) -> Point {
    let t = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let len = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
    let t = if len > 0.0 {
        t.map(|v| v / len)
    } else {
        [1.0, 0.0, 0.0]
    };
    let h = t[0].hypot(t[1]);
    let across = if h > 1e-12 {
        [t[1] / h, -t[0] / h, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let up = {
        let u = [-t[2] * t[0], -t[2] * t[1], 1.0 - t[2] * t[2]];
        let n = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
        if n > 1e-12 {
            u.map(|v| v / n)
        } else {
            [0.0, 1.0, 0.0]
        }
    };
    [0, 1, 2].map(|k| q[k] + offset[0] * across[k] + offset[1] * up[k])
}

/// For each span of `new`, the spans of `old` it lies over, found by the
/// old points at or next around its two ends: one (a span kept or turned,
/// or a piece of one split by points put in it), several (spans joined
/// where old points were taken out), none (its ends on no old points'
/// run).
fn old_spans_over(old: &[SectionPoint], new: &[SectionPoint]) -> Vec<Vec<usize>> {
    let at: Vec<Option<usize>> = new
        .iter()
        .map(|p| old.iter().position(|o| o == p))
        .collect();
    (0..new.len().saturating_sub(1))
        .map(|j| {
            let before = at[..=j].iter().rev().find_map(|&o| o);
            let after = at[j + 1..].iter().find_map(|&o| o);
            match (before, after) {
                (Some(a), Some(b)) if a != b => (a.min(b)..a.max(b)).collect(),
                _ => Vec::new(),
            }
        })
        .collect()
}

impl Section {
    /// The piece of this section from point `from` to point `to` (spans
    /// `from..to`), as section `id` (decided 2026-10-27: a section split
    /// where an imported variant's stretch ends): its span points, spreads,
    /// local winds, local ice and a load case's own weather
    /// ([`Section::case_spans`]) of those spans (renumbered), its stringing — a
    /// clipped-in section's lengths of those spans, a sag given in a span
    /// outside the piece taken in the ruling span instead. A spread with an
    /// end outside the piece is left out. `None` when the range holds no
    /// span.
    pub fn piece(&self, from: usize, to: usize, id: &str) -> Option<Self> {
        if !(from < to && to < self.points.len()) {
            return None;
        }
        let spans = from..to;
        let mut x = self.clone();
        x.id = id.to_owned();
        x.points = self.points[from..=to].to_vec();
        x.span_points = self
            .span_points
            .iter()
            .filter(|p| spans.contains(&p.span))
            .map(|p| SpanPoint {
                span: p.span - from,
                ..p.clone()
            })
            .collect();
        let labels: std::collections::BTreeSet<&str> =
            x.span_points.iter().map(|p| p.label.as_str()).collect();
        x.spreads = self
            .spreads
            .iter()
            .filter(|o| labels.contains(o.from.as_str()) && labels.contains(o.to.as_str()))
            .cloned()
            .collect();
        let piece_of = |list: &[SpanWind]| -> Vec<SpanWind> {
            list.iter()
                .filter(|w| spans.contains(&w.span))
                .map(|w| SpanWind {
                    span: w.span - from,
                    ..*w
                })
                .collect()
        };
        x.wind_factors = piece_of(&self.wind_factors);
        x.ice_factors = piece_of(&self.ice_factors);
        x.case_spans = self
            .case_spans
            .iter()
            .filter(|c| spans.contains(&c.span))
            .map(|c| CaseSpan {
                span: c.span - from,
                ..*c
            })
            .collect();
        x.stringing = match &self.stringing {
            Stringing::UnstressedLengths {
                lengths,
                temperature,
                sagged,
            } => Stringing::UnstressedLengths {
                lengths: lengths
                    .get(spans.clone())
                    .map_or_else(Vec::new, <[f64]>::to_vec),
                temperature: *temperature,
                sagged: sagged.clone(),
            },
            Stringing::Sag {
                sag,
                temperature,
                span,
                condition,
            } => Stringing::Sag {
                condition: *condition,
                sag: *sag,
                temperature: *temperature,
                span: span.filter(|k| spans.contains(k)).map(|k| k - from),
            },
            t => t.clone(),
        };
        Some(x)
    }

    /// Gives it the wire points `points`: its span points (with their
    /// objects, and so what hangs on them), a sagged span and clipped
    /// lengths keep their span — found by its two ends — at its new
    /// index (the one place span indices are moved). Refused, naming
    /// them, when span points are on a span the new points no longer have
    /// (a structure put in it, taken out of it, or the section turned).
    /// Lengths of spans gone are left as they are (to be clipped again).
    /// Local winds and local ice follow the ground: a span kept, turned or
    /// split keeps its factor on each of its pieces, spans joined take the
    /// largest of theirs (on the safe side).
    pub fn set_points(&mut self, points: Vec<SectionPoint>) -> Result<(), String> {
        let old = &self.points;
        let new_index = |k: usize| -> Option<usize> {
            let (a, b) = (old.get(k)?, old.get(k + 1)?);
            points.windows(2).position(|w| &w[0] == a && &w[1] == b)
        };
        let spans: Vec<Option<usize>> =
            self.span_points.iter().map(|p| new_index(p.span)).collect();
        let lost: Vec<&str> = self
            .span_points
            .iter()
            .zip(&spans)
            .filter(|(_, m)| m.is_none())
            .map(|(p, _)| p.label.as_str())
            .collect();
        if !lost.is_empty() {
            return Err(format!(
                "section {}: span point(s) {} are on a span the new points no longer have \
                 (a structure put in or taken out of it): move or delete them first",
                self.id,
                lost.join(", ")
            ));
        }
        let sagged = match &self.stringing {
            Stringing::Sag { span: Some(k), .. } => new_index(*k),
            _ => None,
        };
        // Clipped: each new span's length from its old span, when every
        // new span was one.
        let lengths: Option<Vec<f64>> = match &self.stringing {
            Stringing::UnstressedLengths { lengths, .. } => points
                .windows(2)
                .map(|w| {
                    old.windows(2)
                        .position(|o| o[0] == w[0] && o[1] == w[1])
                        .and_then(|k| lengths.get(k).copied())
                })
                .collect(),
            _ => None,
        };
        for (p, m) in self.span_points.iter_mut().zip(spans) {
            p.span = m.expect("checked");
        }
        // Local winds and ice follow the ground they stand for: each new
        // span takes the factor of the old span it lies in (kept, or one
        // piece of a span split by a structure put in it), the largest of
        // the old spans it covers when they were joined (on the safe side,
        // as a span takes the worse of its two structures' local
        // conditions); a span on no old span takes the case's.
        let over = old_spans_over(old, &points);
        let carried = |list: &[SpanWind]| -> Vec<SpanWind> {
            if list.is_empty() {
                return Vec::new();
            }
            let factor = |k: usize| list.iter().find(|w| w.span == k).map(|w| w.factor);
            over.iter()
                .enumerate()
                .filter(|(_, ks)| ks.iter().any(|&k| factor(k).is_some()))
                .map(|(span, ks)| SpanWind {
                    span,
                    factor: ks
                        .iter()
                        .map(|&k| factor(k).unwrap_or(1.0))
                        .fold(f64::NEG_INFINITY, f64::max),
                })
                .collect()
        };
        self.wind_factors = carried(&self.wind_factors);
        self.ice_factors = carried(&self.ice_factors);
        // A load case's own weather (only on a solve's copy, never edited
        // there): kept on a span kept or split, left out where spans were
        // joined (its unbalance is between spans, no one value stands for
        // two).
        if !self.case_spans.is_empty() {
            let own = |k: usize| self.case_spans.iter().find(|c| c.span == k).copied();
            self.case_spans = over
                .iter()
                .enumerate()
                .filter_map(|(span, ks)| match ks.as_slice() {
                    [k] => own(*k).map(|c| CaseSpan { span, ..c }),
                    _ => None,
                })
                .collect();
        }
        if let (Stringing::Sag { span: Some(k), .. }, Some(m)) = (&mut self.stringing, sagged) {
            *k = m;
        }
        if let (Stringing::UnstressedLengths { lengths, .. }, Some(new)) =
            (&mut self.stringing, lengths)
        {
            *lengths = new;
        }
        self.points = points;
        Ok(())
    }

    /// The local wind factor of span `span` (0 = first): its own, else 1
    /// (the weather case's wind).
    pub fn wind_factor(&self, span: usize) -> f64 {
        self.wind_factors
            .iter()
            .find(|w| w.span == span)
            .map_or(1.0, |w| w.factor)
    }

    /// The local ice factor of span `span` (1 when not given).
    pub fn ice_factor(&self, span: usize) -> f64 {
        self.ice_factors
            .iter()
            .find(|w| w.span == span)
            .map_or(1.0, |w| w.factor)
    }

    /// A load case's own weather on span `span` ([`Section::case_spans`]),
    /// if it gives one.
    pub fn case_span(&self, span: usize) -> Option<&CaseSpan> {
        self.case_spans.iter().find(|c| c.span == span)
    }

    /// The wind factor of span `span` in the solve: its local one times a
    /// load case's own ([`Section::case_spans`]).
    pub fn solve_wind_factor(&self, span: usize) -> f64 {
        let local = self.wind_factor(span);
        match self.case_span(span) {
            Some(c) => local * c.wind,
            None => local,
        }
    }

    /// Whether a span has a local ice other than the case's.
    pub fn has_local_ice(&self) -> bool {
        self.ice_factors.iter().any(|w| w.factor != 1.0)
    }

    /// The largest local ice factor of its spans (a span without one
    /// counts 1), for the ruling span (on the safe side for the tension).
    pub fn largest_ice_factor(&self) -> f64 {
        let spans = self.points.len().saturating_sub(1);
        (0..spans)
            .map(|s| self.ice_factor(s))
            .fold(if spans == 0 { 1.0 } else { f64::MIN }, f64::max)
    }

    /// Whether a span has a local wind other than the case's.
    pub fn has_local_wind(&self) -> bool {
        self.wind_factors.iter().any(|w| w.factor != 1.0)
    }

    /// The largest local wind factor of its spans (a span without one
    /// counts 1): what a calculation that cannot tell the spans apart
    /// takes (the ruling span, the permanent stretch), on the safe side
    /// for the tension.
    pub fn largest_wind_factor(&self) -> f64 {
        let spans = self.points.len().saturating_sub(1);
        (0..spans)
            .map(|s| self.wind_factor(s))
            .fold(if spans == 0 { 1.0 } else { f64::MIN }, f64::max)
    }

    /// The local wind factor at point `k` of the section: the larger of
    /// its spans' on either side (what its strings take, on the safe side:
    /// they swing at least as far as with either).
    pub fn wind_factor_at_point(&self, k: usize) -> f64 {
        let spans = self.points.len().saturating_sub(1);
        let mut f: Option<f64> = None;
        for s in [k.checked_sub(1), (k < spans).then_some(k)]
            .into_iter()
            .flatten()
        {
            let x = self.wind_factor(s);
            f = Some(f.map_or(x, |y| y.max(x)));
        }
        f.unwrap_or(1.0)
    }

    /// Sets the local wind factor of spans `first..=last` (0 = first) to
    /// `factor`; 1 takes them back to the case's wind (no entry kept).
    /// The list stays in span order.
    pub fn set_wind_factor(&mut self, first: usize, last: usize, factor: f64) {
        self.wind_factors
            .retain(|w| w.span < first || w.span > last);
        if factor != 1.0 {
            self.wind_factors
                .extend((first..=last).map(|span| SpanWind { span, factor }));
        }
        self.wind_factors.sort_by_key(|w| w.span);
    }

    /// Its local winds in words, spans counted from 1 and runs of equal
    /// factors joined: `2–4: 1.2; 6: 0.7` (empty: none). Read back by
    /// [`parse_wind_factors`].
    pub fn wind_factors_text(&self) -> String {
        span_factors_text(&self.wind_factors)
    }

    /// Its local ice in words, as [`Section::wind_factors_text`]: `2–4:
    /// 1.5` (empty: none). Read back by [`parse_ice_factors`].
    pub fn ice_factors_text(&self) -> String {
        span_factors_text(&self.ice_factors)
    }

    /// The section's bundle.
    pub fn bundle_geometry(&self) -> Bundle {
        Bundle {
            count: self.bundle.max(1),
            spacing: self.bundle_spacing,
            rotation_deg: self.bundle_rotation_deg,
        }
    }

    /// The polylines of the subconductors along a centre-line polyline of
    /// this section (see [`Bundle::polylines`]).
    pub fn subconductor_polylines(&self, points: &[Point]) -> Vec<Vec<Point>> {
        self.bundle_geometry().polylines(points)
    }

    /// Positions of the subconductors around the centre line (see
    /// [`Bundle::offsets`]).
    pub fn bundle_offsets(&self) -> Vec<[f64; 2]> {
        self.bundle_geometry().offsets()
    }
}

/// A bundle of subconductors: how many, how far apart, how turned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bundle {
    /// Subconductors (1: a single wire).
    pub count: u32,
    /// Distance between neighbouring subconductors, m.
    pub spacing: Option<f64>,
    /// Rotation of the arrangement, degrees.
    pub rotation_deg: Option<f64>,
}

impl Bundle {
    /// A single wire.
    pub const SINGLE: Bundle = Bundle {
        count: 1,
        spacing: None,
        rotation_deg: None,
    };

    /// Positions of the subconductors around the centre line, m: (across,
    /// up) in the plane across the wire — across to the right looking
    /// ahead, up away from the ground. On a circle of radius
    /// `s / (2·sin(π/n))`; by default the two highest subconductors are
    /// level. One entry `[0, 0]` for a single wire or a bundle without a
    /// spacing (geometry as one wire).
    pub fn offsets(&self) -> Vec<[f64; 2]> {
        let n = self.count.max(1);
        let Some(s) = self.spacing.filter(|_| n >= 2) else {
            return vec![[0.0, 0.0]];
        };
        let r = s / (2.0 * (std::f64::consts::PI / f64::from(n)).sin());
        // One at the bottom for an odd count (a triple bundle: two side by
        // side above one), a flat bottom for an even one.
        let odd = n % 2 == 1;
        let start = -std::f64::consts::FRAC_PI_2
            + if odd {
                0.0
            } else {
                std::f64::consts::PI / f64::from(n)
            }
            + self.rotation_deg.unwrap_or(0.0).to_radians();
        (0..n)
            .map(|k| {
                let a = start + 2.0 * std::f64::consts::PI * f64::from(k) / f64::from(n);
                [r * a.cos(), r * a.sin()]
            })
            .collect()
    }

    /// The polylines of the subconductors along a centre-line polyline
    /// (one polyline, the same points, for a single wire). At each point
    /// the wire's direction is that between its neighbours.
    pub fn polylines(&self, points: &[Point]) -> Vec<Vec<Point>> {
        let offsets = self.offsets();
        if offsets.len() <= 1 {
            return vec![points.to_vec()];
        }
        offsets
            .iter()
            .map(|o| {
                (0..points.len())
                    .map(|k| {
                        let a = points[k.saturating_sub(1)];
                        let b = points[(k + 1).min(points.len() - 1)];
                        bundle_point(points[k], a, b, *o)
                    })
                    .collect()
            })
            .collect()
    }

    fn check(&self, what: &str) -> Result<(), String> {
        if self.count == 0 {
            return Err(format!("{what}: bundle must be at least 1"));
        }
        match (self.count, self.spacing) {
            (1, Some(_)) => Err(format!(
                "{what}: bundle_spacing is for bundles (bundle ≥ 2)"
            )),
            (_, Some(s)) if !(s.is_finite() && s > 0.0) => {
                Err(format!("{what}: bundle_spacing must be > 0 m"))
            }
            _ if self.rotation_deg.is_some_and(|r| !r.is_finite()) => {
                Err(format!("{what}: bundle_rotation_deg must be a number"))
            }
            _ => Ok(()),
        }
    }
}

impl Line {
    /// The section a jumper takes its defaults from (colour, bundle,
    /// circuit): the first section through its `from` point — or, `from`
    /// a tap, the section it hangs on — else through its `to` end.
    pub fn jumper_section(&self, jumper: &Jumper) -> Option<&Section> {
        self.end_section(&jumper.from, 0)
            .or_else(|| self.end_section(&jumper.to, 0))
    }

    /// The section at an end of a jumper: through its section point, or
    /// that a tap hangs on (a jumper's: that jumper's section, at most
    /// `depth` 16 jumpers deep).
    fn end_section(&self, end: &JumperEnd, depth: usize) -> Option<&Section> {
        match end {
            JumperEnd::Wire(point) => self.first_section_at(point),
            JumperEnd::Tap { tap } => self.tap_section(tap, depth),
        }
    }

    /// The section a tap hangs on: its span's, or that of the jumper it
    /// is on (through that jumper's ends, at most 16 jumpers deep).
    pub fn tap_section(&self, tap: &Tap, depth: usize) -> Option<&Section> {
        match tap {
            Tap::Span(r) => self.section_by_id(&r.section),
            Tap::Jumper { jumper, .. } if depth < 16 => {
                let host = self.jumper_by_id(jumper)?;
                self.end_section(&host.from, depth + 1)
                    .or_else(|| self.end_section(&host.to, depth + 1))
            }
            Tap::Jumper { .. } => None,
        }
    }

    /// The local wind factor at structure `structure` (roadmap O15): the
    /// largest of the spans next to it in every section through it (a
    /// span without one counts 1); 1 when no section has local winds.
    /// What the wires that hang at the structure itself take (the jumpers,
    /// the strings holding them), on the safe side.
    pub fn wind_factor_at_structure(&self, structure: &str) -> f64 {
        self.factor_at_structure(structure, Section::has_local_wind, Section::wind_factor)
    }

    /// The local ice factor at structure `structure` (2026-12-22), as
    /// [`Line::wind_factor_at_structure`]: what the jumpers there take.
    pub fn ice_factor_at_structure(&self, structure: &str) -> f64 {
        self.factor_at_structure(structure, Section::has_local_ice, Section::ice_factor)
    }

    /// The largest `factor` of the spans next to `structure` in every
    /// section through it; a section without any (`has`) counts 1.
    fn factor_at_structure(
        &self,
        structure: &str,
        has: fn(&Section) -> bool,
        factor: fn(&Section, usize) -> f64,
    ) -> f64 {
        let mut f: Option<f64> = None;
        let mut larger = |x: f64| f = Some(f.map_or(x, |y| y.max(x)));
        for s in self.sections_through(structure) {
            if !has(s) {
                larger(1.0);
                continue;
            }
            let spans = s.points.len().saturating_sub(1);
            for (k, _) in (s.points.iter().enumerate()).filter(|(_, p)| p.structure == structure) {
                let next = [k.checked_sub(1), (k < spans).then_some(k)];
                next.into_iter()
                    .flatten()
                    .for_each(|n| larger(factor(s, n)));
            }
        }
        f.unwrap_or(1.0)
    }

    /// The wind factor of jumper `jumper` in the solve: its local one
    /// ([`Line::jumper_local_wind_factor`]) times a load case's own
    /// ([`Line::jumper_case_factors`]).
    pub fn jumper_wind_factor(&self, jumper: &Jumper) -> f64 {
        let local = self.jumper_local_wind_factor(jumper);
        match self.jumper_case_factors(jumper) {
            Some((_, wind)) => local * wind,
            None => local,
        }
    }

    /// A load case's own factors on jumper `jumper`'s ice load and wind
    /// pressure (decided 2026-11-30: "You can fix the small things
    /// already"), `(ice, wind)`: for each, the **larger** of the spans' at
    /// its ends ([`Section::case_spans`]) — at a wire point the spans next
    /// to it of every section there, at a tap the span it hangs on; a span
    /// the case gives no own weather counts 1. Conservative: the jumper
    /// takes at least the weather of either span it joins, and a factor
    /// above 1 only where a rule gives one to a span at its ends. None
    /// when no section at its ends has a case's own weather (the jumper
    /// solved as before, bit for bit).
    pub fn jumper_case_factors(&self, jumper: &Jumper) -> Option<(f64, f64)> {
        let mut spans: Vec<(&Section, usize)> = Vec::new();
        for end in [&jumper.from, &jumper.to] {
            match end {
                JumperEnd::Wire(p) => {
                    for s in self.sections_at_point(p) {
                        let n = s.points.len().saturating_sub(1);
                        for (k, _) in s.points.iter().enumerate().filter(|(_, q)| *q == p) {
                            spans.extend(k.checked_sub(1).map(|j| (s, j)));
                            spans.extend((k < n).then_some((s, k)));
                        }
                    }
                }
                JumperEnd::Tap { tap: Tap::Span(r) } => {
                    if let Some(s) = self.section_by_id(&r.section)
                        && let Some(q) = s.span_points.iter().find(|q| q.label == r.point)
                    {
                        spans.push((s, q.span));
                    }
                }
                JumperEnd::Tap { .. } => {}
            }
        }
        if spans.iter().all(|(s, _)| s.case_spans.is_empty()) {
            return None;
        }
        let larger = |of: fn(&CaseSpan) -> f64| {
            spans
                .iter()
                .map(|(s, j)| s.case_span(*j).map_or(1.0, of))
                .fold(f64::MIN, f64::max)
        };
        Some((larger(|c| c.ice), larger(|c| c.wind)))
    }

    /// The local wind factor of jumper `jumper`: the largest at the
    /// structures of its ends ([`Line::wind_factor_at_structure`]).
    pub fn jumper_local_wind_factor(&self, jumper: &Jumper) -> f64 {
        let local = lookups::with(self, |l| l.local_wind(self))
            .unwrap_or_else(|| self.sections.iter().any(Section::has_local_wind));
        if !local {
            return 1.0;
        }
        self.largest_at_ends(jumper, Self::wind_factor_at_structure)
    }

    /// The local ice factor of jumper `jumper` (decided 2026-12-22): the
    /// largest at the structures of its ends
    /// ([`Line::ice_factor_at_structure`]). A load case's own ice
    /// ([`Line::jumper_case_factors`]) comes on top.
    pub fn jumper_local_ice_factor(&self, jumper: &Jumper) -> f64 {
        let local = lookups::with(self, |l| l.local_ice(self))
            .unwrap_or_else(|| self.sections.iter().any(Section::has_local_ice));
        if !local {
            return 1.0;
        }
        self.largest_at_ends(jumper, Self::ice_factor_at_structure)
    }

    /// The largest `factor` at the structures of `jumper`'s ends.
    fn largest_at_ends(&self, jumper: &Jumper, factor: fn(&Self, &str) -> f64) -> f64 {
        let mut structures = self.end_structures(&jumper.from);
        structures.extend(self.end_structures(&jumper.to));
        structures
            .iter()
            .map(|s| factor(self, s))
            .fold(None, |a: Option<f64>, x| Some(a.map_or(x, |y| y.max(x))))
            .unwrap_or(1.0)
    }

    /// The structures a jumper's end is at: its section point's, or, a
    /// tap, those of the span (or section) it hangs on.
    pub fn end_structures(&self, end: &JumperEnd) -> Vec<String> {
        match end.as_tap() {
            None => end.structure().map(str::to_owned).into_iter().collect(),
            Some(Tap::Span(r)) => self
                .section_by_id(&r.section)
                .and_then(|s| {
                    let p = s.span_points.iter().find(|p| p.label == r.point)?;
                    Some(
                        s.points[p.span..=(p.span + 1).min(s.points.len() - 1)]
                            .iter()
                            .map(|q| q.structure.clone())
                            .collect(),
                    )
                })
                .unwrap_or_default(),
            Some(t) => self
                .tap_section(t, 0)
                .map(|s| s.points.iter().map(|q| q.structure.clone()).collect())
                .unwrap_or_default(),
        }
    }

    /// A jumper's bundle: its own `bundle`, `bundle_spacing` and
    /// `bundle_rotation_deg` where given, the rest from its section
    /// ([`Line::jumper_section`]), else a single wire.
    pub fn jumper_bundle(&self, jumper: &Jumper) -> Bundle {
        let base = self
            .jumper_section(jumper)
            .map_or(Bundle::SINGLE, Section::bundle_geometry);
        let count = jumper.bundle.unwrap_or(base.count).max(1);
        Bundle {
            count,
            // A spacing only for a bundle (a jumper set to a single wire
            // drops the section's).
            spacing: jumper
                .bundle_spacing
                .or(base.spacing)
                .filter(|_| count >= 2),
            rotation_deg: jumper.bundle_rotation_deg.or(base.rotation_deg),
        }
    }
}

/// Errors in a line model.
#[derive(Debug, Clone, PartialEq)]
pub enum LineError {
    /// File could not be read or parsed.
    File(String),
    /// The model is inconsistent.
    Invalid(String),
}

impl fmt::Display for LineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(m) => write!(f, "line file: {m}"),
            Self::Invalid(m) => write!(f, "invalid line: {m}"),
        }
    }
}

impl std::error::Error for LineError {}

impl Line {
    /// Moves every coordinate of the line with `transform` (all points at
    /// once): structure positions, attachment, leg and stick points,
    /// alignments, jumper supports. Structure orientations follow the
    /// rotation of the grid (meridian convergence between projections),
    /// from a point 1 m along each structure's local x axis.
    pub fn transform_coordinates(
        &mut self,
        transform: impl FnOnce(&mut [Point]) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut points: Vec<Point> = Vec::new();
        // Gather in a fixed order; write back in the same order.
        for s in &self.structures {
            let r = s.orientation_deg.to_radians();
            points.push(s.position);
            points.push([
                s.position[0] + r.cos(),
                s.position[1] + r.sin(),
                s.position[2],
            ]);
            points.extend(s.points.iter().map(|p| p.position));
            points.extend(s.wires.iter().map(|w| w.position));
            points.extend(s.members.points());
            points.extend(s.confirmed_place());
        }
        for r in &self.routes {
            points.extend(r.legacy_alignment.iter().map(|a| a.position));
        }
        points.extend(self.alignment_points.iter().map(|a| a.position));
        points.extend(self.alignment.iter().map(|a| a.position));
        for j in &self.jumpers {
            points.extend(
                j.points
                    .iter()
                    .filter_map(|p| match p.object.as_ref()?.hold {
                        Some(objects::Hold::String { point, .. }) => Some(point),
                        _ => None,
                    }),
            );
        }
        transform(&mut points)?;
        let mut it = points.into_iter();
        let mut next = || it.next().expect("as many points as gathered");
        for s in &mut self.structures {
            s.position = next();
            let x = next();
            s.orientation_deg = (x[1] - s.position[1])
                .atan2(x[0] - s.position[0])
                .to_degrees();
            for q in s.points_mut() {
                *q = next();
            }
            if let Some(q) = s.confirmed_place_mut() {
                *q = next();
            }
        }
        for r in &mut self.routes {
            for a in &mut r.legacy_alignment {
                a.position = next();
            }
        }
        for a in &mut self.alignment_points {
            a.position = next();
        }
        for a in &mut self.alignment {
            a.position = next();
        }
        for j in &mut self.jumpers {
            for p in &mut j.points {
                if let Some(objects::Hold::String { point, .. }) =
                    p.object.as_mut().and_then(|o| o.hold.as_mut())
                {
                    *point = next();
                }
            }
        }
        Ok(())
    }

    /// Reads and validates a `.ohl.json` file.
    pub fn load(path: &Path) -> Result<Self, LineError> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| LineError::File(format!("{}: {e}", path.display())))?;
        Self::from_json(&text).map_err(|e| match e {
            LineError::File(m) => LineError::File(format!("{}: {m}", path.display())),
            other => other,
        })
    }

    /// Every structure's strings: their length and direction (taken from
    /// where their wire points are, for strings without a length: files
    /// written before), their wire points placed from them
    /// ([`Structure::place_wires`]).
    pub fn place_strings(&mut self) -> Result<(), LineError> {
        for s in &mut self.structures {
            s.take_string_geometry();
            s.place_wires().map_err(LineError::Invalid)?;
        }
        Ok(())
    }

    /// Parses and validates JSON text. Files of an older version are read
    /// into the current one (and say so).
    pub fn from_json(text: &str) -> Result<Self, LineError> {
        let mut line: Self =
            serde_json::from_str(text).map_err(|e| LineError::File(e.to_string()))?;
        line.upgrade_routes();
        line.read_older();
        line.place_strings()?;
        line.validate()?;
        // The load case sets of before 2026-11-15 into groups (after the
        // check: a structure's list and "none" together are refused).
        line.adopt_structure_groups();
        line.version = LINE_FILE_VERSION;
        Ok(line)
    }

    /// Relabels point `label` of section `id` (`on_jumper`: of jumper
    /// `id`) to `new_label`; its spreads, the spacers on it and the
    /// jumpers tapped on it follow.
    pub fn relabel_point(
        &mut self,
        on_jumper: bool,
        id: &str,
        label: &str,
        new_label: &str,
    ) -> Result<(), String> {
        let new_label = new_label.trim();
        if new_label.is_empty() || new_label == label {
            return Err(format!("point {label}: give a new label"));
        }
        let host = if on_jumper { "jumper" } else { "section" };
        if on_jumper {
            let j = self
                .jumpers
                .iter_mut()
                .find(|j| j.id == id)
                .ok_or_else(|| format!("no jumper {id}"))?;
            if j.points.iter().any(|p| p.label == new_label) {
                return Err(format!("{host} {id} has a point {new_label} already"));
            }
            j.points
                .iter_mut()
                .find(|p| p.label == label)
                .ok_or_else(|| format!("{host} {id} has no point {label}"))?
                .label = new_label.to_owned();
        } else {
            let s = self
                .sections
                .iter_mut()
                .find(|s| s.id == id)
                .ok_or_else(|| format!("no section {id}"))?;
            if s.span_points.iter().any(|p| p.label == new_label) {
                return Err(format!("{host} {id} has a point {new_label} already"));
            }
            s.span_points
                .iter_mut()
                .find(|p| p.label == label)
                .ok_or_else(|| format!("{host} {id} has no point {label}"))?
                .label = new_label.to_owned();
            for x in &mut s.spreads {
                for end in [&mut x.from, &mut x.to] {
                    if end == label {
                        *end = new_label.to_owned();
                    }
                }
            }
            for x in &mut self.spacers {
                for end in [&mut x.a, &mut x.b] {
                    if end.section == id && end.point == label {
                        end.point = new_label.to_owned();
                    }
                }
            }
        }
        for j in &mut self.jumpers {
            for t in [&mut j.from, &mut j.to]
                .into_iter()
                .filter_map(JumperEnd::tap_mut)
            {
                match t {
                    Tap::Span(r) if !on_jumper && r.section == id && r.point == label => {
                        r.point = new_label.to_owned();
                    }
                    Tap::Jumper { jumper, point }
                        if on_jumper && jumper == id && point == label =>
                    {
                        *point = new_label.to_owned();
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// What files written before need and the format does not say:
    /// stale circuit starts dropped ([`Line::drop_stale_circuit_starts`]),
    /// spacers' bare end points given a clamp
    /// ([`Line::clamp_spacer_ends`]), the circuit names on sections given
    /// circuits ([`Line::adopt_circuits`]).
    pub fn read_older(&mut self) {
        self.drop_stale_circuit_starts();
        self.clamp_spacer_ends();
        self.adopt_circuits();
    }

    /// Gives a spacer's bare end point a clamp object, of no weight (files
    /// written before a spacer's ends were clamps: nothing changes in the
    /// results).
    pub fn clamp_spacer_ends(&mut self) {
        for s in &self.spacers {
            for end in [&s.a, &s.b] {
                if let Some(p) = self
                    .sections
                    .iter_mut()
                    .find(|x| x.id == end.section)
                    .and_then(|x| x.span_points.iter_mut().find(|p| p.label == end.point))
                    && p.object.is_none()
                {
                    p.object = Some(LineObject::clamp(0.0));
                }
            }
        }
    }

    /// The line with none of its elements (routes, alignments, alignment
    /// points, structures, sections, jumpers, spacers, the old alignment):
    /// its settings only, copied — never its elements, so a part of a line
    /// costs what it holds (country server, phase 6). Every field is named:
    /// a new one must be thought about here.
    pub fn settings_only(&self) -> Line {
        let Line {
            format,
            version,
            name,
            crs,
            height_datum,
            alignment: _,
            routes: _,
            alignments: _,
            alignment_points: _,
            structures: _,
            sections: _,
            jumpers: _,
            spacers: _,
            systems,
            circuits,
            display,
            creep_stretch,
            bimetallic,
            solver,
            defaults,
            circuit_starts,
            structure_loads,
            structure_groups,
            electrical,
            reference,
            feet_state,
            condition_cases,
            route_libraries,
        } = self;
        Line {
            format: format.clone(),
            version: *version,
            name: name.clone(),
            crs: crs.clone(),
            height_datum: height_datum.clone(),
            alignment: Vec::new(),
            routes: Vec::new(),
            alignments: Vec::new(),
            alignment_points: Vec::new(),
            structures: Vec::new(),
            sections: Vec::new(),
            jumpers: Vec::new(),
            spacers: Vec::new(),
            systems: systems.clone(),
            circuits: circuits.clone(),
            display: display.clone(),
            creep_stretch: creep_stretch.clone(),
            bimetallic: *bimetallic,
            solver: *solver,
            defaults: *defaults,
            circuit_starts: circuit_starts.clone(),
            structure_loads: structure_loads.clone(),
            structure_groups: structure_groups.clone(),
            electrical: *electrical,
            reference: reference.clone(),
            feet_state: feet_state.clone(),
            condition_cases: condition_cases.clone(),
            route_libraries: route_libraries.clone(),
        }
    }

    /// Drops the circuit starts that are no section's point, and those
    /// given twice (files written before the starts followed deletions);
    /// nothing physical depends on them.
    pub fn drop_stale_circuit_starts(&mut self) {
        let mut seen = Vec::new();
        let sections = &self.sections;
        self.circuit_starts.retain(|p| {
            let keep = !seen.contains(p) && sections.iter().any(|s| s.points.contains(p));
            seen.push(p.clone());
            keep
        });
    }

    /// Serialises to pretty JSON at the oldest version that holds the
    /// line, so an older program still reads it (the constants
    /// `BEFORE_…_VERSION`): 33 with a post's deflection, else 32 with its ice
    /// diameter, else 31 with a
    /// structure's foundation or ground; of
    /// the older ones, 18 with a structure group,
    /// else 17 with a post insulator, else 16 with an object's tap
    /// or spacer clamp use or one on each subconductor, else 15 with a system's
    /// highest operating voltage or insulation level, a stringing in a
    /// final condition or by catenary constant, a point's constant force
    /// or a time at high temperature, else 14 with a structure
    /// taking no load case, else 13 with a system's
    /// operating current, else 12 with a torus among a
    /// string's own volumes, else 11 with electrical
    /// settings other than the defaults or a soil resistivity at a structure, else 10 with the simplified
    /// in-the-blocks model or a jumper given by its tension, else 9 with
    /// local winds, else
    /// 8 with strings' own volumes, else 7 (a line of an older version
    /// as its version).
    pub fn to_json(&self) -> String {
        let text = serde_json::to_string_pretty(self).expect("line serialises");
        let shapes = self
            .structures
            .iter()
            .any(|s| s.strings.iter().any(|x| !x.shapes.is_empty()));
        let winds = self.sections.iter().any(|s| !s.wind_factors.is_empty())
            || !self.structure_loads.broken_cases.is_empty();
        let sheaves =
            !self.solver.blocks.is_default() || self.jumpers.iter().any(|j| j.tension.is_some());
        let torus = self.structures.iter().any(|s| {
            s.strings.iter().any(|x| {
                x.shapes
                    .iter()
                    .any(|y| y.kind == ohl_structures::ShapeKind::Torus)
            })
        });
        let current = self.systems.iter().any(|s| s.current_a.is_some());
        let no_cases = self.structures.iter().any(|s| s.no_load_cases);
        let groups = !self.structure_groups.is_empty();
        let system_voltages = self
            .systems
            .iter()
            .any(|s| s.highest_voltage_kv.is_some() || s.insulation_level.is_some());
        let final_stringing = !self.creep_stretch.hot.is_empty()
            || self
                .sections
                .iter()
                .any(|s| s.stringing.since_version_15() || s.objects().any(|(_, o)| o.has_force()));
        let clamps = self.sections.iter().any(|s| {
            s.objects()
                .any(|(_, o)| o.per_subconductor || o.clamp_for.is_some())
        }) || self.jumpers.iter().any(|j| {
            j.points
                .iter()
                .filter_map(|p| p.object.as_ref())
                .any(|o| o.per_subconductor || o.clamp_for.is_some())
        });
        let posts = self.structures.iter().any(|s| {
            s.strings.iter().any(|x| {
                x.post
                    || x.hinged
                    || x.cantilever_load.is_some()
                    || x.exit_angle_deg.is_some()
                    || x.exit_direction_deg.is_some()
            })
        });
        let hinge_friction = self
            .structures
            .iter()
            .any(|s| s.strings.iter().any(|x| x.hinge_friction_nm.is_some()));
        let stationing = self
            .alignments
            .iter()
            .any(|a| a.start_station != 0.0 || !a.station_equations.is_empty());
        let written = match (sheaves, winds, shapes) {
            _ if self
                .structures
                .iter()
                .any(|s| s.strings.iter().any(|x| x.deflection.is_some())) =>
            {
                LINE_FILE_VERSION
            }
            _ if self
                .structures
                .iter()
                .any(|s| s.strings.iter().any(|x| x.ice_diameter.is_some())) =>
            {
                BEFORE_DEFLECTION_VERSION
            }
            _ if self.structures.iter().any(Structure::has_foundation) => {
                BEFORE_ICE_DIAMETER_VERSION
            }
            _ if (self.reference.as_ref().and_then(|r| r.state.as_ref()))
                .is_some_and(|s| !s.fingerprint.stretch.is_empty()) =>
            {
                BEFORE_FOUNDATIONS_VERSION
            }
            _ if self.structures.iter().any(|s| !s.legs.is_empty()) => BEFORE_STRETCH_VERSION,
            _ if self.routes_carry_parameters() => BEFORE_LEGS_VERSION,
            _ if self
                .structures
                .iter()
                .any(|s| s.strings.iter().any(|x| x.ratings.is_some())) =>
            {
                BEFORE_ROUTE_PARAMETERS_VERSION
            }
            _ if self.sections.iter().any(Section::has_display) => BEFORE_RATINGS_VERSION,
            _ if stationing => BEFORE_DISPLAY_VERSION,
            _ if self.reference.as_ref().is_some_and(|r| {
                r.each_section || r.state.as_ref().is_some_and(|s| s.each_section())
            }) =>
            {
                BEFORE_STATIONING_VERSION
            }
            _ if self.has_foot_movements() => BEFORE_OWN_CASES_VERSION,
            _ if self.reference.is_some() => BEFORE_FEET_VERSION,
            _ if !self.solver.structures.is_default() => BEFORE_REFERENCE_VERSION,
            _ if !self.solver.wind.is_default() => BEFORE_STRUCTURES_VERSION,
            _ if hinge_friction => BEFORE_WIND_OPTIONS_VERSION,
            _ if groups => BEFORE_HINGE_FRICTION_VERSION,
            _ if posts => BEFORE_GROUPS_VERSION,
            _ if clamps => BEFORE_POST_VERSION,
            _ if system_voltages || final_stringing => BEFORE_CLAMP_FOR_VERSION,
            _ if no_cases => BEFORE_SYSTEM_VOLTAGES_VERSION,
            _ if current => BEFORE_NO_LOAD_CASES_VERSION,
            _ if torus => BEFORE_CURRENT_VERSION,
            _ if !self.electrical.is_default()
                || self.structures.iter().any(|s| {
                    s.soil_resistivity_ohm_m.is_some() || s.earthing_resistance_ohm.is_some()
                }) =>
            {
                BEFORE_TORUS_VERSION
            }
            (true, _, _) => BEFORE_ELECTRICAL_VERSION,
            (false, true, _) => BEFORE_SHEAVES_VERSION,
            (false, false, true) => BEFORE_WIND_FACTORS_VERSION,
            (false, false, false) => BEFORE_SHAPES_VERSION,
        };
        if self.version == LINE_FILE_VERSION && written != LINE_FILE_VERSION {
            // The version is the second key (after the format): its first
            // occurrence.
            text.replacen(
                &format!("\"version\": {LINE_FILE_VERSION},"),
                &format!("\"version\": {written},"),
                1,
            )
        } else {
            text
        }
    }

    /// The soil resistivity on the span between structures `from` and
    /// `to`, Ω·m, and whether it is the assumed default: the geometric
    /// mean of the two structures' measured values (one measured: that
    /// one), else the line's ([`electrical::ElectricalSettings`]), else
    /// assumed. Geometric: the earth return's depth goes with the square
    /// root of the resistivity and the impedance with its logarithm.
    pub fn span_soil_resistivity(&self, from: &str, to: &str) -> (f64, bool) {
        let at = |id: &str| self.structure(id).and_then(|s| s.soil_resistivity_ohm_m);
        match (at(from), at(to)) {
            (Some(a), Some(b)) => ((a * b).sqrt(), false),
            (Some(r), None) | (None, Some(r)) => (r, false),
            (None, None) => self.electrical.soil_resistivity(),
        }
    }

    /// The earthing resistance of structure `id`, Ω, and whether it is the
    /// assumed default: its own, else the line's, else assumed
    /// ([`electrical::DEFAULT_EARTHING_RESISTANCE_OHM`]).
    pub fn earthing_resistance(&self, id: &str) -> (f64, bool) {
        match self.structure(id).and_then(|s| s.earthing_resistance_ohm) {
            Some(r) => (r, false),
            None => self.electrical.earthing_resistance(),
        }
    }

    /// Structure by id.
    pub fn structure(&self, id: &str) -> Option<&Structure> {
        if let Some(k) = lookups::with(self, |l| l.ids(self).structures(id).first().copied()) {
            return k.map(|k| &self.structures[k]);
        }
        self.structures.iter().find(|s| s.id == id)
    }

    /// The first section of id `id` (as a search through the sections
    /// finds it; looked up while a solve's lookups are open,
    /// [`lookups`]).
    pub fn section_by_id(&self, id: &str) -> Option<&Section> {
        if let Some(k) = lookups::with(self, |l| l.ids(self).sections(id).first().copied()) {
            return k.map(|k| &self.sections[k]);
        }
        self.sections.iter().find(|s| s.id == id)
    }

    /// Span `span` (0-based) of section `section`: its first and last
    /// structure, in the line's direction (the structures of the
    /// section's points `span` and `span + 1`); empty where the line
    /// has no such span (a jumper, a span no more). What the exported
    /// check reports write beside a span (2026-12-01, 2026-12-02).
    pub fn span_structures(&self, section: &str, span: usize) -> [String; 2] {
        self.section_by_id(section)
            .and_then(|s| Some([s.points.get(span)?, s.points.get(span + 1)?]))
            .map_or_else(Default::default, |[a, b]| {
                [a.structure.clone(), b.structure.clone()]
            })
    }

    /// The first jumper of id `id` (as a search through the jumpers finds
    /// it; looked up while a solve's lookups are open, [`lookups`]).
    pub fn jumper_by_id(&self, id: &str) -> Option<&Jumper> {
        if let Some(k) = lookups::with(self, |l| l.ids(self).jumpers(id).first().copied()) {
            return k.map(|k| &self.jumpers[k]);
        }
        self.jumpers.iter().find(|j| j.id == id)
    }

    /// The first section holding wire point `point` (looked up while a
    /// solve's lookups are open, [`lookups`]).
    pub fn first_section_at(&self, point: &SectionPoint) -> Option<&Section> {
        if let Some(k) = lookups::with(self, |l| l.ids(self).at_point(point).first().copied()) {
            return k.map(|k| &self.sections[k]);
        }
        self.sections.iter().find(|s| s.points.contains(point))
    }

    /// The sections holding wire point `point`, in the line's order
    /// (looked up while a solve's lookups are open, [`lookups`]).
    pub fn sections_at_point<'a>(
        &'a self,
        point: &'a SectionPoint,
    ) -> Box<dyn Iterator<Item = &'a Section> + 'a> {
        match lookups::with(self, |l| l.ids(self).at_point(point).to_vec()) {
            Some(ks) => Box::new(ks.into_iter().map(|k| &self.sections[k])),
            None => Box::new(self.sections.iter().filter(|s| s.points.contains(point))),
        }
    }

    /// Every section holding one of `points`, in the line's order (looked
    /// up while a solve's lookups are open, [`lookups`]).
    pub fn sections_at_points<'a>(&'a self, points: &[&SectionPoint]) -> Vec<&'a Section> {
        let looked = lookups::with(self, |l| {
            let ids = l.ids(self);
            let mut ks: Vec<usize> = points
                .iter()
                .flat_map(|p| ids.at_point(p).iter().copied())
                .collect();
            ks.sort_unstable();
            ks.dedup();
            ks
        });
        match looked {
            Some(ks) => ks.into_iter().map(|k| &self.sections[k]).collect(),
            None => self
                .sections
                .iter()
                .filter(|s| s.points.iter().any(|p| points.contains(&p)))
                .collect(),
        }
    }

    /// Every structure whose id is one of `ids`, in the line's order
    /// (looked up while a solve's lookups are open, [`lookups`]).
    pub fn structures_of_ids<'a>(&'a self, ids: &[&str]) -> Vec<&'a Structure> {
        let looked = lookups::with(self, |l| {
            let index = l.ids(self);
            let mut ks: Vec<usize> = ids
                .iter()
                .flat_map(|id| index.structures(id).iter().copied())
                .collect();
            ks.sort_unstable();
            ks.dedup();
            ks
        });
        match looked {
            Some(ks) => ks.into_iter().map(|k| &self.structures[k]).collect(),
            None => self
                .structures
                .iter()
                .filter(|s| ids.contains(&s.id.as_str()))
                .collect(),
        }
    }

    /// The sections through structure `id` (a point at it), in the line's
    /// order (looked up while a solve's lookups are open, [`lookups`]).
    pub fn sections_through<'a>(
        &'a self,
        id: &'a str,
    ) -> Box<dyn Iterator<Item = &'a Section> + 'a> {
        match lookups::with(self, |l| l.ids(self).through(id).to_vec()) {
            Some(ks) => Box::new(ks.into_iter().map(|k| &self.sections[k])),
            None => Box::new(
                self.sections
                    .iter()
                    .filter(move |s| s.points.iter().any(|p| p.structure == id)),
            ),
        }
    }

    /// The load cases `structure` takes, resolved through the structure
    /// groups ([`Line::case_sets`]): the union of its groups' cases; empty
    /// when it takes every case (in no group) or none (ask
    /// [`Line::takes_load_case`], which knows). One structure: for many,
    /// resolve once with [`Line::case_sets`].
    pub fn load_cases_for(&self, structure: &Structure) -> Vec<String> {
        self.case_sets().of(&structure.id).names().to_vec()
    }

    /// Whether structure `id` takes load case `case` (through its groups,
    /// [`Line::case_sets`]; a structure not in the line, or in no group:
    /// every case; one whose groups tick none: none). One structure: for
    /// many, resolve once with [`Line::case_sets`].
    pub fn takes_load_case(&self, id: &str, case: &str) -> bool {
        self.case_sets().takes(id, case)
    }

    /// Whether structure `id` takes no load case at all (its groups tick
    /// none).
    pub fn takes_no_load_case(&self, id: &str) -> bool {
        self.case_sets().takes_none(id)
    }

    /// The structures taking no load case, by id, in the line's order.
    pub fn structures_without_load_cases(&self) -> Vec<String> {
        self.case_sets().without_load_cases().to_vec()
    }

    /// Whether any structure is in a group (else every structure takes
    /// every case).
    pub fn has_load_case_sets(&self) -> bool {
        !self.structure_groups.is_empty() || self.has_old_case_sets()
    }

    /// The limits of string `label` of structure `structure` (not checked
    /// by OpenOHL: for a plugin or a report to compare with the solved
    /// forces and swings). On a resolved line they include those its
    /// insulator gives ([`Line::resolve`]); none: no such string.
    pub fn string_limits(&self, structure: &str, label: &str) -> Option<StringLimits> {
        Some(self.structure(structure)?.string(label)?.limits())
    }

    /// The wire point a section point refers to.
    pub fn wire_point(&self, point: &SectionPoint) -> Option<&WirePoint> {
        self.structure(&point.structure)?.wire_at_set(point.set)
    }

    /// Whether wire point `wire` of structure `structure` is a dead end: a
    /// section ends at its set, or a string to it is flagged `strain` (a
    /// tension string); else its strings are suspension strings.
    pub fn is_dead_end(&self, structure: &Structure, wire: &str) -> bool {
        let ends = structure.wire(wire).and_then(|w| w.set).is_some_and(|set| {
            self.sections.iter().any(|s| {
                [s.points.first(), s.points.last()]
                    .into_iter()
                    .flatten()
                    .any(|p| p.structure == structure.id && p.set == set)
            })
        });
        ends || structure.strings_to(wire).any(|x| x.strain)
    }

    /// Display colour of a section: its own colour, else the line's colour
    /// for its phase label, else a default ([`DEFAULT_PHASE_COLORS`]) by the
    /// place of its phase label among its system's phases, or by the number
    /// its phase label ends with (`L2`), else [`NEUTRAL_COLOR`].
    pub fn section_color(&self, section: &Section) -> String {
        if let Some(c) = &section.color {
            return c.clone();
        }
        if let Some(c) = self.display.phase_colors.get(&section.phase_label) {
            return c.clone();
        }
        let place = section
            .system
            .as_deref()
            .and_then(|id| self.systems.iter().find(|s| s.id == id))
            .and_then(|s| s.phases.iter().position(|p| p.label == section.phase_label))
            .or_else(|| {
                let digits: String = section
                    .phase_label
                    .chars()
                    .rev()
                    .take_while(char::is_ascii_digit)
                    .collect();
                let n: usize = digits.chars().rev().collect::<String>().parse().ok()?;
                n.checked_sub(1)
            });
        match place {
            Some(k) => DEFAULT_PHASE_COLORS[k % DEFAULT_PHASE_COLORS.len()].to_owned(),
            None => NEUTRAL_COLOR.to_owned(),
        }
    }

    /// The heights' vertical datum in words ([`HeightDatum::label`]);
    /// empty when none is given.
    pub fn height_datum_label(&self) -> String {
        self.height_datum
            .as_ref()
            .map(HeightDatum::label)
            .unwrap_or_default()
    }

    /// The jumpers in the order they are solved: those hanging on another
    /// jumper (a tap on its point) after it; refused when jumpers hang on
    /// each other in a ring.
    pub fn jumper_order(&self) -> Result<Vec<Vec<usize>>, LineError> {
        let index: BTreeMap<&str, usize> = self
            .jumpers
            .iter()
            .enumerate()
            .map(|(k, j)| (j.id.as_str(), k))
            .collect();
        let hosts: Vec<Vec<usize>> = self
            .jumpers
            .iter()
            .map(|j| {
                j.taps()
                    .filter_map(|t| match t {
                        Tap::Jumper { jumper, .. } => index.get(jumper.as_str()).copied(),
                        Tap::Span(_) => None,
                    })
                    .collect()
            })
            .collect();
        let mut level: Vec<Option<usize>> = vec![None; self.jumpers.len()];
        for _ in 0..=self.jumpers.len() {
            let mut changed = false;
            for k in 0..self.jumpers.len() {
                if level[k].is_some() {
                    continue;
                }
                if let Some(l) = hosts[k]
                    .iter()
                    .map(|h| level[*h])
                    .try_fold(0usize, |m, x| x.map(|x| m.max(x + 1)))
                {
                    level[k] = Some(l);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        if let Some(k) = level.iter().position(Option::is_none) {
            return Err(LineError::Invalid(format!(
                "jumper {}: jumpers hang on each other in a ring (taps)",
                self.jumpers[k].id
            )));
        }
        let top = level.iter().flatten().copied().max().unwrap_or(0);
        Ok((0..=top)
            .map(|l| (0..level.len()).filter(|k| level[*k] == Some(l)).collect())
            .filter(|v: &Vec<usize>| !v.is_empty())
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line with a spacer between S1 and S2 (both T1–T2) at span
    /// points a third along.
    fn spaced() -> Line {
        let mut line = example();
        for s in &mut line.sections[..2] {
            s.span_points.push(SpanPoint {
                label: "P1".into(),
                span: 0,
                at: SpanPlace::at_fraction(1.0 / 3.0),
                description: String::new(),
                // A spacer's end: a clamp (of no weight here).
                object: Some(LineObject::clamp(0.0)),
            });
        }
        line.spacers.push(Spacer {
            id: "SP1".into(),
            a: SpanPointRef {
                section: line.sections[0].id.clone(),
                point: "P1".into(),
            },
            b: SpanPointRef {
                section: line.sections[1].id.clone(),
                point: "P1".into(),
            },
            weight: 150.0,
            compression: Some(DEFAULT_SPACER_COMPRESSION),
            ..Default::default()
        });
        line
    }

    /// Span points, spread loads and spacers: checked (labels unique,
    /// inside their span; a spacer between two sections of one span, both
    /// by finite elements — not the ruling span); places by fraction or
    /// distance; the project defaults as a file and back.
    #[test]
    fn span_points_spread_loads_and_spacers() {
        let line = spaced();
        line.validate().unwrap();
        let text = serde_json::to_string(&line).unwrap();
        assert_eq!(serde_json::from_str::<Line>(&text).unwrap(), line);
        // A ruling-span section refuses its spacer.
        let mut rs = line.clone();
        rs.sections[0].calculation = condition::Calculation::INITIAL_RS;
        assert!(
            rs.validate()
                .unwrap_err()
                .to_string()
                .contains("ruling span")
        );
        // Both ends on one section, a missing point, another span.
        let mut one = line.clone();
        one.spacers[0].b.section = one.spacers[0].a.section.clone();
        assert!(one.validate().is_err());
        let mut missing = line.clone();
        missing.spacers[0].b.point = "nope".into();
        assert!(missing.validate().is_err());
        // Its ends hold clamps; files before gave bare ends: given one.
        let mut bare = line.clone();
        for p in bare.sections[0]
            .span_points
            .iter_mut()
            .filter(|p| p.label == "P1")
        {
            p.object = None;
        }
        assert!(
            bare.validate()
                .unwrap_err()
                .to_string()
                .contains("no clamp")
        );
        bare.read_older();
        bare.validate().unwrap();
        let mut far = line.clone();
        far.spacers[0].b.section = far.sections[2].id.clone();
        far.sections[2].span_points.push(SpanPoint {
            label: "P1".into(),
            span: 0,
            at: SpanPlace::at_fraction(0.5),
            description: String::new(),
            object: Some(LineObject::clamp(0.0)),
        });
        assert!(
            far.validate()
                .unwrap_err()
                .to_string()
                .contains("same span")
        );
        // Labels unique; places inside the span.
        let mut twice = line.clone();
        let again = twice.sections[0].span_points[0].clone();
        twice.sections[0].span_points.push(again);
        assert!(twice.validate().is_err());
        let mut out = line.clone();
        out.sections[0].span_points[0].at = SpanPlace::at_fraction(1.5);
        assert!(out.validate().is_err());
        // A spread load and a point load placed by distance.
        let mut loaded = line.clone();
        loaded.sections[0].add_spread_load(&SpreadLoad {
            span: 0,
            start: SpanPlace::at_distance(20.0),
            end: SpanPlace::at_fraction(0.5),
            load: 15.0,
            label: "tray".into(),
        });
        loaded.sections[0].add_point_load(&SpanLoad {
            span: 0,
            distance: Some(40.0),
            vertical: 50.0,
            ..Default::default()
        });
        loaded.validate().unwrap();
        assert!((SpanPlace::at_distance(30.0).fraction_of(120.0) - 0.25).abs() < 1e-12);
        assert_eq!(SpanPlace::at_fraction(0.4).fraction_of(120.0), 0.4);
        let mut negative = loaded.clone();
        negative.sections[0].spreads[0].load = -1.0;
        assert!(negative.validate().is_err());
        // Defaults: 10 000 N, written and read back, changed.
        let d = Defaults::default();
        assert_eq!(d.spacer_compression, 10_000.0);
        assert_eq!(Defaults::parse(&d.to_text()).unwrap(), d);
        let mine = Defaults::parse(
            "format = \"ohl-defaults\"\nversion = 1\n[spacer]\ncompression = \"8 kN\"\n",
        )
        .unwrap();
        assert_eq!(mine.spacer_compression, 8000.0);
        assert!(Defaults::parse("format = \"x\"").is_err());
        // Every value: written in its unit, read back; prefixes read.
        let mut all = Defaults::default();
        for (k, f) in DEFAULT_FIELDS.iter().enumerate() {
            let v = (f.get)(&all);
            let changed = if f.high.is_finite() {
                (v + f.high) / 2.0
            } else {
                v * 1.5
            };
            (f.set)(&mut all, if k % 2 == 0 { changed } else { v });
        }
        all.validate().unwrap();
        let text = all.to_text();
        assert!(text.contains("[clearance]") && text.contains("[thermal]"));
        assert_eq!(Defaults::parse(&text).unwrap(), all);
        let mine = Defaults::parse(
            "format = \"ohl-defaults\"\nversion = 1\n[insulator]\nstiffness = \"40000 kN\"\n\
             [clearance]\nsearch_margin = \"3000 mm\"\nwind_step = \"0.1 kPa\"\n\
             [thermal]\nalbedo = 0.2\n",
        )
        .unwrap();
        assert_eq!(
            (
                mine.insulator_stiffness,
                mine.clearance_search_margin,
                mine.clearance_wind_step
            ),
            (4e7, 3.0, 100.0)
        );
        assert_eq!(mine.thermal_albedo, 0.2);
        assert_eq!(mine.jumper_exit_angle_deg, 30.0, "not given: the program's");
        // Unknown keys and values out of range are refused.
        for bad in [
            "[jumper]\nexit_angle = 95",
            "[jumper]\nstiffness_factor = 0",
            "[thermal]\nemissivity = 1.5",
            "[jumper]\nlength = 3",
            "[nothing]\nx = 1",
            "x = 1",
        ] {
            assert!(Defaults::parse(bad).is_err(), "{bad}");
        }
    }

    pub(crate) fn example() -> Line {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/synthetic-line/synthetic-line.ohl.json");
        Line::load(&path).unwrap()
    }

    /// A 0.6 m marker ball as older files gave it (a point load), read as
    /// a body: its weight in still air, the wind on its (iced) circle, the
    /// ice shell on its sphere.
    #[test]
    fn a_marker_ball_takes_wind_and_ice() {
        use ohl_core::units::{Density, Length, Stress, Temperature};
        use std::f64::consts::PI;
        let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-9 * b.abs().max(1.0), "{a} {b}");
        let ball = SpanLoad {
            vertical: 55.0,
            diameter: 0.6,
            ..Default::default()
        };
        let still = ohl_weather::WeatherCase::still("still", Temperature::from_celsius(15.0));
        assert_eq!(ball.object().forces(&still, 0.025), [55.0, 0.0]);
        let wind = ohl_weather::WeatherCase {
            wind_pressure: Stress::from_pascals(650.0),
            ..still.clone()
        };
        let [down, across] = ball.object().forces(&wind, 0.025);
        close(down, 55.0);
        close(across, 650.0 * PI * 0.09); // ≈ 184 N
        let half = SpanLoad {
            drag: Some(0.5),
            ..ball.clone()
        };
        close(half.object().forces(&wind, 0.025)[1], across / 2.0);
        let given = SpanLoad {
            wind_area: Some(0.1),
            ..ball.clone()
        };
        close(given.object().forces(&wind, 0.025)[1], 65.0);
        let ice = ohl_weather::WeatherCase {
            ice_thickness: Length::from_millimeters(10.0),
            ice_density: Some(Density::from_kilograms_per_cubic_meter(900.0)),
            ..wind
        };
        let [down, across] = ball.object().forces(&ice, 0.025);
        let shell = PI / 6.0 * (0.62f64.powi(3) - 0.6f64.powi(3));
        close(
            down,
            55.0 + shell * 900.0 * ohl_core::units::STANDARD_GRAVITY,
        );
        close(across, 650.0 * PI / 4.0 * 0.62 * 0.62);
        let surface = SpanLoad {
            ice_area: Some(2.0),
            ..ball.clone()
        };
        close(
            surface.object().forces(&ice, 0.025)[0],
            55.0 + 2.0 * 0.01 * 900.0 * ohl_core::units::STANDARD_GRAVITY,
        );
        // A point without a size: its weight only.
        let point = SpanLoad {
            vertical: 55.0,
            ..Default::default()
        };
        assert_eq!(point.object().forces(&ice, 0.025), [55.0, 0.0]);
        // Negative sizes are refused.
        let mut line = example();
        line.sections[0].objects_mut().next().unwrap().shape = Shape::Sphere { diameter: -1.0 };
        assert!(line.validate().is_err());
    }

    #[test]
    fn bundle_offsets_on_a_circle() {
        let mut s = example().sections[0].clone();
        assert_eq!(s.bundle_offsets(), [[0.0, 0.0]]);
        s.bundle = 2;
        s.bundle_spacing = Some(0.4);
        let two = s.bundle_offsets();
        assert!(
            (two[0][0] - 0.2).abs() < 1e-12 && two[0][1].abs() < 1e-12,
            "{two:?}"
        );
        assert!((two[1][0] + 0.2).abs() < 1e-12 && two[1][1].abs() < 1e-12);
        for n in 3..=8 {
            s.bundle = n;
            let o = s.bundle_offsets();
            // Neighbours 0.4 m apart; the two highest level.
            for k in 0..o.len() {
                let (a, b) = (o[k], o[(k + 1) % o.len()]);
                assert!(
                    ((a[0] - b[0]).hypot(a[1] - b[1]) - 0.4).abs() < 1e-12,
                    "{n}: {o:?}"
                );
            }
            let mut ys: Vec<f64> = o.iter().map(|p| p[1]).collect();
            ys.sort_by(|a, b| b.total_cmp(a));
            assert!((ys[0] - ys[1]).abs() < 1e-12, "{n}: {o:?}");
        }
        // Three: two side by side above one at the bottom; turned by 60°:
        // one on top.
        s.bundle = 3;
        let r = 0.4 / (2.0 * (std::f64::consts::PI / 3.0).sin());
        assert!(s.bundle_offsets().iter().any(|p| (p[1] + r).abs() < 1e-12));
        s.bundle_rotation_deg = Some(60.0);
        assert!(s.bundle_offsets().iter().any(|p| (p[1] - r).abs() < 1e-12));
        // Checked in the line.
        let mut line = example();
        line.sections[0].bundle_spacing = Some(0.4);
        assert!(
            line.validate()
                .unwrap_err()
                .to_string()
                .contains("bundle ≥ 2")
        );
        line.sections[0].bundle = 2;
        line.validate().unwrap();
        line.sections[0].bundle_spacing = Some(0.0);
        assert!(line.validate().is_err());
        // Subconductor polylines along a level wire running north: a
        // 2-bundle is 0.2 m east and west of it.
        let mut sec = example().sections[0].clone();
        sec.bundle = 2;
        sec.bundle_spacing = Some(0.4);
        let centre = [[0.0, 0.0, 10.0], [0.0, 50.0, 9.0], [0.0, 100.0, 10.0]];
        let subs = sec.subconductor_polylines(&centre);
        assert_eq!(subs.len(), 2);
        for (k, p) in subs[0].iter().enumerate() {
            assert!(
                (p[0] - 0.2).abs() < 1e-9 && (p[1] - centre[k][1]).abs() < 1e-9,
                "{p:?}"
            );
        }
        assert!(subs[1].iter().all(|p| (p[0] + 0.2).abs() < 1e-9));
        sec.bundle = 1;
        sec.bundle_spacing = None;
        assert_eq!(sec.subconductor_polylines(&centre), vec![centre.to_vec()]);
    }

    #[test]
    fn jumpers_take_their_sections_bundle_unless_set() {
        let mut line = example();
        // The jumper at T3 starts on S3 (a single wire): single.
        let j = line.jumpers[0].clone();
        assert_eq!(line.jumper_section(&j).unwrap().id, "S3");
        assert_eq!(line.jumper_bundle(&j), Bundle::SINGLE);
        // S3 becomes a 3-bundle: the jumper follows.
        line.sections[2].bundle = 3;
        line.sections[2].bundle_spacing = Some(0.4);
        line.validate().unwrap();
        let b = line.jumper_bundle(&j);
        assert_eq!((b.count, b.spacing), (3, Some(0.4)));
        // Its own spacing overrides; its own count of 1 drops the spacing.
        line.jumpers[0].bundle_spacing = Some(0.3);
        let b = line.jumper_bundle(&line.jumpers[0]);
        assert_eq!((b.count, b.spacing), (3, Some(0.3)));
        line.jumpers[0].bundle_spacing = None;
        line.jumpers[0].bundle = Some(1);
        assert_eq!(line.jumper_bundle(&line.jumpers[0]), Bundle::SINGLE);
        line.validate().unwrap();
        // A spacing on a single-wire jumper is refused.
        line.jumpers[0].bundle_spacing = Some(0.3);
        assert!(line.validate().unwrap_err().to_string().contains("jumper"));
        // Saved only when set.
        let text = example().to_json();
        assert!(!text.contains("\"bundle\": 1,\n      \"bundle_spacing"));
    }

    #[test]
    fn a_section_piece_keeps_its_spans() {
        let line = example();
        let s = line
            .sections
            .iter()
            .find(|s| s.points.len() >= 4)
            .expect("a section of three spans or more")
            .clone();
        let mut s = s;
        s.stringing = Stringing::UnstressedLengths {
            lengths: (0..s.points.len() - 1).map(|k| 300.0 + k as f64).collect(),
            temperature: 10.0,
            sagged: None,
        };
        s.span_points = vec![
            SpanPoint {
                label: "m0".into(),
                span: 0,
                ..Default::default()
            },
            SpanPoint {
                label: "m2".into(),
                span: 2,
                ..Default::default()
            },
        ];
        let p = s.piece(1, s.points.len() - 1, "x").unwrap();
        assert_eq!(p.id, "x");
        assert_eq!(p.points, s.points[1..].to_vec());
        let Stringing::UnstressedLengths { lengths, .. } = &p.stringing else {
            panic!("clipped in")
        };
        assert_eq!(lengths[0], 301.0);
        assert_eq!(lengths.len(), s.points.len() - 2);
        assert_eq!(p.span_points.len(), 1);
        assert_eq!(
            (p.span_points[0].label.as_str(), p.span_points[0].span),
            ("m2", 1)
        );
        // A sag in a span left out: taken in the ruling span.
        s.stringing = Stringing::Sag {
            condition: crate::StrungAt::Initial,
            sag: 10.0,
            temperature: 10.0,
            span: Some(0),
        };
        let p = s.piece(1, s.points.len() - 1, "x").unwrap();
        assert!(matches!(p.stringing, Stringing::Sag { span: None, .. }));
        assert!(s.piece(2, 2, "y").is_none());
    }

    #[test]
    fn example_loads_and_round_trips() {
        let line = example();
        assert!(!line.sections.is_empty());
        let again = Line::from_json(&line.to_json()).unwrap();
        assert_eq!(again, line);
    }

    /// The sections' display settings (decided 2026-12-06): written only
    /// when set, then as version 26 (an older program refuses the fields),
    /// read back the same; a section's own conditions from them. Each
    /// feature its own version: a reference with each section in its own
    /// case alone 24, with an alignment's start station 25, with display
    /// settings 26.
    #[test]
    fn display_settings_are_written_only_when_set_and_give_own_conditions() {
        use ohl_core::units::Temperature;
        let mut line = example();
        let plain = line.to_json();
        assert!(!plain.contains("display_"));
        assert!(!plain.contains(&format!("\"version\": {LINE_FILE_VERSION},")));
        line.sections[0].display_cases = vec!["hot".into(), "cold".into()];
        line.sections[1].display_temperature_c = Some(26.5);
        let text = line.to_json();
        assert!(text.contains("\"version\": 26,"));
        assert!(text.contains("\"display_temperature_c\": 26.5"));
        assert_eq!(LINE_FILE_VERSION, 33);
        let again = Line::from_json(&text).unwrap();
        assert_eq!(again.sections[0].display_cases, ["hot", "cold"]);
        assert_eq!(again.sections[1].display_temperature_c, Some(26.5));
        let mut ladder = example();
        ladder.reference = Some(reference::StructureReference::each_section());
        assert!(ladder.to_json().contains("\"version\": 24,"));
        ladder.alignments[0].start_station = 1500.0;
        assert!(ladder.to_json().contains("\"version\": 25,"));
        ladder.sections[1].display_temperature_c = Some(26.5);
        assert!(ladder.to_json().contains("\"version\": 26,"));
        // What a string's ratings are (decided 2026-12-08): 27, read back.
        ladder.structures[0].strings[0].ratings = Some(ohl_structures::RatingKind::DesignValue);
        let rated = ladder.to_json();
        assert!(rated.contains("\"version\": 27,"));
        assert!(rated.contains("\"ratings\": \"design_value\""));
        assert_eq!(
            Line::from_json(&rated).unwrap().structures[0].strings[0].ratings,
            Some(ohl_structures::RatingKind::DesignValue)
        );

        let mut hot = ohl_weather::WeatherCase::still("hot", Temperature::from_celsius(80.0));
        hot.wind_pressure = ohl_core::units::Stress::from_si(100.0);
        let weather = vec![hot.clone()];
        let s = &mut line.sections[0];
        assert_eq!(s.own_conditions(&weather), OwnConditions::Case(hot.clone()));
        s.display_temperature_c = Some(30.25);
        let OwnConditions::Case(w) = s.own_conditions(&weather) else {
            panic!("a case")
        };
        assert_eq!(w.name, "hot at 30.25 °C");
        assert!((w.temperature.celsius() - 30.25).abs() < 1e-12);
        assert_eq!(w.wind_pressure, hot.wind_pressure, "the case's wind kept");
        s.display_cases = vec!["gone".into()];
        assert_eq!(
            s.own_conditions(&weather),
            OwnConditions::Unknown("gone".into())
        );
        s.display_cases.clear();
        let OwnConditions::Case(w) = s.own_conditions(&weather) else {
            panic!("still air")
        };
        assert_eq!(w.name, still_air_name(30.25));
        assert_eq!(w.wind_pressure.si(), 0.0);
        assert_eq!(w.ice_thickness.si(), 0.0);
        s.display_temperature_c = None;
        assert_eq!(s.own_conditions(&weather), OwnConditions::None);
    }

    #[test]
    fn detects_bad_references() {
        let mut line = example();
        line.sections[0].points[0].set = 999;
        assert!(
            line.validate()
                .unwrap_err()
                .to_string()
                .contains("no wire point with set 999")
        );
        let mut line = example();
        line.sections[0].add_point_load(&SpanLoad {
            span: 99,
            fraction: 0.5,
            vertical: 55.0,
            label: "ball".into(),
            ..Default::default()
        });
        assert!(line.validate().is_err());
        let mut line = example();
        line.version = 99;
        assert!(line.validate().unwrap_err().to_string().contains("newer"));
    }

    #[test]
    fn transforming_coordinates_moves_everything_and_turns_orientations() {
        let original = example();
        let mut line = original.clone();
        // A 30° rotation about the origin plus a shift.
        let (sn, cs) = 30f64.to_radians().sin_cos();
        line.transform_coordinates(|pts| {
            for p in pts.iter_mut() {
                *p = [
                    cs * p[0] - sn * p[1] + 1000.0,
                    sn * p[0] + cs * p[1] - 500.0,
                    p[2],
                ];
            }
            Ok(())
        })
        .unwrap();
        line.validate().unwrap();
        for (a, b) in original.structures.iter().zip(&line.structures) {
            let turned =
                (b.orientation_deg - a.orientation_deg - 30.0 + 540.0).rem_euclid(360.0) - 180.0;
            assert!(
                turned.abs() < 1e-9,
                "{} {}",
                a.orientation_deg,
                b.orientation_deg
            );
            // Distances inside a structure are kept.
            let d = |s: &Structure| {
                let (p, q) = (s.points[0].position, s.wires[0].position);
                ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()
            };
            assert!((d(a) - d(b)).abs() < 1e-9);
        }
        assert!((line.alignment_points[0].position[0] - 1000.0).abs() < 1e-9);
        // A failing transformation leaves an error.
        assert!(line.transform_coordinates(|_| Err("no".into())).is_err());
    }

    #[test]
    fn section_colours_by_precedence() {
        let mut line = example();
        // Defaults by phase number of the first point.
        assert_eq!(
            line.section_color(&line.sections[0]),
            DEFAULT_PHASE_COLORS[0]
        );
        assert_eq!(
            line.section_color(&line.sections[1]),
            DEFAULT_PHASE_COLORS[1]
        );
        // The project's colour for the phase label, then the section's own.
        line.display
            .phase_colors
            .insert("L1".into(), "#8b4513".into());
        assert_eq!(line.section_color(&line.sections[0]), "#8b4513");
        assert_eq!(line.section_color(&line.sections[2]), "#8b4513");
        line.sections[2].color = Some("#00ff00".into());
        assert_eq!(line.section_color(&line.sections[2]), "#00ff00");
        let again = Line::from_json(&line.to_json()).unwrap();
        assert_eq!(again, line);
        line.display
            .phase_colors
            .insert("L2".into(), "brown".into());
        assert!(line.validate().unwrap_err().to_string().contains("#rrggbb"));
    }

    #[test]
    fn strings_need_their_points() {
        let mut line = example();
        line.structures[1].strings[0].top = "nowhere".into();
        assert!(
            line.validate()
                .unwrap_err()
                .to_string()
                .contains("no point \"nowhere\"")
        );
        let mut line = example();
        let w = line.structures[1].wires[0].clone();
        line.structures[1].wires.push(WirePoint {
            label: "again".into(),
            ..w
        });
        assert!(
            line.validate()
                .unwrap_err()
                .to_string()
                .contains("two wire points with set")
        );
    }

    /// A version 1 line file reads, sections and jumpers keep their ends
    /// (phase 1: the set; other phases: their own sets), and it is written
    /// as version 2 and read back the same.
    #[test]
    fn version_1_files_read_and_write_as_version_2() {
        let line = example();
        assert!(line.structures.iter().all(|s| !s.wires.is_empty()));
        for sec in &line.sections {
            for p in &sec.points {
                assert!(line.wire_point(p).is_some(), "{p:?}");
            }
        }
        let text = line.to_json();
        assert!(!text.contains("\"phase\"") && !text.contains("attachments"));
        let again = Line::from_json(&text).unwrap();
        assert_eq!(again.structures, line.structures);
        assert_eq!(again.sections, line.sections);
    }

    fn span_point(label: &str, span: usize, at: SpanPlace) -> SpanPoint {
        SpanPoint {
            label: label.into(),
            span,
            at,
            description: String::new(),
            object: None,
        }
    }

    /// A section's points changed: its span points keep their span (by
    /// its ends); a span gone with points on it is refused.
    #[test]
    fn span_points_follow_their_span_when_points_change() {
        let mut sec = example().sections[0].clone();
        let p = sec.points.clone();
        sec.span_points = vec![span_point("A", 1, SpanPlace::at_fraction(0.5))];
        sec.stringing = Stringing::Sag {
            condition: crate::StrungAt::Initial,
            sag: 5.0,
            temperature: 15.0,
            span: Some(2),
        };
        // The first structure taken out: span 1 (p1–p2) becomes span 0.
        sec.set_points(p[1..].to_vec()).unwrap();
        assert_eq!(sec.span_points[0].span, 0);
        assert!(matches!(
            sec.stringing,
            Stringing::Sag { span: Some(1), .. }
        ));
        // Put back in front: span 1 again.
        sec.set_points(p.clone()).unwrap();
        assert_eq!(sec.span_points[0].span, 1);
        // A structure taken out of the middle of its span's neighbours:
        // p2 gone, the span p1–p2 no longer exists.
        let mut without = p.clone();
        without.remove(2);
        let err = sec.set_points(without).unwrap_err();
        assert!(err.contains('A'), "{err}");
        assert_eq!(sec.points, p);
        // Clipped lengths follow their spans.
        let n = p.len() - 1;
        sec.stringing = Stringing::UnstressedLengths {
            lengths: (0..n).map(|k| 100.0 + k as f64).collect(),
            temperature: 15.0,
            sagged: None,
        };
        sec.set_points(p[1..].to_vec()).unwrap();
        assert!(matches!(&sec.stringing,
            Stringing::UnstressedLengths { lengths, .. } if lengths[0] == 101.0 && lengths.len() == n - 1));
    }

    /// A section's points changed: local winds and ice follow the ground —
    /// a span split by a structure put in keeps its factors on both
    /// pieces (a wind above 1 is not lost: on the safe side), spans joined
    /// take the largest, a turned section keeps them on its spans.
    #[test]
    fn local_winds_and_ice_follow_their_spans_when_points_change() {
        let mut sec = example().sections[0].clone();
        // Span points on a span split or joined refuse the change (tested
        // above); here only the factors.
        sec.span_points.clear();
        sec.spreads.clear();
        let p = sec.points.clone();
        assert!(p.len() >= 4, "the example's first section has 3 spans");
        let f = |span, factor| SpanWind { span, factor };
        sec.wind_factors = vec![f(1, 1.4)];
        sec.ice_factors = vec![f(1, 2.0), f(2, 0.5)];
        // A structure put into span 1: spans 1 and 2 are its pieces.
        let new = SectionPoint {
            structure: "NEW".into(),
            set: 1,
        };
        let mut put = p.clone();
        put.insert(2, new);
        let mut split = sec.clone();
        split.set_points(put).unwrap();
        assert_eq!(split.wind_factors, vec![f(1, 1.4), f(2, 1.4)]);
        assert_eq!(split.ice_factors, vec![f(1, 2.0), f(2, 2.0), f(3, 0.5)]);
        assert_eq!(split.wind_factor(0), 1.0);
        // Taken out again: the two pieces are one span with its factor.
        split.set_points(p.clone()).unwrap();
        assert_eq!(split.wind_factors, sec.wind_factors);
        assert_eq!(split.ice_factors, sec.ice_factors);
        // The structure between spans 1 and 2 taken out: one span, the
        // largest of theirs.
        let mut without = p.clone();
        without.remove(2);
        let mut joined = sec.clone();
        joined.set_points(without).unwrap();
        assert_eq!(joined.wind_factors, vec![f(1, 1.4)]);
        assert_eq!(joined.ice_factors, vec![f(1, 2.0)]);
        // Spans 0 and 1 joined: an unlisted span counts as 1.
        let mut first = p.clone();
        first.remove(1);
        let mut joined = sec.clone();
        joined.ice_factors = vec![f(1, 0.5)];
        joined.set_points(first).unwrap();
        assert_eq!(joined.ice_factors, vec![f(0, 1.0)]);
        // Turned: span k is span n-1-k.
        let n = p.len() - 1;
        let mut turned = sec.clone();
        turned
            .set_points(p.iter().rev().cloned().collect())
            .unwrap();
        assert_eq!(turned.wind_factor(n - 2), 1.4);
        assert_eq!(turned.ice_factor(n - 2), 2.0);
        assert_eq!(turned.ice_factor(n - 3), 0.5);
        // A load case's own weather: kept on the pieces of a split span,
        // left out where spans are joined.
        let own = CaseSpan {
            span: 1,
            ice: 1.5,
            wind: 1.0,
            weight: 0.0,
        };
        let mut case = sec.clone();
        case.case_spans = vec![own];
        let mut put = p.clone();
        put.insert(
            2,
            SectionPoint {
                structure: "NEW".into(),
                set: 1,
            },
        );
        case.set_points(put).unwrap();
        assert_eq!(
            case.case_spans.iter().map(|c| c.span).collect::<Vec<_>>(),
            [1, 2]
        );
        let mut without = p.clone();
        without.remove(2);
        let mut case = sec.clone();
        case.case_spans = vec![own];
        case.set_points(without).unwrap();
        assert!(case.case_spans.is_empty());
    }

    /// A piece of a section takes the local winds, ice and a load case's
    /// own weather of its spans, renumbered.
    #[test]
    fn a_piece_takes_its_spans_local_factors() {
        let mut sec = example().sections[0].clone();
        let n = sec.points.len() - 1;
        let f = |span, factor| SpanWind { span, factor };
        sec.wind_factors = vec![f(0, 1.2), f(1, 1.4)];
        sec.ice_factors = vec![f(0, 3.0), f(1, 2.0)];
        sec.case_spans = vec![CaseSpan {
            span: 1,
            ice: 1.5,
            wind: 1.0,
            weight: 0.0,
        }];
        let p = sec.piece(1, n, "x").unwrap();
        assert_eq!(p.wind_factors, vec![f(0, 1.4)]);
        assert_eq!(p.ice_factors, vec![f(0, 2.0)]);
        assert_eq!(p.case_spans.len(), 1);
        assert_eq!(p.case_spans[0].span, 0);
    }

    /// Spread labels unique, a span point's distance within its span,
    /// stringing values that make sense.
    #[test]
    fn validation_catches_spreads_places_and_stringing() {
        let line = example();
        let mut l = line.clone();
        let sec = &mut l.sections[0];
        sec.span_points = vec![
            span_point("A", 0, SpanPlace::at_fraction(0.2)),
            span_point("B", 0, SpanPlace::at_fraction(0.6)),
        ];
        let spread = SpreadObject {
            label: "S".into(),
            from: "A".into(),
            to: "B".into(),
            load: 5.0,
            ..Default::default()
        };
        sec.spreads = vec![spread.clone(), spread];
        assert!(l.validate().unwrap_err().to_string().contains("twice"));
        l.sections[0].spreads.pop();
        l.validate().unwrap();

        let mut far = line.clone();
        far.sections[0].span_points = vec![span_point("A", 0, SpanPlace::at_distance(1e5))];
        assert!(
            far.validate()
                .unwrap_err()
                .to_string()
                .contains("inside a span")
        );
        far.sections[0].span_points[0].at = SpanPlace::at_distance(10.0);
        far.validate().unwrap();

        let mut bad = line.clone();
        bad.sections[0].stringing = Stringing::Tension {
            condition: crate::StrungAt::Initial,
            horizontal_tension: -1.0,
            temperature: 15.0,
        };
        assert!(bad.validate().is_err());
        bad.sections[0].stringing = Stringing::Tension {
            condition: crate::StrungAt::Initial,
            horizontal_tension: 20e3,
            temperature: f64::NAN,
        };
        assert!(bad.validate().is_err());
        let spans = bad.sections[0].points.len() - 1;
        bad.sections[0].stringing = Stringing::UnstressedLengths {
            lengths: vec![0.0; spans],
            temperature: 15.0,
            sagged: None,
        };
        assert!(bad.validate().is_err());
    }

    /// Circuit starts are section points, each once; files with stale
    /// ones drop them on reading.
    #[test]
    fn circuit_starts_are_section_points() {
        let mut line = example();
        line.circuit_starts = vec![line.sections[0].points[0].clone()];
        line.validate().unwrap();
        line.circuit_starts.push(SectionPoint::new("nowhere", 1));
        assert!(line.validate().is_err());
        line.drop_stale_circuit_starts();
        assert_eq!(line.circuit_starts.len(), 1);
        line.circuit_starts.push(line.circuit_starts[0].clone());
        assert!(line.validate().is_err());
        line.circuit_starts.push(SectionPoint::new("nowhere", 1));
        let again = Line::from_json(&line.to_json()).unwrap();
        assert_eq!(again.circuit_starts, [line.sections[0].points[0].clone()]);
    }

    /// The default clamp length stays within what a clamp may be.
    #[test]
    fn default_clamp_length_at_most_a_clamp() {
        let mut d = Defaults {
            jumper_clamp_length: 1.0,
            ..Default::default()
        };
        d.validate().unwrap();
        d.jumper_clamp_length = 1.5;
        assert!(d.validate().is_err());
    }

    /// Places are one of their kinds, written with one key; files before
    /// version 5 giving several are read by their priority.
    #[test]
    fn places_are_one_kind_and_older_ones_read_by_priority() {
        let read = |t: &str| serde_json::from_str::<SpanPlace>(t).unwrap();
        assert_eq!(read(r#"{"fraction":0.4}"#), SpanPlace::Fraction(0.4));
        assert_eq!(
            read(r#"{"fraction":0.4,"distance":30.0}"#),
            SpanPlace::Distance(30.0)
        );
        assert_eq!(
            read(r#"{"fraction":0.4,"distance":30.0,"station":1520.0}"#),
            SpanPlace::Station(1520.0)
        );
        assert_eq!(
            serde_json::to_string(&SpanPlace::Distance(30.0)).unwrap(),
            r#"{"distance":30.0}"#
        );
        assert!(serde_json::from_str::<SpanPlace>(r#"{"far":1}"#).is_err());
        let jread = |t: &str| serde_json::from_str::<JumperPlace>(t).unwrap();
        assert_eq!(
            jread(r#"{"fraction":0.5,"length":2.0}"#),
            JumperPlace::Length(2.0)
        );
        assert_eq!(
            jread(r#"{"fraction":0.5,"length":2.0,"distance":3.0}"#),
            JumperPlace::Distance(3.0)
        );
        assert_eq!(
            serde_json::to_string(&JumperPlace::Fraction(0.5)).unwrap(),
            r#"{"fraction":0.5}"#
        );
    }

    /// A jumper end is a wire point or a tap; files before version 5
    /// gave a tap beside a placeholder `from`.
    #[test]
    fn jumper_ends_are_a_wire_point_or_a_tap() {
        let old = r#"{"id":"J","cable":"c","from":{"structure":"","set":0},
            "to":{"structure":"T3","set":1},"length":5.0,
            "from_tap":{"span":{"section":"S1","point":"P"}}}"#;
        let j: Jumper = serde_json::from_str(old).unwrap();
        let tap = Tap::Span(SpanPointRef {
            section: "S1".into(),
            point: "P".into(),
        });
        assert_eq!(j.from, JumperEnd::tap(tap.clone()));
        assert_eq!(j.to, JumperEnd::wire("T3", 1));
        let text = serde_json::to_string(&j).unwrap();
        assert!(
            text.contains(r#""from":{"tap":{"span":{"section":"S1","point":"P"}}}"#),
            "{text}"
        );
        assert!(!text.contains("from_tap"));
        assert_eq!(serde_json::from_str::<Jumper>(&text).unwrap(), j);
        assert_eq!(j.taps().collect::<Vec<_>>(), [&tap]);
        assert_eq!(j.to.to_string(), "T3 set 1");
        assert_eq!(j.from.to_string(), "tap S1 P");
    }

    /// Supports are jumper points holding a held clamp; files before
    /// version 5 listed them on their own.
    #[test]
    fn supports_are_points_holding_a_held_clamp() {
        let old = r#"{"id":"J","cable":"c","from":{"structure":"T3","set":2},
            "to":{"structure":"T3","set":1},"length":5.0,
            "supports":[{"wire":"JW","at":0.6,"clamp_length":0.2},
                        {"structure":"T4","wire":"JX","at":0.3}],
            "points":[{"label":"C1","at":{"fraction":0.9}}]}"#;
        let j: Jumper = serde_json::from_str(old).unwrap();
        let clamps = j.supports();
        // In order along it; labels not taken by its points.
        assert_eq!(
            clamps
                .iter()
                .map(|c| (c.label.as_str(), c.wire.as_str(), c.at))
                .collect::<Vec<_>>(),
            [("C3", "JX", 0.3), ("C2", "JW", 0.6)]
        );
        assert_eq!(clamps[1].clamp_length, 0.2);
        assert_eq!(clamps[0].structure.as_deref(), Some("T4"));
        let text = serde_json::to_string(&j).unwrap();
        assert!(!text.contains("supports"), "{text}");
        assert!(
            text.contains(r#""hold":{"strings":{"wire":"JW"}}"#),
            "{text}"
        );
        assert_eq!(serde_json::from_str::<Jumper>(&text).unwrap(), j);
        // Edited: the same points, moved.
        let mut k = j.clone();
        k.edit_supports(|c| c[1].at = 0.7);
        assert_eq!(k.supports()[1].label, "C2");
        assert_eq!(k.points.len(), 3);
        // A support string.
        let old = r#"{"id":"J","cable":"c","from":{"structure":"T3","set":2},
            "to":{"structure":"T3","set":1},"length":5.0,
            "support":{"point":[1.0,2.0,3.0],"length":2.0,"weight":50.0}}"#;
        let j: Jumper = serde_json::from_str(old).unwrap();
        let s = j.support().unwrap();
        assert_eq!(
            (s.point, s.length, s.weight, s.fraction),
            ([1.0, 2.0, 3.0], 2.0, 50.0, 0.5)
        );
        assert_eq!(j.points[0].label, "S1");
    }

    /// A tap is not on a support's clamp.
    #[test]
    fn a_tap_is_not_on_a_support() {
        let mut line = example();
        let host = line.jumpers[0].id.clone();
        line.jumpers[0].length = Some(12.0);
        line.jumpers[0].sag = None;
        line.jumpers[0].set_support(Some(JumperSupport {
            point: [0.0, 0.0, 30.0],
            length: 2.0,
            weight: 0.0,
            fraction: 0.5,
        }));
        let label = line.jumpers[0].points[0].label.clone();
        let mut tap = line.jumpers[0].clone();
        tap.id = "JT".into();
        tap.set_support(None);
        tap.from = JumperEnd::tap(Tap::Jumper {
            jumper: host,
            point: label,
        });
        line.jumpers.push(tap);
        let e = line.validate().unwrap_err().to_string();
        assert!(e.contains("support"), "{e}");
    }

    /// A point relabelled: its spreads and the spacers on it follow.
    #[test]
    fn a_relabelled_point_takes_its_spreads_and_spacers() {
        let mut line = spaced();
        let s1 = line.sections[0].id.clone();
        line.sections[0].span_points.push(SpanPoint {
            label: "Q".into(),
            span: 0,
            at: SpanPlace::at_fraction(0.6),
            ..Default::default()
        });
        line.sections[0].spreads.push(SpreadObject {
            from: "P1".into(),
            to: "Q".into(),
            load: 5.0,
            ..Default::default()
        });
        line.validate().unwrap();
        line.relabel_point(false, &s1, "P1", "P9").unwrap();
        line.validate().unwrap();
        assert_eq!(line.spacers[0].a.point, "P9");
        assert_eq!(line.sections[0].spreads[0].from, "P9");
        assert!(line.relabel_point(false, &s1, "P9", "Q").is_err());
        assert!(line.relabel_point(false, &s1, "nope", "Z").is_err());
    }
}
