// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Plugin manifests, compatibility checks and the WebAssembly component host.
//!
//! Every plugin ships an `ohl-plugin.toml` manifest (ADR-0003):
//!
//! ```toml
//! [plugin]
//! name = "hello-wasm"
//! version = "0.1.0"
//! description = "Example plugin"
//! sdk = "0.3"                 # plugin interface version it targets
//! tier = "wasm"               # "wasm" or "python"
//! entry = "hello_wasm.wasm"   # relative to the manifest
//! extension-points = []
//!
//! [permissions]               # everything denied unless requested
//! network = false
//! filesystem = []
//! ```
//!
//! WebAssembly plugins implement the `ohl:plugin` WIT world in `wit/` and run
//! sandboxed: no file system, network, environment or standard I/O access.
//!
//! Every call into a plugin has exit clauses ([`Limits`]): a time limit (an
//! endless loop is interrupted and reported as [`PluginError::Timeout`]) and
//! a memory cap.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::Deserialize;

pub mod field_presets;
pub mod foundation_check;
pub mod help;
pub mod load_values;
pub mod pole_check;
pub mod sdk;
pub mod settings;
pub mod structure_load_cases;
pub use field_presets::{
    FIELD_PRESETS, FIELD_PRESETS_EXPORT, FieldInput, FieldInputTable, FieldPreset, InputPoint,
    OutFile, Outline, Place, PresetCut, ReportInput,
};
pub use foundation_check::FOUNDATION_CHECK_EXPORT;
pub use help::{HelpPages, HelpTopic};
pub use load_values::{LOAD_VALUES_EXPORT, LoadValues};
pub use pole_check::POLE_CHECK_EXPORT;
pub use settings::{
    Consent, PluginSettings, SETTINGS_FILE, STORAGE_ID, USER_DIR, consent_for, forget_consents,
    load_shared_consents, set_consents, shared_storage_dir, user_dir,
};
pub use structure_load_cases::STRUCTURE_LOAD_CASES_EXPORT;
use wasmtime::component::{Component, HasSelf, Linker, Resource, ResourceTable};
use wasmtime::{Config, Engine, ResourceLimiter, Store, Trap};
use wasmtime_wasi::clocks::WasiClocksView as _;
use wasmtime_wasi::p2::DynPollable;
use wasmtime_wasi::p2::bindings::clocks::monotonic_clock::Host as _;
use wasmtime_wasi::p2::bindings::sync::io::poll;
use wasmtime_wasi::{WasiCtx, WasiCtxBuilder, WasiCtxView, WasiView};

mod bindings {
    wasmtime::component::bindgen!({
        world: "plugin",
        path: "wit",
    });
}

mod io_bindings {
    wasmtime::component::bindgen!({
        world: "io-plugin",
        path: "wit",
    });
}

mod terrain_bindings {
    wasmtime::component::bindgen!({
        world: "terrain-plugin",
        path: "wit",
    });
}

pub use terrain_bindings::ohl::plugin::terrain_types::Surface;

mod project_bindings {
    wasmtime::component::bindgen!({
        world: "project-plugin",
        path: "wit",
    });
}

pub use project_bindings::ohl::plugin::project_types::{LibraryFile, Project};

mod code_bindings {
    wasmtime::component::bindgen!({
        world: "code-plugin",
        path: "wit",
    });
}

pub use code_bindings::ohl::plugin::code_types::{
    ClearanceMeasure, ClearancePreset, CodeInfo, Generated,
};

mod code_wind_bindings {
    wasmtime::component::bindgen!({
        world: "code-wind-plugin",
        path: "wit",
    });
}

/// Export name of the optional `structure-wind` interface of design-code
/// plugins.
pub const STRUCTURE_WIND_EXPORT: &str = "ohl:plugin/structure-wind@0.1.0";

mod rule_presets_bindings {
    wasmtime::component::bindgen!({
        world: "rule-presets-export",
        path: "wit",
    });
}

pub use rule_presets_bindings::exports::ohl::plugin::rule_presets::RulePreset;

/// Export name of the optional `rule-presets` interface of design-code
/// plugins.
pub const RULE_PRESETS_EXPORT: &str = "ohl:plugin/rule-presets@0.1.0";

mod sheet_templates_bindings {
    wasmtime::component::bindgen!({
        world: "sheet-templates-export",
        path: "wit",
    });
}

pub use sheet_templates_bindings::exports::ohl::plugin::sheet_templates::{
    SheetImage, SheetTemplate,
};

/// Export name of the optional `sheet-templates` interface of any plugin.
pub const SHEET_TEMPLATES_EXPORT: &str = "ohl:plugin/sheet-templates@0.1.0";

/// Extension point of plugins giving sheet templates (the
/// `sheet-templates` export, or `[[sheet-template]]` files in the
/// manifest).
pub const SHEET_TEMPLATES: &str = "sheet-templates";

mod wire_colours_bindings {
    wasmtime::component::bindgen!({
        world: "wire-colours-export",
        path: "wit",
    });
}

pub use wire_colours_bindings::exports::ohl::plugin::wire_colours::WireGroup;

/// Export name of the optional `wire-colours` interface of any plugin.
pub const WIRE_COLOURS_EXPORT: &str = "ohl:plugin/wire-colours@0.1.0";

mod check_weather_bindings {
    wasmtime::component::bindgen!({
        world: "check-weather-export",
        path: "wit",
    });
}

pub use check_weather_bindings::exports::ohl::plugin::check_weather::WeatherHint;

/// Export name of the optional `check-weather` interface of check plugins.
pub const CHECK_WEATHER_EXPORT: &str = "ohl:plugin/check-weather@0.1.0";

/// Extension point of plugins suggesting wire colours (the
/// `wire-colours` export).
pub const WIRE_COLOURS: &str = "wire-colours";

mod system_styles_bindings {
    wasmtime::component::bindgen!({
        world: "system-styles-export",
        path: "wit",
    });
}

pub use system_styles_bindings::exports::ohl::plugin::system_styles::{
    PhaseStyle, SystemInfo, SystemStyle,
};

/// Export name of the optional `system-styles` interface of any plugin.
pub const SYSTEM_STYLES_EXPORT: &str = "ohl:plugin/system-styles@0.1.0";

/// Extension point of plugins suggesting system styles (the
/// `system-styles` export).
pub const SYSTEM_STYLES: &str = "system-styles";

mod member_capacity_bindings {
    wasmtime::component::bindgen!({
        world: "member-capacity-export",
        path: "wit",
    });
}

pub use member_capacity_bindings::exports::ohl::plugin::member_capacity::{
    MemberInput, MemberResult, MethodInfo,
};

mod member_check_bindings {
    wasmtime::component::bindgen!({
        world: "member-check-export",
        path: "wit",
    });
}

/// The records of the `member-check` interface (2026-11-11): a
/// structure's members with their forces in every load case, and what a
/// plugin's method gives for each.
pub mod member_check {
    pub use super::member_check_bindings::exports::ohl::plugin::member_check::{
        Capacity, CaseForces, CaseUsage, CheckInput, EndBolts, EndCondition, EndConnection,
        LoadCase, Member, MemberBolts, MemberResult, MethodInfo, Part,
    };
}

/// Export name of the optional `member-check` interface of any plugin.
pub const MEMBER_CHECK_EXPORT: &str = "ohl:plugin/member-check@0.1.0";

mod joint_check_bindings {
    wasmtime::component::bindgen!({
        world: "joint-check-export",
        path: "wit",
    });
}

/// The records of the `joint-check` interface (2026-11-11): the plates',
/// covers', welds' and bolt groups' checks of a structure by a plugin.
pub mod joint_check {
    pub use super::joint_check_bindings::exports::ohl::plugin::joint_check::{
        BoltGroup, CaseUsage, JointInput, LoadCase, Part, PartResult, PlateSteel, Weld,
    };
}

/// Export name of the optional `joint-check` interface of any plugin.
pub const JOINT_CHECK_EXPORT: &str = "ohl:plugin/joint-check@0.1.0";

mod joint_check_full_bindings {
    wasmtime::component::bindgen!({
        world: "joint-check-full-export",
        path: "wit",
    });
}

/// The records of the `joint-check-full` interface (2026-11-18): the
/// joint check of `joint-check` with the plugin's parameter file.
pub mod joint_check_full {
    pub use super::joint_check_full_bindings::exports::ohl::plugin::joint_check_full::{
        BoltGroup, CaseUsage, JointInput, LoadCase, Part, PartResult, PlateSteel, Weld,
    };
}

/// Export name of the optional `joint-check-full` interface of any plugin.
pub const JOINT_CHECK_FULL_EXPORT: &str = "ohl:plugin/joint-check-full@0.1.0";

mod joint_check_moments_bindings {
    wasmtime::component::bindgen!({
        world: "joint-check-moments-export",
        path: "wit",
    });
}

/// The records of the `joint-check-moments` interface (2026-11-18): the
/// joint check of `joint-check-full` with every force on a part — a frame
/// member's end shear and moments, a weld's moments — and a plate's free
/// length in compression.
pub mod joint_check_moments {
    pub use super::joint_check_moments_bindings::exports::ohl::plugin::joint_check_moments::{
        BoltGroup, CaseUsage, JointInput, LoadCase, Part, PartMoments, PartResult, PlateSteel, Weld,
    };
}

/// Export name of the optional `joint-check-moments` interface of any
/// plugin.
pub const JOINT_CHECK_MOMENTS_EXPORT: &str = "ohl:plugin/joint-check-moments@0.1.0";

// One binding for `joint-check-groups`, `joint-check-groups-tension`,
// `joint-check-groups-prying`, `joint-check-bends`, (2026-11-25)
// `joint-check-welds`, (2026-11-27) `joint-check-groups-packing` and
// (2026-11-29) `joint-check-bends-eccentric`, whose
// functions take the first's records
// (2026-11-19): each export is looked up on its own
// ([`joint_check_groups_guest`], [`joint_check_groups_tension_guest`],
// [`joint_check_groups_prying_guest`], [`joint_check_bends_guest`],
// [`joint_check_welds_guest`]), so a plugin without the later ones loads
// as before.
mod joint_check_groups_bindings {
    wasmtime::component::bindgen!({
        world: "joint-check-groups-prying-export",
        path: "wit",
    });
}

/// The records of the `joint-check-groups` interface (2026-11-19, stage
/// 4.5 of the joint details): a joint's bolt groups under the members'
/// forces together — each physical bolt's force per case and its
/// distances to the plies' edges — and what a plugin gives per group.
pub mod joint_check_groups {
    pub use super::joint_check_groups_bindings::exports::ohl::plugin::joint_check_groups::{
        BoltLoad, CaseUsage, Group, GroupBolt, GroupInput, GroupResult, LoadCase, Ply,
    };
}

/// Export name of the optional `joint-check-groups` interface of any
/// plugin.
pub const JOINT_CHECK_GROUPS_EXPORT: &str = "ohl:plugin/joint-check-groups@0.1.0";

/// The records of the `joint-check-groups-tension` interface (2026-11-19,
/// stage 4.5 of the joint details): each bolt's tension per case and the
/// flanges it bends (prying), sent with the `joint-check-groups` records.
pub mod joint_check_groups_tension {
    pub use super::joint_check_groups_bindings::exports::ohl::plugin::joint_check_groups_tension::{
        BoltTension, GroupTension, Tee,
    };
}

/// Export name of the optional `joint-check-groups-tension` interface of
/// any plugin.
pub const JOINT_CHECK_GROUPS_TENSION_EXPORT: &str = "ohl:plugin/joint-check-groups-tension@0.1.0";

/// The records of the `joint-check-groups-prying` interface (2026-11-19,
/// the decision of that day): the bolts in tension with the plates
/// they bend (flanges without a web) besides the flanges, sent with the
/// `joint-check-groups` records.
pub mod joint_check_groups_prying {
    pub use super::joint_check_groups_bindings::exports::ohl::plugin::joint_check_groups_prying::{
        BoltPrying, GroupPrying,
    };
}

/// Export name of the optional `joint-check-groups-prying` interface of
/// any plugin.
pub const JOINT_CHECK_GROUPS_PRYING_EXPORT: &str = "ohl:plugin/joint-check-groups-prying@0.1.0";

/// The records of the `joint-check-bends` interface (2026-11-19, the
/// decision of that day): a bent plate's bend — the section along
/// its bend line and what acts on it per load case — checked by the
/// plugin's code; the cases and results are `joint-check-groups`'.
pub mod joint_check_bends {
    pub use super::joint_check_groups_bindings::exports::ohl::plugin::joint_check_bends::{
        Bend, BendInput, BendLoad,
    };
}

/// Export name of the optional `joint-check-bends` interface of any
/// plugin.
pub const JOINT_CHECK_BENDS_EXPORT: &str = "ohl:plugin/joint-check-bends@0.1.0";

/// The records of the `joint-check-bends-eccentric` interface (2026-11-29,
/// roadmap O44 L34, decision 21): per bend and load case the part of the
/// moment about the bend line that is the lap's eccentricity, sent with the
/// `joint-check-bends` records.
pub mod joint_check_bends_eccentric {
    pub use super::joint_check_groups_bindings::exports::ohl::plugin::joint_check_bends_eccentric::BendEccentric;
}

/// Export name of the optional `joint-check-bends-eccentric` interface of
/// any plugin.
pub const JOINT_CHECK_BENDS_ECCENTRIC_EXPORT: &str = "ohl:plugin/joint-check-bends-eccentric@0.1.0";

/// The `joint-check-bends-eccentric` export of an instance, looked up
/// alone.
fn joint_check_bends_eccentric_guest<T: 'static>(
    store: &mut wasmtime::Store<T>,
    instance: &wasmtime::component::Instance,
) -> wasmtime::Result<
    joint_check_groups_bindings::exports::ohl::plugin::joint_check_bends_eccentric::Guest,
> {
    let pre = instance.instance_pre(&*store);
    joint_check_groups_bindings::exports::ohl::plugin::joint_check_bends_eccentric::GuestIndices::new(
        &pre,
    )?
    .load(&mut *store, instance)
}

/// The records of the `joint-check-welds` interface (2026-11-25, roadmap
/// O44 J7b): a weld with its sides — one fillet or two — and what it
/// carries per load case, checked by the plugin's code; the cases and
/// results are `joint-check-groups`'.
pub mod joint_check_welds {
    pub use super::joint_check_groups_bindings::exports::ohl::plugin::joint_check_welds::{
        Weld, WeldInput, WeldLoad,
    };
}

/// Export name of the optional `joint-check-welds` interface of any
/// plugin.
pub const JOINT_CHECK_WELDS_EXPORT: &str = "ohl:plugin/joint-check-welds@0.1.0";

/// The records of the `joint-check-groups-packing` interface (2026-11-27,
/// roadmap O49 stage 1c): per group the packings in each bolt's grip, sent
/// with the `joint-check-groups` and `joint-check-groups-prying` records.
pub mod joint_check_groups_packing {
    pub use super::joint_check_groups_bindings::exports::ohl::plugin::joint_check_groups_packing::GroupPacking;
}

/// Export name of the optional `joint-check-groups-packing` interface of
/// any plugin.
pub const JOINT_CHECK_GROUPS_PACKING_EXPORT: &str = "ohl:plugin/joint-check-groups-packing@0.1.0";

/// The `joint-check-groups-packing` export of an instance, looked up
/// alone.
fn joint_check_groups_packing_guest<T: 'static>(
    store: &mut wasmtime::Store<T>,
    instance: &wasmtime::component::Instance,
) -> wasmtime::Result<
    joint_check_groups_bindings::exports::ohl::plugin::joint_check_groups_packing::Guest,
> {
    let pre = instance.instance_pre(&*store);
    joint_check_groups_bindings::exports::ohl::plugin::joint_check_groups_packing::GuestIndices::new(
        &pre,
    )?
    .load(&mut *store, instance)
}

/// The `joint-check-welds` export of an instance, looked up alone.
fn joint_check_welds_guest<T: 'static>(
    store: &mut wasmtime::Store<T>,
    instance: &wasmtime::component::Instance,
) -> wasmtime::Result<joint_check_groups_bindings::exports::ohl::plugin::joint_check_welds::Guest> {
    let pre = instance.instance_pre(&*store);
    joint_check_groups_bindings::exports::ohl::plugin::joint_check_welds::GuestIndices::new(&pre)?
        .load(&mut *store, instance)
}

/// The `joint-check-bends` export of an instance, looked up alone.
fn joint_check_bends_guest<T: 'static>(
    store: &mut wasmtime::Store<T>,
    instance: &wasmtime::component::Instance,
) -> wasmtime::Result<joint_check_groups_bindings::exports::ohl::plugin::joint_check_bends::Guest> {
    let pre = instance.instance_pre(&*store);
    joint_check_groups_bindings::exports::ohl::plugin::joint_check_bends::GuestIndices::new(&pre)?
        .load(&mut *store, instance)
}

/// The `joint-check-groups` export of an instance, looked up alone.
fn joint_check_groups_guest<T: 'static>(
    store: &mut wasmtime::Store<T>,
    instance: &wasmtime::component::Instance,
) -> wasmtime::Result<joint_check_groups_bindings::exports::ohl::plugin::joint_check_groups::Guest>
{
    let pre = instance.instance_pre(&*store);
    joint_check_groups_bindings::exports::ohl::plugin::joint_check_groups::GuestIndices::new(&pre)?
        .load(&mut *store, instance)
}

/// The `joint-check-groups-prying` export of an instance, looked up
/// alone.
fn joint_check_groups_prying_guest<T: 'static>(
    store: &mut wasmtime::Store<T>,
    instance: &wasmtime::component::Instance,
) -> wasmtime::Result<
    joint_check_groups_bindings::exports::ohl::plugin::joint_check_groups_prying::Guest,
> {
    let pre = instance.instance_pre(&*store);
    joint_check_groups_bindings::exports::ohl::plugin::joint_check_groups_prying::GuestIndices::new(
        &pre,
    )?
    .load(&mut *store, instance)
}

/// The `joint-check-groups-tension` export of an instance, looked up
/// alone.
fn joint_check_groups_tension_guest<T: 'static>(
    store: &mut wasmtime::Store<T>,
    instance: &wasmtime::component::Instance,
) -> wasmtime::Result<
    joint_check_groups_bindings::exports::ohl::plugin::joint_check_groups_tension::Guest,
> {
    let pre = instance.instance_pre(&*store);
    joint_check_groups_bindings::exports::ohl::plugin::joint_check_groups_tension::GuestIndices::new(
        &pre,
    )?
    .load(&mut *store, instance)
}

mod bolt_distances_bindings {
    wasmtime::component::bindgen!({
        world: "bolt-distances-export",
        path: "wit",
    });
}

/// The records of the `bolt-distances` interface (2026-11-11): a
/// plugin's minimum bolt distances for the bolt tools.
pub mod bolt_distances {
    pub use super::bolt_distances_bindings::exports::ohl::plugin::bolt_distances::{
        DistanceInput, Distances,
    };
}

/// Export name of the optional `bolt-distances` interface of any plugin.
pub const BOLT_DISTANCES_EXPORT: &str = "ohl:plugin/bolt-distances@0.1.0";

mod bolt_distances_full_bindings {
    wasmtime::component::bindgen!({
        world: "bolt-distances-full-export",
        path: "wit",
    });
}

/// The records of the `bolt-distances-full` interface (2026-11-18, third
/// round): the minimum distances with the end's bolts and the plugin's
/// parameter file, the force per bolt the plugin's own when no analysis
/// gives one.
pub mod bolt_distances_full {
    pub use super::bolt_distances_full_bindings::exports::ohl::plugin::bolt_distances_full::{
        Bolts, DistanceInput, Distances,
    };
}

/// Export name of the optional `bolt-distances-full` interface of any
/// plugin.
pub const BOLT_DISTANCES_FULL_EXPORT: &str = "ohl:plugin/bolt-distances-full@0.1.0";

mod layout_practice_bindings {
    wasmtime::component::bindgen!({
        world: "layout-practice-export",
        path: "wit",
    });
}

/// Export name of the optional `layout-practice` interface of any
/// plugin (2026-11-25, O44 L24): a detailing practice for the joint layout,
/// as the text of a practice file.
pub const LAYOUT_PRACTICE_EXPORT: &str = "ohl:plugin/layout-practice@0.1.0";

/// The longest practice text a plugin may give, bytes (a practice is a few
/// dozen lines; more is refused, naming the plugin).
pub const LAYOUT_PRACTICE_MAX: usize = 64 * 1024;

// One binding for `member-check-full`, `member-check-bracing`,
// `member-check-default-bolts`, `member-limits` and
// `member-check-whole-lengths`, whose functions take the first's records
// (2026-11-19, 2026-11-26, 2026-12-25): each export is looked up on its own
// ([`member_check_full_guest`], [`member_check_bracing_guest`],
// [`member_check_default_bolts_guest`], [`member_limits_guest`],
// [`member_check_whole_lengths_guest`]), so a plugin without the newer ones
// loads as before.
mod member_check_full_bindings {
    wasmtime::component::bindgen!({
        world: "member-check-whole-lengths-export",
        path: "wit",
    });
}

/// The records of the `member-check-full` interface (2026-11-18): a
/// structure's members with everything OpenOHL's own checks read, the
/// plugin's parameter file, and what a plugin's method gives for each.
pub mod member_check_full {
    pub use super::member_check_full_bindings::exports::ohl::plugin::member_check_full::{
        Braced, Capacity, CaseForces, CaseResult, Condition, EndBolts, EndConnection, FullInput,
        FullOutput, LoadCase, Member, MemberBolts, MemberEnd, MemberResult, OntoLeg,
        ProfileProperties, Section,
    };
}

/// Export name of the optional `member-check-full` interface of any
/// plugin.
pub const MEMBER_CHECK_FULL_EXPORT: &str = "ohl:plugin/member-check-full@0.1.0";

/// The records of the `member-check-bracing` interface (2026-11-19): what
/// braces each member, sent with the `member-check-full` records.
pub mod member_check_bracing {
    pub use super::member_check_full_bindings::exports::ohl::plugin::member_check_bracing::{
        BracingPoint, MemberBracing, Restraint, RunPiece,
    };
}

/// Export name of the optional `member-check-bracing` interface of any
/// plugin.
pub const MEMBER_CHECK_BRACING_EXPORT: &str = "ohl:plugin/member-check-bracing@0.1.0";

/// The records of the `member-check-default-bolts` interface (2026-11-26,
/// O19 stage 5): the bolt OpenOHL takes for the holes of a member whose
/// data gives no bolts, sent with the `member-check-full` records.
pub mod member_check_default_bolts {
    pub use super::member_check_full_bindings::exports::ohl::plugin::member_check_default_bolts::DefaultBolt;
}

/// Export name of the optional `member-check-default-bolts` interface of
/// any plugin.
pub const MEMBER_CHECK_DEFAULT_BOLTS_EXPORT: &str = "ohl:plugin/member-check-default-bolts@0.1.0";

/// The `member-check-full` export of an instance, looked up alone.
fn member_check_full_guest<T: 'static>(
    store: &mut wasmtime::Store<T>,
    instance: &wasmtime::component::Instance,
) -> wasmtime::Result<member_check_full_bindings::exports::ohl::plugin::member_check_full::Guest> {
    let pre = instance.instance_pre(&*store);
    member_check_full_bindings::exports::ohl::plugin::member_check_full::GuestIndices::new(&pre)?
        .load(&mut *store, instance)
}

/// The `member-check-bracing` export of an instance, looked up alone.
fn member_check_bracing_guest<T: 'static>(
    store: &mut wasmtime::Store<T>,
    instance: &wasmtime::component::Instance,
) -> wasmtime::Result<member_check_full_bindings::exports::ohl::plugin::member_check_bracing::Guest>
{
    let pre = instance.instance_pre(&*store);
    member_check_full_bindings::exports::ohl::plugin::member_check_bracing::GuestIndices::new(&pre)?
        .load(&mut *store, instance)
}

/// The `member-check-default-bolts` export of an instance, looked up alone.
fn member_check_default_bolts_guest<T: 'static>(
    store: &mut wasmtime::Store<T>,
    instance: &wasmtime::component::Instance,
) -> wasmtime::Result<
    member_check_full_bindings::exports::ohl::plugin::member_check_default_bolts::Guest,
> {
    let pre = instance.instance_pre(&*store);
    member_check_full_bindings::exports::ohl::plugin::member_check_default_bolts::GuestIndices::new(
        &pre,
    )?
    .load(&mut *store, instance)
}

/// The records of the `member-limits` interface (2026-11-26, O49): the
/// limits a design code puts on its members' sizes (slenderness, flat
/// width to thickness, least thickness), worked out by the plugin.
pub mod member_limits {
    pub use super::member_check_full_bindings::exports::ohl::plugin::member_limits::MemberLimit;
}

/// Export name of the optional `member-limits` interface of any plugin.
pub const MEMBER_LIMITS_EXPORT: &str = "ohl:plugin/member-limits@0.1.0";

/// The `member-limits` export of an instance, looked up alone.
fn member_limits_guest<T: 'static>(
    store: &mut wasmtime::Store<T>,
    instance: &wasmtime::component::Instance,
) -> wasmtime::Result<member_check_full_bindings::exports::ohl::plugin::member_limits::Guest> {
    let pre = instance.instance_pre(&*store);
    member_check_full_bindings::exports::ohl::plugin::member_limits::GuestIndices::new(&pre)?
        .load(&mut *store, instance)
}

/// Export name of the optional `member-check-whole-lengths` interface of
/// any plugin (2026-12-25): the member check and the limits with the pieces
/// of members cut at an attachment point told apart.
pub const MEMBER_CHECK_WHOLE_LENGTHS_EXPORT: &str = "ohl:plugin/member-check-whole-lengths@0.1.0";

/// The `member-check-whole-lengths` export of an instance, looked up alone.
fn member_check_whole_lengths_guest<T: 'static>(
    store: &mut wasmtime::Store<T>,
    instance: &wasmtime::component::Instance,
) -> wasmtime::Result<
    member_check_full_bindings::exports::ohl::plugin::member_check_whole_lengths::Guest,
> {
    let pre = instance.instance_pre(&*store);
    member_check_full_bindings::exports::ohl::plugin::member_check_whole_lengths::GuestIndices::new(
        &pre,
    )?
    .load(&mut *store, instance)
}

/// What a plugin gave by `member-limits` for `input`, checked: only
/// members sent; a value and bounds that are numbers (a bound not a
/// number, or neither bound given, refused); a name. Errors name plugin
/// `name`.
fn check_limits_output(
    name: &str,
    input: &member_check_full::FullInput,
    given: &[member_limits::MemberLimit],
) -> Result<(), PluginError> {
    let bad = |m: String| PluginError::Runtime(format!("plugin {name}: member-limits: {m}"));
    let sent: std::collections::HashSet<&str> =
        input.members.iter().map(|m| m.id.as_str()).collect();
    for l in given {
        if !sent.contains(l.member.as_str()) {
            return Err(bad(format!(
                "a limit for member \"{}\", not sent",
                l.member
            )));
        }
        if l.name.trim().is_empty() {
            return Err(bad(format!(
                "a limit without a name on member \"{}\"",
                l.member
            )));
        }
        if !l.value.is_finite() {
            return Err(bad(format!(
                "{} of member \"{}\" is not a number",
                l.name, l.member
            )));
        }
        if l.maximum.is_none() && l.minimum.is_none() {
            return Err(bad(format!(
                "{} of member \"{}\" has neither a largest nor a smallest value",
                l.name, l.member
            )));
        }
        if l.maximum.iter().chain(&l.minimum).any(|b| !b.is_finite()) {
            return Err(bad(format!(
                "a bound of {} of member \"{}\" is not a number",
                l.name, l.member
            )));
        }
    }
    Ok(())
}

/// What a plugin gave for `input` by `member-check-full`,
/// `member-check-bracing` or `member-check-default-bolts`, checked: a result only for members sent, once
/// each; a load case only once and only those sent; no negative usage; no
/// capacity that is not a positive number. Errors name plugin `name`.
fn check_full_output(
    name: &str,
    input: &member_check_full::FullInput,
    given: &member_check_full::FullOutput,
) -> Result<(), PluginError> {
    let bad = |m: String| PluginError::Runtime(format!("plugin {name}: {m}"));
    let sent: std::collections::HashSet<&str> =
        input.members.iter().map(|m| m.id.as_str()).collect();
    let mut seen = std::collections::HashSet::new();
    for r in &given.results {
        if !sent.contains(r.id.as_str()) {
            return Err(bad(format!(
                "a result for member {}, which was not sent",
                r.id
            )));
        }
        if !seen.insert(r.id.as_str()) {
            return Err(bad(format!("two results for member {}", r.id)));
        }
        let mut cases = std::collections::HashSet::new();
        for u in &r.cases {
            if u.load_case as usize >= input.cases.len() || !cases.insert(u.load_case) {
                return Err(bad(format!(
                    "member {}: a result for load case {} (not sent, or given twice)",
                    r.id, u.load_case
                )));
            }
            // Infinite or not a number: failing, kept as it is (as the
            // core's own methods report it); a negative share: wrong.
            if u.usage.is_some_and(|x| x < 0.0) {
                return Err(bad(format!("member {}: a negative usage", r.id)));
            }
        }
        if r.capacities
            .iter()
            .any(|c| !(c.value.is_finite() && c.value >= 0.0))
        {
            return Err(bad(format!(
                "member {}: a capacity that is not a number or is negative",
                r.id
            )));
        }
    }
    Ok(())
}

/// Extension point of plugins checking the members of structures by a
/// design method (the `member-check` export, 2026-11-11).
pub const MEMBER_CHECK: &str = "member-check";

/// Export name of the optional `member-capacity` interface of any plugin.
pub const MEMBER_CAPACITY_EXPORT: &str = "ohl:plugin/member-capacity@0.1.0";

/// Extension point of plugins giving member capacities by a design
/// method (the `member-capacity` export, 2026-10-27).
pub const MEMBER_CAPACITY: &str = "member-capacity";

mod check_bindings {
    wasmtime::component::bindgen!({
        world: "check-plugin",
        path: "wit",
    });
}

pub use check_bindings::exports::ohl::plugin::check::{
    CheckInfo, Choice, ConductorPair, Evaluated, ValueTable,
};

/// Extension point of check plugins (`check-plugin` world).
pub const CHECK: &str = "check";

/// Extension point of design-code plugins (`code-plugin` world).
pub const DESIGN_CODE: &str = "design-code";

pub use bindings::ohl::plugin::types::PluginInfo;
pub use io_bindings::ohl::plugin::io_types::{Direction, Format};

/// Version (major, minor) of the plugin interface implemented by this host.
pub const SDK_VERSION: (u64, u64) = (0, 3);

/// File name of plugin manifests.
pub const MANIFEST_FILE: &str = "ohl-plugin.toml";

/// The manifest of the plugin in `dir` ([`MANIFEST_FILE`]).
pub fn manifest_path(dir: &Path) -> PathBuf {
    dir.join(MANIFEST_FILE)
}

/// Errors raised while loading or running plugins.
#[derive(Debug)]
pub enum PluginError {
    /// The manifest could not be read or parsed.
    Manifest {
        /// Manifest path.
        path: PathBuf,
        /// What went wrong.
        message: String,
    },
    /// The plugin targets an interface version this host does not support.
    Incompatible {
        /// Plugin name.
        plugin: String,
        /// Version the plugin targets.
        requested: String,
    },
    /// The plugin requests permissions that are not granted.
    PermissionDenied {
        /// Plugin name.
        plugin: String,
        /// Description of the requested permission.
        permission: String,
    },
    /// The plugin tier cannot be loaded by this host.
    UnsupportedTier(String),
    /// A plugin call exceeded its time limit and was interrupted.
    Timeout {
        /// Plugin name.
        plugin: String,
        /// Function that was running.
        function: &'static str,
        /// The limit that was exceeded.
        limit: Duration,
        /// Whether the plugin's manifest asks for more than it was given
        /// (not allowed yet).
        held: bool,
    },
    /// Error from the WebAssembly runtime (compilation, instantiation, a trap
    /// or exceeding the memory cap).
    Runtime(String),
}

impl fmt::Display for PluginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Manifest { path, message } => write!(f, "{}: {message}", path.display()),
            Self::Incompatible { plugin, requested } => write!(
                f,
                "plugin {plugin} targets plugin interface {requested}, host supports {}.{}",
                SDK_VERSION.0, SDK_VERSION.1,
            ),
            Self::PermissionDenied { plugin, permission } => {
                write!(
                    f,
                    "plugin {plugin} requests a permission that is not granted: {permission}"
                )
            }
            Self::UnsupportedTier(tier) => {
                write!(f, "plugin tier \"{tier}\" cannot be loaded by this host")
            }
            Self::Timeout {
                plugin,
                function,
                limit,
                held,
            } => {
                write!(
                    f,
                    "plugin {plugin}: {function} did not finish within {limit:?} and was interrupted \
                     (endless loop or too much work for one call)"
                )?;
                if *held {
                    write!(f, "\n{}", held_note(plugin))?;
                }
                Ok(())
            }
            Self::Runtime(message) => write!(f, "plugin runtime error: {message}"),
        }
    }
}

impl std::error::Error for PluginError {}

impl From<wasmtime::Error> for PluginError {
    fn from(error: wasmtime::Error) -> Self {
        Self::Runtime(format!("{error:#}"))
    }
}

/// How a plugin is implemented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    /// WebAssembly component, sandboxed.
    Wasm,
    /// Python package or script, run through the Python bindings.
    Python,
}

impl fmt::Display for Tier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Wasm => "wasm",
            Self::Python => "python",
        })
    }
}

/// `[plugin]` section of a manifest.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct PluginSection {
    /// Unique plugin name.
    pub name: String,
    /// Plugin version.
    pub version: String,
    /// One-line description.
    #[serde(default)]
    pub description: String,
    /// Plugin interface version targeted, `"major.minor"`.
    pub sdk: String,
    /// Implementation tier.
    pub tier: Tier,
    /// Entry file, relative to the manifest.
    pub entry: PathBuf,
    /// Extension points the plugin contributes to.
    #[serde(default)]
    pub extension_points: Vec<String>,
}

/// `[permissions]` section of a manifest. Everything is denied by default.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Permissions {
    /// Network access.
    #[serde(default)]
    pub network: bool,
    /// Directories the plugin wants to read or write.
    #[serde(default)]
    pub filesystem: Vec<String>,
}

/// `[limits]` section of a manifest: more time or memory than the host's
/// defaults for one call (a plugin reading large files), granted up to
/// [`Limits::MAX_TIMEOUT`] and [`Limits::MAX_MEMORY_BYTES`].
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct RequestedLimits {
    /// Longest call, seconds.
    #[serde(default)]
    pub seconds: Option<u64>,
    /// Largest memory, MiB.
    #[serde(default)]
    pub memory_mib: Option<u64>,
}

/// A `[[column]]` of a manifest: a column the plugin adds to one of the
/// app's tables. Its values are kept with the objects under
/// `plugin.name` ([`Manifest::field_key`]) and saved with the project; a
/// project opened without the plugin still shows them (unused).
///
/// ```toml
/// [[column]]
/// table = "circuits"        # structures, sections, circuits, systems,
///                           # jumpers, alignments or routes
/// name = "insulation_level" # unique in the plugin: letters, digits, _ -
/// title = "insulation level"
/// help = "LeV Table 2.4.1: the row of the lightning impulse level"
/// values = ["low", "high"]  # a choice; none: typed
/// default = "high"          # shown where not set
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableColumn {
    /// The table it is added to.
    pub table: String,
    /// Its name in the plugin.
    pub name: String,
    /// Its header (default: its name).
    #[serde(default)]
    pub title: String,
    /// What it holds, in words.
    #[serde(default)]
    pub help: String,
    /// The values it is chosen from; none: typed.
    #[serde(default)]
    pub values: Vec<String>,
    /// The value shown where none is set.
    #[serde(default)]
    pub default: Option<String>,
}

/// A `[[sheet-template]]` of a manifest: a sheet template file (`.ohlsheet`)
/// the plugin ships, no code needed; its images next to it.
///
/// ```toml
/// [[sheet-template]]
/// file = "templates/a1.ohlsheet"
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestTemplate {
    /// The file, inside the plugin's folder.
    pub file: PathBuf,
}

/// A sheet template a plugin gives ([`WasmHost::sheet_templates`]): from
/// its `sheet-templates` export, or a file its manifest names.
#[derive(Debug, Clone, PartialEq)]
pub struct TemplatePreset {
    /// Its name (a file's: the file name without its extension).
    pub name: String,
    /// What it is for.
    pub description: String,
    /// The template's text (.ohlsheet).
    pub template: String,
    /// Its images: name, media type, bytes (a file's: read next to it).
    pub images: Vec<(String, String, Vec<u8>)>,
    /// The folder its images are read from (a file's), else none.
    pub dir: Option<PathBuf>,
}

/// The tables a plugin may add columns to.
pub const COLUMN_TABLES: [&str; 7] = [
    "structures",
    "sections",
    "circuits",
    "systems",
    "jumpers",
    "alignments",
    "routes",
];

/// The largest reach a plugin's check may declare, m (more: refused —
/// declare none instead, and the whole line is taken).
pub const MAX_REACH_M: f64 = 10_000.0;

/// A plugin's checks' reach (`[reach]` in its manifest; optional,
/// 2026-11-20): the plan distance from the checked wires within which
/// other objects — of the same line or of other lines — can change a
/// check's result. A check run on a network's working set pulls in what
/// lies within it; 0: only what the working set holds (the conductors of
/// its spans and those on its structures).
///
/// ```toml
/// [reach]
/// default = 0.0                       # m, every check not named below
/// check = { "phase-distance" = 0.0 }  # m, per check id
/// ```
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckReach {
    /// Every check not named in `check`, m (none: not declared).
    #[serde(default)]
    pub default: Option<f64>,
    /// Per check id, m.
    #[serde(default)]
    pub check: std::collections::BTreeMap<String, f64>,
}

impl CheckReach {
    fn check(&self) -> Result<(), String> {
        let ok = |v: f64| v.is_finite() && (0.0..=MAX_REACH_M).contains(&v);
        if let Some(d) = self.default
            && !ok(d)
        {
            return Err(format!(
                "default {d}: 0 to {MAX_REACH_M} m (or none: the whole line)"
            ));
        }
        for (id, v) in &self.check {
            if !ok(*v) {
                return Err(format!(
                    "check {id}: {v}: 0 to {MAX_REACH_M} m (or none: the whole line)"
                ));
            }
        }
        Ok(())
    }
}

/// A parsed `ohl-plugin.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Plugin identity and entry point.
    pub plugin: PluginSection,
    /// Requested permissions.
    #[serde(default)]
    pub permissions: Permissions,
    /// Requested limits (more than the defaults).
    #[serde(default)]
    pub limits: RequestedLimits,
    /// `[[column]]`s the plugin adds to the app's tables.
    #[serde(default, rename = "column")]
    pub columns: Vec<TableColumn>,
    /// `[[sheet-template]]` files the plugin ships.
    #[serde(default, rename = "sheet-template")]
    pub sheet_templates: Vec<ManifestTemplate>,
    /// `[[plan-set]]` files the plugin ships (2026-10-24): the drawings to
    /// make in one go with its sheet templates (`.ohlset`).
    #[serde(default, rename = "plan-set")]
    pub plan_sets: Vec<ManifestTemplate>,
    /// `[[class-scheme]]` files the plugin ships (2026-10-27): LiDAR class
    /// schemes (`.ohlc`, e.g. a utility's survey standard), offered where
    /// the application chooses one.
    #[serde(default, rename = "class-scheme")]
    pub class_schemes: Vec<ManifestTemplate>,
    /// `[field-input]`: the points the host gathers for the plugin's
    /// `field-presets` export (2026-10-31; none: none gathered).
    #[serde(default, rename = "field-input")]
    pub field_input: Option<FieldInputTable>,
    /// `[help]`: the plugin's own help pages (2026-11-12; none: none),
    /// shipped in its folder ([`help`]).
    #[serde(default)]
    pub help: HelpPages,
    /// `[reach]`: how far from what its checks check other objects can
    /// change their results (2026-11-20, the country server's phase 10;
    /// optional — none declared: the most conservative default, the
    /// working set's whole line and every line near it,
    /// [`Manifest::check_reach`]).
    #[serde(default)]
    pub reach: Option<CheckReach>,
    /// Directory containing the manifest.
    #[serde(skip)]
    pub dir: PathBuf,
}

impl Manifest {
    /// Parses a manifest from text. `dir` is the directory it belongs to.
    pub fn parse(text: &str, dir: &Path) -> Result<Self, PluginError> {
        let mut manifest: Self = toml::from_str(text).map_err(|e| PluginError::Manifest {
            path: manifest_path(dir),
            message: e.to_string(),
        })?;
        manifest.dir = dir.to_owned();
        // The entry stays inside the plugin's folder (it is copied there on
        // install).
        let inside = manifest
            .plugin
            .entry
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)));
        if !inside || manifest.plugin.entry.as_os_str().is_empty() {
            return Err(PluginError::Manifest {
                path: manifest_path(dir),
                message: format!(
                    "entry {}: a path inside the plugin's folder",
                    manifest.plugin.entry.display()
                ),
            });
        }
        let bad = |message: String| PluginError::Manifest {
            path: manifest_path(dir),
            message,
        };
        for (what, list) in [
            ("sheet-template", &manifest.sheet_templates),
            ("plan-set", &manifest.plan_sets),
            ("class-scheme", &manifest.class_schemes),
        ] {
            for t in list {
                let inside = t
                    .file
                    .components()
                    .all(|c| matches!(c, std::path::Component::Normal(_)));
                if !inside || t.file.as_os_str().is_empty() {
                    return Err(bad(format!(
                        "{what} {}: a file inside the plugin's folder",
                        t.file.display()
                    )));
                }
            }
        }
        if let Some(f) = &manifest.field_input {
            f.check().map_err(|m| bad(format!("field-input: {m}")))?;
        }
        // A help page that may not be used is left out, and said.
        manifest.help.leave_out();
        if let Some(r) = &manifest.reach {
            r.check().map_err(|m| bad(format!("reach: {m}")))?;
        }
        let mut names = std::collections::BTreeSet::new();
        for c in &manifest.columns {
            if !COLUMN_TABLES.contains(&c.table.as_str()) {
                return Err(bad(format!(
                    "column {}: table \"{}\" is not one of {}",
                    c.name,
                    c.table,
                    COLUMN_TABLES.join(", ")
                )));
            }
            let ok = |s: &str| {
                !s.is_empty()
                    && s.chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
            };
            if !ok(&c.name) {
                return Err(bad(format!(
                    "column \"{}\": a name of letters, digits, _ and -",
                    c.name
                )));
            }
            if !names.insert((c.table.clone(), c.name.clone())) {
                return Err(bad(format!("column {} twice in {}", c.name, c.table)));
            }
            if let Some(d) = &c.default
                && !c.values.is_empty()
                && !c.values.contains(d)
            {
                return Err(bad(format!(
                    "column {}: default \"{d}\" is not one of its values",
                    c.name
                )));
            }
        }
        Ok(manifest)
    }

    /// The key a column's values are kept under on the objects:
    /// `plugin.column`.
    pub fn field_key(&self, column: &TableColumn) -> String {
        format!("{}.{}", self.plugin.name, column.name)
    }

    /// The reach check `id` declares, m (`[reach]`: its own, else the
    /// default); none: not declared — the most conservative default
    /// applies (the working set's whole line and every line near it).
    pub fn check_reach(&self, id: &str) -> Option<f64> {
        let r = self.reach.as_ref()?;
        r.check.get(id).copied().or(r.default)
    }

    /// Loads `ohl-plugin.toml` from a plugin directory.
    pub fn load(dir: &Path) -> Result<Self, PluginError> {
        let path = manifest_path(dir);
        let text = std::fs::read_to_string(&path).map_err(|e| PluginError::Manifest {
            path: path.clone(),
            message: e.to_string(),
        })?;
        Self::parse(&text, dir)
    }

    /// Absolute path of the entry file.
    pub fn entry_path(&self) -> PathBuf {
        self.dir.join(&self.plugin.entry)
    }

    /// The help page the plugin declares for `topic` (`[help]`), as an
    /// absolute path, when the file is there.
    pub fn help_page(&self, topic: HelpTopic<'_>) -> Option<PathBuf> {
        help::page_in(&self.dir, self.help.page(topic)?)
    }

    /// Checks that the plugin targets an interface version this host supports.
    ///
    /// Before 1.0, major and minor must match exactly. From 1.0, the major
    /// must match and the plugin's minor must not exceed the host's.
    pub fn check_compatible(&self) -> Result<(), PluginError> {
        let incompatible = || PluginError::Incompatible {
            plugin: self.plugin.name.clone(),
            requested: self.plugin.sdk.clone(),
        };
        let (major, minor) = self
            .plugin
            .sdk
            .split_once('.')
            .and_then(|(a, b)| Some((a.parse::<u64>().ok()?, b.parse::<u64>().ok()?)))
            .ok_or_else(incompatible)?;
        let (host_major, host_minor) = SDK_VERSION;
        let compatible = if host_major == 0 {
            major == 0 && minor == host_minor
        } else {
            major == host_major && minor <= host_minor
        };
        if compatible {
            Ok(())
        } else {
            Err(incompatible())
        }
    }

    /// Checks that every requested permission can be granted.
    ///
    /// No permissions can be granted yet; granting will be tied to user and
    /// server roles (DESIGN_GOALS §4).
    pub fn check_permissions(&self) -> Result<(), PluginError> {
        let denied = |permission: String| PluginError::PermissionDenied {
            plugin: self.plugin.name.clone(),
            permission,
        };
        if self.permissions.network {
            return Err(denied("network".into()));
        }
        if let Some(dir) = self.permissions.filesystem.first() {
            return Err(denied(format!("filesystem: {dir}")));
        }
        Ok(())
    }

    /// What the user must allow before this plugin is used as it asks
    /// (security review 2026-10-26, L1 and M6): a Python plugin runs
    /// unsandboxed, with the user's rights; a WebAssembly plugin asking
    /// more time or memory a call than the defaults ([`Limits`]).
    /// Nothing to allow: the default (all off).
    pub fn asks(&self) -> Consent {
        let d = Limits::default();
        let python = self.plugin.tier == Tier::Python;
        Consent {
            unsandboxed: python,
            seconds: self
                .limits
                .seconds
                .filter(|s| !python && Duration::from_secs(*s) > d.call_timeout),
            memory_mib: self
                .limits
                .memory_mib
                .filter(|m| !python && m.saturating_mul(1 << 20) > d.max_memory_bytes as u64),
        }
    }

    /// What is still to allow ([`Manifest::asks`] beyond `given`), if
    /// anything.
    pub fn to_allow(&self, given: Option<&Consent>) -> Option<Consent> {
        let asked = self.asks();
        let given = given.copied().unwrap_or_default();
        let open = Consent {
            unsandboxed: asked.unsandboxed && !given.unsandboxed,
            seconds: asked
                .seconds
                .filter(|s| given.seconds.is_none_or(|g| g < *s)),
            memory_mib: asked
                .memory_mib
                .filter(|m| given.memory_mib.is_none_or(|g| g < *m)),
        };
        (open != Consent::default()).then_some(asked)
    }

    /// The key of this plugin version in the consents (`name@version`).
    pub fn consent_key(&self) -> String {
        settings::consent_key(&self.plugin.name, &self.plugin.version)
    }
}

/// A plugin directory found by [`discover`]: its manifest, or why it does
/// not read.
#[derive(Debug, Clone)]
pub struct Found {
    /// The plugin's directory (holding `ohl-plugin.toml`).
    pub dir: PathBuf,
    /// The manifest, or the error reading it.
    pub manifest: Result<Manifest, String>,
}

impl Found {
    /// Why the plugin cannot be used here (unreadable manifest, other
    /// interface version, permissions not granted, entry file missing);
    /// `None` when it can.
    pub fn problem(&self) -> Option<String> {
        let m = match &self.manifest {
            Err(e) => return Some(e.clone()),
            Ok(m) => m,
        };
        if let Err(e) = m.check_compatible() {
            return Some(e.to_string());
        }
        // A Python plugin runs with the user's rights: its permissions
        // section restricts nothing, so it is not "checked" (it is allowed
        // or not: [`Manifest::asks`]).
        if m.plugin.tier != Tier::Python
            && let Err(e) = m.check_permissions()
        {
            return Some(e.to_string());
        }
        if !m.entry_path().is_file() {
            return Some(format!(
                "entry file {} not found (not built?)",
                m.entry_path().display()
            ));
        }
        None
    }

    /// Whether its manifest lists the extension point `point` (e.g.
    /// [`DESIGN_CODE`]).
    pub fn provides(&self, point: &str) -> bool {
        self.manifest
            .as_ref()
            .is_ok_and(|m| m.plugin.extension_points.iter().any(|e| e == point))
    }

    /// The plugin's name (the directory's when the manifest does not read).
    pub fn name(&self) -> String {
        match &self.manifest {
            Ok(m) => m.plugin.name.clone(),
            Err(_) => self
                .dir
                .file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
        }
    }
}

/// The plugins in `root`: `root` itself when it holds a manifest, else each
/// directory directly in it that does (sorted by directory name). A missing
/// `root` holds none.
pub fn discover(root: &Path) -> Vec<Found> {
    let found = |dir: &Path| Found {
        dir: dir.to_owned(),
        manifest: Manifest::load(dir).map_err(|e| e.to_string()),
    };
    if manifest_path(root).is_file() {
        return vec![found(root)];
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| manifest_path(p).is_file())
        .collect();
    dirs.sort();
    dirs.iter().map(|d| found(d)).collect()
}

/// Installs the plugin in directory `from` into `root` (the user's plugin
/// directory), as `root/<name>`: the whole directory, without `target`
/// and hidden entries — so the files its manifest names (sheet templates,
/// class schemes, data) come with it — and, for a WebAssembly plugin, its
/// entry file out of the build tree (not the rest of that tree). Refused
/// when the
/// plugin cannot be used ([`Found::problem`]) or, unless `replace`, when
/// it is installed already. Returns the installed directory.
pub fn install(from: &Path, root: &Path, replace: bool) -> Result<PathBuf, PluginError> {
    let io = |e: std::io::Error| PluginError::Runtime(e.to_string());
    let found = Found {
        dir: from.to_owned(),
        manifest: Manifest::load(from).map_err(|e| e.to_string()),
    };
    if let Some(problem) = found.problem() {
        return Err(PluginError::Runtime(problem));
    }
    let manifest = found.manifest.expect("no problem: it reads");
    let name = &manifest.plugin.name;
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        || name.starts_with('.')
    {
        return Err(PluginError::Runtime(format!(
            "plugin name \"{name}\": use letters, digits, - _ ."
        )));
    }
    let to = root.join(name);
    if std::fs::canonicalize(&to).ok() == std::fs::canonicalize(from).ok() && to.exists() {
        return Err(PluginError::Runtime(format!(
            "{name} is installed from there"
        )));
    }
    if to.exists() {
        if !replace {
            return Err(PluginError::Runtime(format!(
                "{name} is installed already ({})",
                to.display()
            )));
        }
        std::fs::remove_dir_all(&to).map_err(io)?;
    }
    std::fs::create_dir_all(&to).map_err(io)?;
    match manifest.plugin.tier {
        Tier::Wasm => {
            copy_tree(from, &to, 0).map_err(io)?;
            let source = manifest.entry_path();
            let real = |p: &Path| p.canonicalize().map_err(io);
            if !real(&source)?.starts_with(real(from)?) {
                return Err(PluginError::Runtime(format!(
                    "{name}: entry {} is outside the plugin's folder",
                    source.display()
                )));
            }
            let entry = to.join(&manifest.plugin.entry);
            if let Some(parent) = entry.parent() {
                std::fs::create_dir_all(parent).map_err(io)?;
            }
            std::fs::copy(source, entry).map_err(io)?;
        }
        Tier::Python => copy_tree(from, &to, 0).map_err(io)?,
    }
    Ok(to)
}

/// The content hash of the plugin in `dir` as it is installed (2026-12-08,
/// a server's plugin set): SHA-256, hex, over every file [`install`]
/// copies — the directory without `target`, `__pycache__` and hidden
/// entries, and a WebAssembly plugin's entry file wherever it lies — each
/// as its path relative to `dir` (with `/`), its length and its bytes, in
/// the order of their paths. A plugin folder and its installed copy hash
/// alike; any changed byte changes it. At most 16 levels deep.
pub fn content_hash(dir: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    fn walk(root: &Path, at: &Path, depth: usize, out: &mut Vec<PathBuf>) -> Result<(), String> {
        if depth > 16 {
            return Err(format!("{}: deeper than 16 levels", root.display()));
        }
        let entries = std::fs::read_dir(at).map_err(|e| format!("{}: {e}", at.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| e.to_string())?;
            let name = entry.file_name();
            let text = name.to_string_lossy();
            if text.starts_with('.') || text == "target" || text == "__pycache__" {
                continue;
            }
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            if kind.is_dir() {
                walk(root, &entry.path(), depth + 1, out)?;
            } else if kind.is_file() {
                out.push(entry.path());
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(dir, dir, 0, &mut files)?;
    if let Ok(m) = Manifest::load(dir)
        && m.plugin.tier == Tier::Wasm
    {
        let entry = m.entry_path();
        if entry.is_file() && !files.contains(&entry) {
            files.push(entry);
        }
    }
    let rel = |p: &Path| {
        p.strip_prefix(dir)
            .unwrap_or(p)
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/")
    };
    let mut named: Vec<(String, PathBuf)> = files.into_iter().map(|p| (rel(&p), p)).collect();
    named.sort();
    let mut h = Sha256::new();
    for (name, path) in named {
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        h.update(name.as_bytes());
        h.update([0u8]);
        h.update((bytes.len() as u64).to_le_bytes());
        h.update(&bytes);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Copies a directory tree, without `target` and hidden entries; at most
/// 16 levels deep (an exit clause against link loops).
fn copy_tree(from: &Path, to: &Path, depth: usize) -> std::io::Result<()> {
    if depth > 16 {
        return Err(std::io::Error::other(
            "directory tree deeper than 16 levels",
        ));
    }
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let text = name.to_string_lossy();
        if text.starts_with('.') || text == "target" || text == "__pycache__" {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &to.join(&name), depth + 1)?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), to.join(&name))?;
        }
    }
    Ok(())
}

/// Exit clauses applied to every plugin call.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Maximum wall-clock time of one call (and of instantiation).
    pub call_timeout: Duration,
    /// Maximum linear memory of a plugin instance, in bytes.
    pub max_memory_bytes: usize,
}

impl Limits {
    /// The most time a manifest may ask for one call.
    pub const MAX_TIMEOUT: Duration = Duration::from_secs(600);

    /// The time one call of a plugin bundled with OpenOHL may take
    /// ([`WasmHost::with_bundled_root`]; the design codes that were the
    /// core's, 2026-11-18): a structure's whole member check, every member
    /// and load case in one call. Measured on the largest tower of the
    /// real-line comparison (3 030 members with its joint details: 11.7 s
    /// for 91 load cases, under load; `docs/development/plugins.md`), some
    /// ten times that, within [`Limits::MAX_TIMEOUT`]. User plugins keep
    /// 5 s.
    pub const BUNDLED_CALL_TIMEOUT: Duration = Duration::from_secs(120);

    /// The memory a plugin bundled with OpenOHL may grow to in one call:
    /// the most a 32-bit WebAssembly memory addresses
    /// ([`Limits::MAX_MEMORY_BYTES`]; 2026-11-18: a tower of 3 000 members
    /// with its joint details in 100 load cases does not fit the 256 MiB of
    /// a user plugin — every member's forces and words of every case cross
    /// in one call). Only what it uses is taken.
    pub const BUNDLED_MAX_MEMORY: usize = Self::MAX_MEMORY_BYTES;
    /// The most memory a manifest may ask for (WebAssembly 32-bit: 4 GiB).
    pub const MAX_MEMORY_BYTES: usize = 4 << 30;

    /// The largest WebAssembly file taken as a plugin's program
    /// (2026-12-24). It is compiled before its first call, which no time
    /// limit stops, and compilers are written for programs people write:
    /// the largest one shipped has 0.74 MB, this is some forty times that.
    pub const MAX_ENTRY_BYTES: u64 = 32 << 20;

    /// These limits raised to what `manifest` asks for, as far as the user
    /// allowed it for this plugin version in the plugin manager
    /// ([`consent_for`]; nothing allowed: not raised) — a plugin does not
    /// raise its own limits (security review 2026-10-26, M6). Never
    /// lowered; capped.
    pub fn for_manifest(self, manifest: &Manifest) -> Self {
        let consent = consent_for(&manifest.plugin.name, &manifest.plugin.version);
        self.raised(&manifest.limits, &consent.unwrap_or_default())
    }

    /// These limits raised to what is `asked`, at most to what is
    /// `allowed`.
    pub fn raised(self, asked: &RequestedLimits, allowed: &Consent) -> Self {
        let mut l = self;
        if let Some(s) = asked.seconds.zip(allowed.seconds).map(|(a, b)| a.min(b)) {
            l.call_timeout = l
                .call_timeout
                .max(Duration::from_secs(s).min(Self::MAX_TIMEOUT));
        }
        if let Some(m) = asked
            .memory_mib
            .zip(allowed.memory_mib)
            .map(|(a, b)| a.min(b))
        {
            let bytes = usize::try_from(m.saturating_mul(1 << 20)).unwrap_or(usize::MAX);
            l.max_memory_bytes = l.max_memory_bytes.max(bytes.min(Self::MAX_MEMORY_BYTES));
        }
        l
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            call_timeout: Duration::from_secs(5),
            max_memory_bytes: 256 * 1024 * 1024,
        }
    }
}

/// What a joint check gave (`joint-check` or `joint-check-full`), each
/// part's number with its usages (load case, usage), checked against what
/// was sent: a result for a part or a load case not sent or given twice,
/// a usage that is not a number or is negative, is an error naming the
/// plugin `name`. An infinite usage is kept (failing: a resistance of
/// nothing, as the core's own plate checks report it).
fn check_part_results(
    name: &str,
    sent: impl Iterator<Item = u32>,
    cases: usize,
    given: impl Iterator<Item = (u32, Vec<(u32, f64)>)>,
) -> Result<(), PluginError> {
    let bad = |m: String| PluginError::Runtime(format!("plugin {name}: {m}"));
    let sent: std::collections::HashSet<u32> = sent.collect();
    let mut seen = std::collections::HashSet::new();
    for (id, usages) in given {
        if !sent.contains(&id) || !seen.insert(id) {
            return Err(bad(format!(
                "a result for joint part {id} (not sent, or given twice)"
            )));
        }
        let mut done = std::collections::HashSet::new();
        for (case, usage) in usages {
            if case as usize >= cases || !done.insert(case) {
                return Err(bad(format!(
                    "joint part {id}: a usage for load case {case} (not sent, or given twice)"
                )));
            }
            if usage.is_nan() || usage < 0.0 {
                return Err(bad(format!(
                    "joint part {id}: a usage that is not a number or is negative"
                )));
            }
        }
    }
    Ok(())
}

/// Resolution of the plugin time limit.
const EPOCH_TICK: Duration = Duration::from_millis(10);

impl Limits {
    /// Epoch ticks until a call is interrupted.
    ///
    /// The ticker runs independently of calls, so its first tick can come
    /// right after a call starts. One extra tick guarantees the plugin gets
    /// at least `call_timeout` (the remaining ticks are each ≥ one
    /// [`EPOCH_TICK`] apart); it is interrupted at most about one tick later.
    fn deadline_ticks(&self) -> u64 {
        self.call_timeout
            .as_millis()
            .div_ceil(EPOCH_TICK.as_millis()) as u64
            + 1
    }

    /// The time of one call of `store`'s plugin begins now: for its own
    /// code (the epoch) and for the host functions it waits in
    /// ([`HostState::until`]).
    fn start(&self, store: &mut Store<HostState>) {
        store.set_epoch_deadline(self.deadline_ticks());
        store.data_mut().until = Instant::now() + self.call_timeout + EPOCH_TICK;
    }
}

/// Background thread advancing the engine's epoch every [`EPOCH_TICK`];
/// running plugin code is interrupted when its deadline epoch is reached.
struct EpochTicker {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl EpochTicker {
    fn start(engine: &Engine) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let engine = engine.clone();
            let stop = stop.clone();
            std::thread::Builder::new()
                .name("ohl-plugin-epoch".into())
                .spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        std::thread::sleep(EPOCH_TICK);
                        engine.increment_epoch();
                    }
                })
                .expect("spawn plugin epoch thread")
        };
        Self {
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for EpochTicker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct HostState {
    wasi: WasiCtx,
    table: ResourceTable,
    limits: Budget,
    /// When the call under way is to end ([`Limits::start`]).
    until: Instant,
}

impl HostState {
    /// A fully sandboxed guest's: no standard input and output, no
    /// environment, file system or network.
    fn new(limits: &Limits) -> Self {
        Self {
            wasi: WasiCtxBuilder::new().build(),
            table: ResourceTable::new(),
            limits: Budget::new(limits.max_memory_bytes),
            until: Instant::now(),
        }
    }
}

/// Waiting, the one thing a plugin does outside its own code that takes
/// time by itself (`std::thread::sleep`): the epoch does not act there, so
/// each wait also ends with the call's time, and the plugin is stopped as
/// one that computes for too long is (2026-12-24).
impl poll::Host for HostState {
    fn poll(&mut self, mut list: Vec<Resource<DynPollable>>) -> wasmtime::Result<Vec<u32>> {
        let asked = list.len();
        if asked == 0 {
            return self.table.poll(list);
        }
        let left = self.until.saturating_duration_since(Instant::now());
        let left = u64::try_from(left.as_nanos()).unwrap_or(u64::MAX);
        let end = self.clocks().subscribe_duration(left)?;
        list.push(Resource::new_borrow(end.rep()));
        let ready = self.table.poll(list);
        poll::HostPollable::drop(&mut self.table, end)?;
        let mut ready = ready?;
        ready.retain(|&i| (i as usize) < asked);
        if ready.is_empty() {
            return Err(Trap::Interrupt.into());
        }
        Ok(ready)
    }
}

impl poll::HostPollable for HostState {
    fn ready(&mut self, p: Resource<DynPollable>) -> wasmtime::Result<bool> {
        poll::HostPollable::ready(&mut self.table, p)
    }

    fn block(&mut self, p: Resource<DynPollable>) -> wasmtime::Result<()> {
        poll::Host::poll(self, vec![p]).map(|_| ())
    }

    fn drop(&mut self, p: Resource<DynPollable>) -> wasmtime::Result<()> {
        poll::HostPollable::drop(&mut self.table, p)
    }
}

/// Core instances a plugin's store may hold (a component is a few).
pub const MAX_INSTANCES: usize = 64;
/// Linear memories a plugin's store may hold.
pub const MAX_MEMORIES: usize = 16;
/// Tables a plugin's store may hold.
pub const MAX_TABLES: usize = 64;
/// Elements of one table.
pub const MAX_TABLE_ELEMENTS: usize = 1 << 20;

/// What a plugin's store may take: its memories together at most
/// [`Limits::max_memory_bytes`] (not each), and a few instances, memories
/// and tables (security review 2026-10-26, M6).
struct Budget {
    max_memory: usize,
    used: usize,
}

impl Budget {
    fn new(max_memory: usize) -> Self {
        Self {
            max_memory,
            used: 0,
        }
    }
}

impl ResourceLimiter for Budget {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        let more = desired.saturating_sub(current);
        if self.used.saturating_add(more) > self.max_memory {
            return Ok(false);
        }
        self.used += more;
        Ok(true)
    }

    fn table_growing(
        &mut self,
        _current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        Ok(desired <= MAX_TABLE_ELEMENTS)
    }

    fn instances(&self) -> usize {
        MAX_INSTANCES
    }

    fn tables(&self) -> usize {
        MAX_TABLES
    }

    fn memories(&self) -> usize {
        MAX_MEMORIES
    }
}

impl WasiView for HostState {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}

/// Loads and runs WebAssembly plugins. Create one per application and reuse it.
pub struct WasmHost {
    engine: Engine,
    linker: Linker<HostState>,
    limits: Limits,
    _ticker: EpochTicker,
    /// The components compiled by this host, by entry file, with the file's
    /// time and length when compiled (2026-11-18: a plugin of 400 kB took
    /// 0.7 s to compile at every call; a file changed is compiled again).
    compiled: std::sync::Mutex<
        std::collections::HashMap<PathBuf, (std::time::SystemTime, u64, Component)>,
    >,
    /// The folder of the plugins bundled with OpenOHL (its own
    /// `plugins/codes`, [`WasmHost::with_bundled_root`]): a plugin there is
    /// given [`Limits::BUNDLED_CALL_TIMEOUT`] a call; none: no plugin is.
    bundled_root: Option<PathBuf>,
}

impl WasmHost {
    /// Creates a host with a sandboxed WASI environment and default [`Limits`].
    pub fn new() -> Result<Self, PluginError> {
        Self::with_limits(Limits::default())
    }

    /// Creates a host with the given limits.
    pub fn with_limits(limits: Limits) -> Result<Self, PluginError> {
        let mut config = Config::new();
        config.epoch_interruption(true);
        let engine = Engine::new(&config)?;
        let mut linker = Linker::new(&engine);
        wasmtime_wasi::p2::add_to_linker_sync(&mut linker)?;
        // Waiting in its place, with an end.
        linker.allow_shadowing(true);
        poll::add_to_linker::<_, HasSelf<HostState>>(&mut linker, |state| state)?;
        linker.allow_shadowing(false);
        let ticker = EpochTicker::start(&engine);
        Ok(Self {
            engine,
            linker,
            limits,
            _ticker: ticker,
            compiled: std::sync::Mutex::new(std::collections::HashMap::new()),
            bundled_root: None,
        })
    }

    /// This host with `root` the folder of the plugins bundled with
    /// OpenOHL (its own `plugins/codes`, found beside the program): a
    /// plugin inside it is given at least [`Limits::BUNDLED_CALL_TIMEOUT`]
    /// a call (decided 2026-11-18: the design codes moved out of the core
    /// check a whole structure with every load case in one call); every
    /// other plugin keeps its limits ([`Limits::default`], raised only as
    /// its manifest asks and the user allowed).
    pub fn with_bundled_root(mut self, root: Option<PathBuf>) -> Self {
        self.bundled_root = root.map(|r| r.canonicalize().unwrap_or(r));
        self
    }

    /// Whether the plugin in `dir` is one bundled with OpenOHL (inside
    /// [`WasmHost::with_bundled_root`]'s folder).
    pub fn is_bundled(&self, dir: &Path) -> bool {
        let Some(root) = &self.bundled_root else {
            return false;
        };
        let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
        dir.starts_with(root)
    }

    /// Limits applied to plugin calls.
    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// The component of the WebAssembly file `entry`, compiled once per host
    /// while the file stays the same (its time and length).
    fn component(&self, entry: &Path) -> Result<Component, PluginError> {
        let stamp = std::fs::metadata(entry)
            .ok()
            .and_then(|m| Some((m.modified().ok()?, m.len())));
        let compiled = || {
            self.compiled
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        };
        if let Some((t, n)) = stamp
            && let Some((t0, n0, c)) = compiled().get(entry)
            && *t0 == t
            && *n0 == n
        {
            return Ok(c.clone());
        }
        if let Some((_, n)) = stamp
            && n > Limits::MAX_ENTRY_BYTES
        {
            return Err(PluginError::Runtime(format!(
                "{}: {} MB, more than the {} MB a plugin's program may have (build it with \
                 `--release`, and keep data in files beside the manifest)",
                entry.display(),
                n.div_ceil(1 << 20),
                Limits::MAX_ENTRY_BYTES >> 20,
            )));
        }
        let c = Component::from_file(&self.engine, entry)?;
        if let Some((t, n)) = stamp {
            compiled().insert(entry.to_path_buf(), (t, n, c.clone()));
        }
        Ok(c)
    }

    /// Reads and checks the manifest in `dir` (WebAssembly tier,
    /// compatibility, permissions and, if given, the extension point the
    /// plugin must list, with what to call it), compiles the component and
    /// sets up a sandboxed store with the limits the manifest asks for.
    fn prepare(&self, dir: &Path, point: Option<(&str, &str)>) -> Result<Prepared, PluginError> {
        let manifest = Manifest::load(dir)?;
        if manifest.plugin.tier != Tier::Wasm {
            return Err(PluginError::UnsupportedTier(
                manifest.plugin.tier.to_string(),
            ));
        }
        manifest.check_compatible()?;
        manifest.check_permissions()?;
        if let Some((point, kind)) = point
            && !manifest.plugin.extension_points.iter().any(|e| e == point)
        {
            return Err(PluginError::Manifest {
                path: manifest_path(dir),
                message: format!("{kind} lists the extension point \"{point}\""),
            });
        }
        let mut limits = self.limits.for_manifest(&manifest);
        if self.is_bundled(dir) {
            limits.call_timeout = limits.call_timeout.max(Limits::BUNDLED_CALL_TIMEOUT);
            limits.max_memory_bytes = limits.max_memory_bytes.max(Limits::BUNDLED_MAX_MEMORY);
        }
        let component = self.component(&manifest.entry_path())?;
        let mut store = Store::new(&self.engine, HostState::new(&limits));
        store.limiter(|state| &mut state.limits);
        limits.start(&mut store);
        // Files, models and surfaces cross between host and plugin: as
        // much as its memory may hold.
        store.set_hostcall_fuel(limits.max_memory_bytes);
        Ok(Prepared {
            manifest,
            component,
            store,
            limits,
        })
    }

    /// Loads the plugin in `dir`: reads its manifest, checks compatibility
    /// and permissions, compiles and instantiates it, with the limits its
    /// manifest asks for.
    pub fn load(&self, dir: &Path) -> Result<WasmPlugin, PluginError> {
        let mut p = self.prepare(dir, None)?;
        let instance = bindings::Plugin::instantiate(&mut p.store, &p.component, &self.linker)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        Ok(WasmPlugin {
            manifest: p.manifest,
            store: p.store,
            instance,
            limits: p.limits,
        })
    }

    /// Loads a file-format plugin (`io-plugin` world, extension point
    /// `io` in its manifest), with the limits its manifest asks for.
    pub fn load_io(&self, dir: &Path) -> Result<WasmIoPlugin, PluginError> {
        let mut p = self.prepare(dir, Some(("io", "a file-format plugin")))?;
        let instance = io_bindings::IoPlugin::instantiate(&mut p.store, &p.component, &self.linker)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        Ok(WasmIoPlugin {
            manifest: p.manifest,
            store: p.store,
            instance,
            limits: p.limits,
        })
    }

    /// Loads a terrain plugin (`terrain-plugin` world, extension point
    /// `terrain` in its manifest), with the limits its manifest asks for.
    pub fn load_terrain(&self, dir: &Path) -> Result<WasmTerrainPlugin, PluginError> {
        let mut p = self.prepare(dir, Some(("terrain", "a terrain plugin")))?;
        let instance =
            terrain_bindings::TerrainPlugin::instantiate(&mut p.store, &p.component, &self.linker)
                .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        Ok(WasmTerrainPlugin {
            manifest: p.manifest,
            store: p.store,
            instance,
            limits: p.limits,
        })
    }

    /// Loads a project plugin (`project-plugin` world, extension point
    /// `project` in its manifest), with the limits its manifest asks for.
    pub fn load_project(&self, dir: &Path) -> Result<WasmProjectPlugin, PluginError> {
        let mut p = self.prepare(dir, Some(("project", "a project plugin")))?;
        let instance =
            project_bindings::ProjectPlugin::instantiate(&mut p.store, &p.component, &self.linker)
                .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        Ok(WasmProjectPlugin {
            manifest: p.manifest,
            store: p.store,
            instance,
            limits: p.limits,
        })
    }

    /// Loads a design-code plugin (`code-plugin` world, extension point
    /// [`DESIGN_CODE`] in its manifest), with the limits its manifest asks
    /// for.
    /// A plugin that also exports `structure-wind` (the
    /// `code-wind-plugin` world) is loaded with it; one built without it
    /// loads as before and gives no wind factors. The same for the
    /// optional `rule-presets` export (`code-rules-plugin`): looked for on
    /// its own, none without it.
    pub fn load_code(&self, dir: &Path) -> Result<WasmCodePlugin, PluginError> {
        let mut p = self.prepare(dir, Some((DESIGN_CODE, "a design-code plugin")))?;
        let fail = |e, p: &Prepared| classify(e, &p.manifest, "instantiation", p.limits);
        let has = |name: &str| p.component.get_export_index(None, name).is_some();
        let (wind, rules) = (has(STRUCTURE_WIND_EXPORT), has(RULE_PRESETS_EXPORT));
        let component_instance = self
            .linker
            .instantiate(&mut p.store, &p.component)
            .map_err(|e| fail(e, &p))?;
        let instance = if wind {
            CodeInstance::Wind(
                code_wind_bindings::CodeWindPlugin::new(&mut p.store, &component_instance)
                    .map_err(|e| fail(e, &p))?,
            )
        } else {
            CodeInstance::Plain(
                code_bindings::CodePlugin::new(&mut p.store, &component_instance)
                    .map_err(|e| fail(e, &p))?,
            )
        };
        let rule_presets = if rules {
            Some(
                rule_presets_bindings::RulePresetsExport::new(&mut p.store, &component_instance)
                    .map_err(|e| fail(e, &p))?,
            )
        } else {
            None
        };
        Ok(WasmCodePlugin {
            manifest: p.manifest,
            store: p.store,
            instance,
            rule_presets,
            limits: p.limits,
        })
    }
}

/// A design-code plugin's instance: with the `structure-wind` export or
/// without.
enum CodeInstance {
    Plain(code_bindings::CodePlugin),
    Wind(code_wind_bindings::CodeWindPlugin),
}

/// A loaded design-code plugin.
pub struct WasmCodePlugin {
    manifest: Manifest,
    store: Store<HostState>,
    instance: CodeInstance,
    /// The optional `rule-presets` export.
    rule_presets: Option<rule_presets_bindings::RulePresetsExport>,
    limits: Limits,
}

impl WasmCodePlugin {
    /// The plugin's manifest.
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Calls `describe`.
    pub fn describe(&mut self) -> Result<CodeInfo, PluginError> {
        self.limits.start(&mut self.store);
        let limits = self.limits;
        match &self.instance {
            CodeInstance::Plain(i) => i.call_describe(&mut self.store),
            CodeInstance::Wind(i) => i.call_describe(&mut self.store).map(code_info),
        }
        .map_err(|e| classify(e, &self.manifest, "describe", limits))
    }

    /// Calls `generate` with a parameter file's text (inner `Err`: the
    /// plugin's own error, about the file).
    pub fn generate(&mut self, parameters: &str) -> Result<Result<Generated, String>, PluginError> {
        self.limits.start(&mut self.store);
        let limits = self.limits;
        match &self.instance {
            CodeInstance::Plain(i) => i.call_generate(&mut self.store, parameters),
            CodeInstance::Wind(i) => i
                .call_generate(&mut self.store, parameters)
                .map(|r| r.map(generated)),
        }
        .map_err(|e| classify(e, &self.manifest, "generate", limits))
    }

    /// Whether the plugin exports `structure-wind` (built for it).
    pub fn has_structure_wind(&self) -> bool {
        matches!(self.instance, CodeInstance::Wind(_))
    }

    /// Calls `structure-wind` with a parameter file's text: the code's
    /// wind factors for structures as a section library's text with a
    /// `[wind]` table, or none (also for a plugin built without the
    /// export). Inner `Err`: the plugin's own error, about the file.
    pub fn structure_wind(
        &mut self,
        parameters: &str,
    ) -> Result<Result<Option<String>, String>, PluginError> {
        let CodeInstance::Wind(i) = &self.instance else {
            return Ok(Ok(None));
        };
        self.limits.start(&mut self.store);
        let limits = self.limits;
        i.ohl_plugin_structure_wind()
            .call_structure_wind(&mut self.store, parameters)
            .map_err(|e| classify(e, &self.manifest, "structure-wind", limits))
    }

    /// Whether the plugin exports `rule-presets` (built for it).
    pub fn has_rule_presets(&self) -> bool {
        self.rule_presets.is_some()
    }

    /// Calls `rule-presets` with a parameter file's text (empty: none
    /// given): the code's presets of clearance rules, none for a plugin
    /// built without the export. Inner `Err`: the plugin's own error,
    /// about the file.
    pub fn rule_presets(
        &mut self,
        parameters: &str,
    ) -> Result<Result<Vec<RulePreset>, String>, PluginError> {
        let Some(i) = &self.rule_presets else {
            return Ok(Ok(Vec::new()));
        };
        self.limits.start(&mut self.store);
        let limits = self.limits;
        i.ohl_plugin_rule_presets()
            .call_rule_presets(&mut self.store, parameters)
            .map_err(|e| classify(e, &self.manifest, "rule-presets", limits))
    }
}

/// The types of the `code-wind-plugin` bindings are the same WIT types as
/// those of `code-plugin`, generated twice: converted field by field.
fn code_info(c: code_wind_bindings::ohl::plugin::code_types::CodeInfo) -> CodeInfo {
    CodeInfo {
        name: c.name,
        version: c.version,
        description: c.description,
        parameters_template: c.parameters_template,
    }
}

fn generated(g: code_wind_bindings::ohl::plugin::code_types::Generated) -> Generated {
    use code_wind_bindings::ohl::plugin::code_types::ClearanceMeasure as M;
    Generated {
        weather_cases: g.weather_cases,
        load_cases: g.load_cases,
        notes: g.notes,
        clearance_presets: g
            .clearance_presets
            .into_iter()
            .map(|p| ClearancePreset {
                name: p.name,
                measure: match p.measure {
                    M::Vertical => ClearanceMeasure::Vertical,
                    M::Radial => ClearanceMeasure::Radial,
                },
                rules: p.rules,
                weather_cases: p.weather_cases,
            })
            .collect(),
    }
}

impl WasmHost {
    /// Loads a check plugin (`check-plugin` world, extension point
    /// [`CHECK`] in its manifest), with the limits its manifest asks for.
    pub fn load_check(&self, dir: &Path) -> Result<WasmCheckPlugin, PluginError> {
        let p = self.prepare(dir, Some((CHECK, "a check plugin")))?;
        self.check_instance(p.manifest, p.component, p.store, p.limits)
    }

    fn check_instance(
        &self,
        manifest: Manifest,
        component: Component,
        mut store: Store<HostState>,
        limits: Limits,
    ) -> Result<WasmCheckPlugin, PluginError> {
        let instance =
            check_bindings::CheckPlugin::instantiate(&mut store, &component, &self.linker)
                .map_err(|e| classify(e, &manifest, "instantiation", limits))?;
        Ok(WasmCheckPlugin {
            manifest,
            component,
            store,
            instance,
            limits,
        })
    }

    /// Another instance of check plugin `plugin` (its own store: one per
    /// thread), without compiling it again.
    pub fn another_check(&self, plugin: &WasmCheckPlugin) -> Result<WasmCheckPlugin, PluginError> {
        let mut store = Store::new(&self.engine, HostState::new(&plugin.limits));
        store.limiter(|state| &mut state.limits);
        plugin.limits.start(&mut store);
        store.set_hostcall_fuel(plugin.limits.max_memory_bytes);
        self.check_instance(
            plugin.manifest.clone(),
            plugin.component.clone(),
            store,
            plugin.limits,
        )
    }
}

/// A loaded check plugin.
pub struct WasmCheckPlugin {
    manifest: Manifest,
    component: Component,
    store: Store<HostState>,
    instance: check_bindings::CheckPlugin,
    limits: Limits,
}

impl WasmCheckPlugin {
    /// The plugin's manifest.
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call<T>(
        &mut self,
        function: &'static str,
        f: impl FnOnce(
            &check_bindings::exports::ohl::plugin::check::Guest,
            &mut Store<HostState>,
        ) -> wasmtime::Result<T>,
    ) -> Result<T, PluginError> {
        self.limits.start(&mut self.store);
        let limits = self.limits;
        f(self.instance.ohl_plugin_check(), &mut self.store)
            .map_err(|e| classify(e, &self.manifest, function, limits))
    }

    /// Calls `checks`.
    pub fn checks(&mut self) -> Result<Vec<CheckInfo>, PluginError> {
        self.call("checks", |g, s| g.call_checks(s))
    }

    /// Calls `value-tables` (inner `Err`: the plugin's own error, about the
    /// values).
    pub fn value_tables(
        &mut self,
        check: &str,
        values: &str,
    ) -> Result<Result<Vec<ValueTable>, String>, PluginError> {
        self.call("value-tables", |g, s| g.call_value_tables(s, check, values))
    }

    /// Calls `edit-value`: the values file with that cell changed.
    pub fn edit_value(
        &mut self,
        check: &str,
        values: &str,
        cell: [u32; 3],
        text: &str,
    ) -> Result<Result<String, String>, PluginError> {
        self.call("edit-value", |g, s| {
            g.call_edit_value(s, check, values, cell[0], cell[1], cell[2], text)
        })
    }

    /// Calls `evaluate` for one pair and its stations.
    pub fn evaluate(
        &mut self,
        check: &str,
        values: &str,
        choices: &[u32],
        pair: &ConductorPair,
        stations: &[f64],
    ) -> Result<Result<Evaluated, String>, PluginError> {
        self.call("evaluate", |g, s| {
            g.call_evaluate(s, check, values, choices, pair, stations)
        })
    }
}

/// The check plugins in `roots` (each as [`discover`] reads it): those
/// whose manifest lists [`CHECK`], usable or not; a name found again is
/// left out.
pub fn discover_checks(roots: &[PathBuf]) -> Vec<Found> {
    let mut names = std::collections::BTreeSet::new();
    roots
        .iter()
        .flat_map(|r| discover(r))
        .filter(|f| f.provides(CHECK))
        .filter(|f| names.insert(f.name()))
        .collect()
}

/// The plan sets plugin `dir`'s manifest names (`[[plan-set]]`): each
/// file's name (without its extension) and text.
pub fn plan_sets(dir: &Path) -> Result<Vec<(String, String)>, PluginError> {
    let manifest = Manifest::load(dir)?;
    let mut out = Vec::new();
    for t in &manifest.plan_sets {
        let path = dir.join(&t.file);
        let text = std::fs::read_to_string(&path).map_err(|e| PluginError::Manifest {
            path: path.clone(),
            message: e.to_string(),
        })?;
        let name = t
            .file
            .file_stem()
            .map_or(String::new(), |s| s.to_string_lossy().into_owned());
        out.push((name, text));
    }
    Ok(out)
}

/// The LiDAR class schemes plugin `dir`'s manifest names
/// (`[[class-scheme]]`, 2026-10-27): each file's name (without its
/// extension) and path. Read where they are (a scheme is a file the
/// application keeps using).
pub fn class_schemes(dir: &Path) -> Result<Vec<(String, PathBuf)>, PluginError> {
    let manifest = Manifest::load(dir)?;
    Ok(manifest
        .class_schemes
        .iter()
        .map(|t| {
            let name = t
                .file
                .file_stem()
                .map_or(String::new(), |s| s.to_string_lossy().into_owned());
            (name, dir.join(&t.file))
        })
        .collect())
}

/// The plugins in `roots` giving sheet templates (each as [`discover`]
/// reads it): those whose manifest lists [`SHEET_TEMPLATES`] or names
/// template files; a name found again is left out.
pub fn discover_sheet_templates(roots: &[PathBuf]) -> Vec<Found> {
    let mut names = std::collections::BTreeSet::new();
    roots
        .iter()
        .flat_map(|r| discover(r))
        .filter(|f| {
            f.provides(SHEET_TEMPLATES)
                || f.manifest
                    .as_ref()
                    .is_ok_and(|m| !m.sheet_templates.is_empty() || !m.plan_sets.is_empty())
        })
        .filter(|f| names.insert(f.name()))
        .collect()
}

/// The design-code plugins in `roots` (each as [`discover`] reads it):
/// those whose manifest lists [`DESIGN_CODE`], usable or not; a name
/// found again is left out.
pub fn discover_codes(roots: &[PathBuf]) -> Vec<Found> {
    let mut names = std::collections::BTreeSet::new();
    roots
        .iter()
        .flat_map(|r| discover(r))
        .filter(|f| f.provides(DESIGN_CODE))
        .filter(|f| names.insert(f.name()))
        .collect()
}

/// What a plugin of any world says about itself
/// ([`WasmHost::describe_any`]).
#[derive(Debug, Clone)]
pub struct Description {
    /// The worlds it was loaded in (`code-plugin`, `io-plugin`,
    /// `terrain-plugin`, `project-plugin`, `check-plugin` or the minimal
    /// `plugin`).
    pub worlds: Vec<&'static str>,
    /// Name, version and description from its `describe` (from the
    /// manifest for a check plugin, which has none).
    pub info: PluginInfo,
    /// What else it offers, one line each: its formats, checks, the size of
    /// its parameter template.
    pub details: Vec<String>,
}

/// "format geojson: GeoJSON (.geojson, importer)".
fn format_line(
    id: &str,
    description: &str,
    extension: &str,
    direction: Option<Direction>,
) -> String {
    let direction = match direction {
        Some(Direction::Importer) => ", importer",
        Some(Direction::Exporter) => ", exporter",
        None => "",
    };
    format!("format {id}: {description} (.{extension}{direction})")
}

impl WasmHost {
    /// The plan sets plugin `dir`'s manifest names (`[[plan-set]]`): each
    /// file's name (without its extension) and text, read as they are
    /// (the caller checks them).
    pub fn plan_sets(&self, dir: &Path) -> Result<Vec<(String, String)>, PluginError> {
        plan_sets(dir)
    }

    /// The sheet templates of the plugin in `dir`: the files its manifest
    /// names (read as they are, no code run), then those of its
    /// `sheet-templates` export when it is a WebAssembly plugin built with
    /// it (one built without it, or before it, gives none). Its own error
    /// (why it has none) comes back as an `Err` naming it.
    pub fn sheet_templates(&self, dir: &Path) -> Result<Vec<TemplatePreset>, PluginError> {
        let manifest = Manifest::load(dir)?;
        let mut out = Vec::new();
        for t in &manifest.sheet_templates {
            let path = dir.join(&t.file);
            let text = std::fs::read_to_string(&path).map_err(|e| PluginError::Manifest {
                path: path.clone(),
                message: e.to_string(),
            })?;
            out.push(TemplatePreset {
                name: t
                    .file
                    .file_stem()
                    .map_or(String::new(), |s| s.to_string_lossy().into_owned()),
                description: String::new(),
                template: text,
                images: Vec::new(),
                dir: path.parent().map(Path::to_path_buf),
            });
        }
        // Code: only a WebAssembly plugin whose entry is there.
        if manifest.plugin.tier != Tier::Wasm || !manifest.entry_path().is_file() {
            return Ok(out);
        }
        let mut p = self.prepare(dir, None)?;
        if p.component
            .get_export_index(None, SHEET_TEMPLATES_EXPORT)
            .is_none()
        {
            return Ok(out);
        }
        let name = p.manifest.plugin.name.clone();
        let fail = |e, p: &Prepared, what| classify(e, &p.manifest, what, p.limits);
        let instance = self
            .linker
            .instantiate(&mut p.store, &p.component)
            .map_err(|e| fail(e, &p, "instantiation"))?;
        let export = sheet_templates_bindings::SheetTemplatesExport::new(&mut p.store, &instance)
            .map_err(|e| fail(e, &p, "instantiation"))?;
        p.limits.start(&mut p.store);
        let given = export
            .ohl_plugin_sheet_templates()
            .call_sheet_templates(&mut p.store)
            .map_err(|e| classify(e, &p.manifest, "sheet-templates", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        out.extend(given.into_iter().map(|t| {
            TemplatePreset {
                name: t.name,
                description: t.description,
                template: t.template,
                images: t
                    .images
                    .into_iter()
                    .map(|i| (i.name, i.media_type, i.bytes))
                    .collect(),
                dir: None,
            }
        }));
        Ok(out)
    }

    /// The colours the plugin in `dir` suggests for `groups` (one each, in
    /// order; `None`: no suggestion), from its `wire-colours` export. A
    /// plugin built without it gives none (`Ok` of all `None`); its own
    /// error comes back as an `Err` naming it, as does a list of another
    /// length or a colour that is not `#rrggbb`.
    pub fn wire_colours(
        &self,
        dir: &Path,
        groups: &[WireGroup],
    ) -> Result<Vec<Option<String>>, PluginError> {
        // Code: only a WebAssembly plugin whose entry is there.
        let manifest = Manifest::load(dir)?;
        if manifest.plugin.tier != Tier::Wasm || !manifest.entry_path().is_file() {
            return Ok(vec![None; groups.len()]);
        }
        let mut p = self.prepare(dir, None)?;
        if p.component
            .get_export_index(None, WIRE_COLOURS_EXPORT)
            .is_none()
        {
            return Ok(vec![None; groups.len()]);
        }
        let name = p.manifest.plugin.name.clone();
        let fail = |e, p: &Prepared, what| classify(e, &p.manifest, what, p.limits);
        let instance = self
            .linker
            .instantiate(&mut p.store, &p.component)
            .map_err(|e| fail(e, &p, "instantiation"))?;
        let export = wire_colours_bindings::WireColoursExport::new(&mut p.store, &instance)
            .map_err(|e| fail(e, &p, "instantiation"))?;
        p.limits.start(&mut p.store);
        let given = export
            .ohl_plugin_wire_colours()
            .call_wire_colours(&mut p.store, groups)
            .map_err(|e| classify(e, &p.manifest, "wire-colours", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        if given.len() != groups.len() {
            return Err(PluginError::Runtime(format!(
                "plugin {name}: {} wire colours for {} groups",
                given.len(),
                groups.len()
            )));
        }
        for c in given.iter().flatten() {
            let ok =
                c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit());
            if !ok {
                return Err(PluginError::Runtime(format!(
                    "plugin {name}: wire colour \"{c}\" is not #rrggbb"
                )));
            }
        }
        Ok(given)
    }

    /// The weather the check plugin in `dir` suggests for its check
    /// `check`, from its `check-weather` export (none without the export
    /// or without a suggestion; a hint that is not finite is refused).
    pub fn check_weather(
        &self,
        dir: &Path,
        check: &str,
    ) -> Result<Option<WeatherHint>, PluginError> {
        let manifest = Manifest::load(dir)?;
        if manifest.plugin.tier != Tier::Wasm || !manifest.entry_path().is_file() {
            return Ok(None);
        }
        let mut p = self.prepare(dir, None)?;
        if p.component
            .get_export_index(None, CHECK_WEATHER_EXPORT)
            .is_none()
        {
            return Ok(None);
        }
        let name = p.manifest.plugin.name.clone();
        let fail = |e, p: &Prepared, what| classify(e, &p.manifest, what, p.limits);
        let instance = self
            .linker
            .instantiate(&mut p.store, &p.component)
            .map_err(|e| fail(e, &p, "instantiation"))?;
        let export = check_weather_bindings::CheckWeatherExport::new(&mut p.store, &instance)
            .map_err(|e| fail(e, &p, "instantiation"))?;
        p.limits.start(&mut p.store);
        let hint = export
            .ohl_plugin_check_weather()
            .call_check_weather(&mut p.store, check)
            .map_err(|e| classify(e, &p.manifest, "check-weather", p.limits))?;
        if let Some(h) = &hint
            && !(h.temperature_c.is_finite() && h.wind_pa.is_finite() && h.wind_pa >= 0.0)
        {
            return Err(PluginError::Runtime(format!(
                "plugin {name}: a check weather that is not a number"
            )));
        }
        Ok(hint)
    }

    /// The styles the plugin in `dir` suggests for `systems` (one each, in
    /// order), from its `system-styles` export. A plugin built without it
    /// gives none (`Ok` of empty styles); its own error comes back as an
    /// `Err` naming it, as does a list of another length, a colour that is
    /// not `#rrggbb`, a line code of other than dots and dashes, or a
    /// phase angle that is not finite.
    pub fn system_styles(
        &self,
        dir: &Path,
        systems: &[SystemInfo],
    ) -> Result<Vec<SystemStyle>, PluginError> {
        let none = || {
            systems
                .iter()
                .map(|_| SystemStyle {
                    color: None,
                    phases: Vec::new(),
                })
                .collect()
        };
        let manifest = Manifest::load(dir)?;
        if manifest.plugin.tier != Tier::Wasm || !manifest.entry_path().is_file() {
            return Ok(none());
        }
        let mut p = self.prepare(dir, None)?;
        if p.component
            .get_export_index(None, SYSTEM_STYLES_EXPORT)
            .is_none()
        {
            return Ok(none());
        }
        let name = p.manifest.plugin.name.clone();
        let fail = |e, p: &Prepared, what| classify(e, &p.manifest, what, p.limits);
        let instance = self
            .linker
            .instantiate(&mut p.store, &p.component)
            .map_err(|e| fail(e, &p, "instantiation"))?;
        let export = system_styles_bindings::SystemStylesExport::new(&mut p.store, &instance)
            .map_err(|e| fail(e, &p, "instantiation"))?;
        p.limits.start(&mut p.store);
        let given = export
            .ohl_plugin_system_styles()
            .call_system_styles(&mut p.store, systems)
            .map_err(|e| classify(e, &p.manifest, "system-styles", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        let bad = |m: String| PluginError::Runtime(format!("plugin {name}: {m}"));
        if given.len() != systems.len() {
            return Err(bad(format!(
                "{} system styles for {} systems",
                given.len(),
                systems.len()
            )));
        }
        for s in &given {
            if let Some(c) = &s.color {
                let ok = c.len() == 7
                    && c.starts_with('#')
                    && c[1..].chars().all(|x| x.is_ascii_hexdigit());
                if !ok {
                    return Err(bad(format!("system colour \"{c}\" is not #rrggbb")));
                }
            }
            for p in &s.phases {
                if let Some(code) = &p.code
                    && !(!code.is_empty() && code.chars().all(|c| c == '.' || c == '-'))
                {
                    return Err(bad(format!("line code \"{code}\": dots and dashes only")));
                }
                if p.angle_deg.is_some_and(|a| !a.is_finite()) {
                    return Err(bad("a phase angle that is not a number".into()));
                }
            }
        }
        Ok(given)
    }

    /// The member-capacity export of the plugin in `dir`, instantiated
    /// (none: not a WebAssembly plugin, or built without it).
    fn member_capacity_export(
        &self,
        dir: &Path,
    ) -> Result<Option<(Prepared, member_capacity_bindings::MemberCapacityExport)>, PluginError>
    {
        let manifest = Manifest::load(dir)?;
        if manifest.plugin.tier != Tier::Wasm || !manifest.entry_path().is_file() {
            return Ok(None);
        }
        let mut p = self.prepare(dir, None)?;
        if p.component
            .get_export_index(None, MEMBER_CAPACITY_EXPORT)
            .is_none()
        {
            return Ok(None);
        }
        let fail = |e, p: &Prepared, what| classify(e, &p.manifest, what, p.limits);
        let instance = self
            .linker
            .instantiate(&mut p.store, &p.component)
            .map_err(|e| fail(e, &p, "instantiation"))?;
        let export = member_capacity_bindings::MemberCapacityExport::new(&mut p.store, &instance)
            .map_err(|e| fail(e, &p, "instantiation"))?;
        Ok(Some((p, export)))
    }

    /// The member-check export of the plugin in `dir`, instantiated
    /// (none: not a WebAssembly plugin, not built, or built without it).
    fn member_check_export(
        &self,
        dir: &Path,
    ) -> Result<Option<(Prepared, member_check_bindings::MemberCheckExport)>, PluginError> {
        let manifest = Manifest::load(dir)?;
        if manifest.plugin.tier != Tier::Wasm || !manifest.entry_path().is_file() {
            return Ok(None);
        }
        let mut p = self.prepare(dir, None)?;
        if p.component
            .get_export_index(None, MEMBER_CHECK_EXPORT)
            .is_none()
        {
            return Ok(None);
        }
        let fail = |e, p: &Prepared, what| classify(e, &p.manifest, what, p.limits);
        let instance = self
            .linker
            .instantiate(&mut p.store, &p.component)
            .map_err(|e| fail(e, &p, "instantiation"))?;
        let export = member_check_bindings::MemberCheckExport::new(&mut p.store, &instance)
            .map_err(|e| fail(e, &p, "instantiation"))?;
        Ok(Some((p, export)))
    }

    /// The member-check methods of the plugin in `dir`, from its
    /// `member-check` export (none: built without it).
    pub fn member_check_methods(
        &self,
        dir: &Path,
    ) -> Result<Vec<member_check::MethodInfo>, PluginError> {
        let Some((mut p, export)) = self.member_check_export(dir)? else {
            return Ok(Vec::new());
        };
        p.limits.start(&mut p.store);
        export
            .ohl_plugin_member_check()
            .call_methods(&mut p.store)
            .map_err(|e| classify(e, &p.manifest, "member-check", p.limits))
    }

    /// The members of `input` checked by method `method` of the plugin in
    /// `dir`, every member and load case in this one call. What comes
    /// back is what the plugin gave, by member id: a member of `input`
    /// without a result, or a load case without a usage, is for the
    /// caller to report as not checked, never as passing. Errors, each
    /// naming the plugin: no such export, the plugin's own error, a
    /// result for a member or a load case that was not sent or sent
    /// twice, a usage that is not a number or negative, a capacity that
    /// is not a positive number.
    pub fn check_members(
        &self,
        dir: &Path,
        method: &str,
        input: &member_check::CheckInput,
    ) -> Result<Vec<member_check::MemberResult>, PluginError> {
        let Some((mut p, export)) = self.member_check_export(dir)? else {
            return Err(PluginError::Runtime(format!(
                "plugin in {}: no member-check export",
                dir.display()
            )));
        };
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .ohl_plugin_member_check()
            .call_check_members(&mut p.store, method, input)
            .map_err(|e| classify(e, &p.manifest, "member-check", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        let bad = |m: String| PluginError::Runtime(format!("plugin {name}: {m}"));
        let sent: std::collections::HashSet<&str> =
            input.members.iter().map(|m| m.id.as_str()).collect();
        let mut seen = std::collections::HashSet::new();
        for r in &given {
            if !sent.contains(r.id.as_str()) {
                return Err(bad(format!(
                    "a result for member {}, which was not sent",
                    r.id
                )));
            }
            if !seen.insert(r.id.as_str()) {
                return Err(bad(format!("two results for member {}", r.id)));
            }
            let mut cases = std::collections::HashSet::new();
            for u in &r.usages {
                if u.load_case as usize >= input.cases.len() || !cases.insert(u.load_case) {
                    return Err(bad(format!(
                        "member {}: a usage for load case {} (not sent, or given twice)",
                        r.id, u.load_case
                    )));
                }
                if !(u.usage.is_finite() && u.usage >= 0.0) {
                    return Err(bad(format!(
                        "member {}: a usage that is not a number or is negative",
                        r.id
                    )));
                }
            }
            if r.capacities
                .iter()
                .any(|c| !(c.value.is_finite() && c.value > 0.0))
            {
                return Err(bad(format!(
                    "member {}: a capacity that is not a positive number",
                    r.id
                )));
            }
        }
        Ok(given)
    }

    /// The plugin in `dir` prepared and instantiated when it has the
    /// optional export `export` (none: not a WebAssembly plugin, not
    /// built, or built without it).
    fn optional_export(
        &self,
        dir: &Path,
        export: &str,
    ) -> Result<Option<(Prepared, wasmtime::component::Instance)>, PluginError> {
        let manifest = Manifest::load(dir)?;
        if manifest.plugin.tier != Tier::Wasm || !manifest.entry_path().is_file() {
            return Ok(None);
        }
        let mut p = self.prepare(dir, None)?;
        if p.component.get_export_index(None, export).is_none() {
            return Ok(None);
        }
        let instance = self
            .linker
            .instantiate(&mut p.store, &p.component)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        Ok(Some((p, instance)))
    }

    /// The joint parts of `input` checked by method `method` of the
    /// plugin in `dir` (its `joint-check` export), every part and load
    /// case in this one call. None: the plugin has no such export — for
    /// the caller to report every part as not checked, never as passing.
    /// Errors, each naming the plugin: its own error, a result for a part
    /// or a load case that was not sent or sent twice, a usage that is
    /// not a number or negative.
    pub fn check_joints(
        &self,
        dir: &Path,
        method: &str,
        input: &joint_check::JointInput,
    ) -> Result<Option<Vec<joint_check::PartResult>>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, JOINT_CHECK_EXPORT)? else {
            return Ok(None);
        };
        let export = joint_check_bindings::JointCheckExport::new(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .ohl_plugin_joint_check()
            .call_check_joints(&mut p.store, method, input)
            .map_err(|e| classify(e, &p.manifest, "joint-check", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        check_part_results(
            &name,
            input.parts.iter().map(|x| x.id),
            input.cases.len(),
            given.iter().map(|r| {
                (
                    r.id,
                    r.usages.iter().map(|u| (u.load_case, u.usage)).collect(),
                )
            }),
        )?;
        Ok(Some(given))
    }

    /// The joint parts of `input` checked by method `method` of the
    /// plugin in `dir` through its `joint-check-full` export, with the
    /// parameters `input` carries (2026-11-18), every part and load case
    /// in this one call. None: the plugin has no such export (the caller
    /// then calls `joint-check`'s [`WasmHost::check_joints`]). Errors as
    /// [`WasmHost::check_joints`]'s.
    pub fn check_joints_full(
        &self,
        dir: &Path,
        method: &str,
        input: &joint_check_full::JointInput,
    ) -> Result<Option<Vec<joint_check_full::PartResult>>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, JOINT_CHECK_FULL_EXPORT)? else {
            return Ok(None);
        };
        let export = joint_check_full_bindings::JointCheckFullExport::new(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .ohl_plugin_joint_check_full()
            .call_check_joints_full(&mut p.store, method, input)
            .map_err(|e| classify(e, &p.manifest, "joint-check-full", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        check_part_results(
            &name,
            input.parts.iter().map(|x| x.id),
            input.cases.len(),
            given.iter().map(|r| {
                (
                    r.id,
                    r.usages.iter().map(|u| (u.load_case, u.usage)).collect(),
                )
            }),
        )?;
        Ok(Some(given))
    }

    /// The joint parts of `input` checked by method `method` of the
    /// plugin in `dir` through its `joint-check-moments` export (with
    /// every force on a part, 2026-11-18), every part and load case in
    /// this one call. None: the plugin has no such export (the caller then
    /// calls [`WasmHost::check_joints_full`]). Errors as
    /// [`WasmHost::check_joints`]'s.
    pub fn check_joints_moments(
        &self,
        dir: &Path,
        method: &str,
        input: &joint_check_moments::JointInput,
    ) -> Result<Option<Vec<joint_check_moments::PartResult>>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, JOINT_CHECK_MOMENTS_EXPORT)? else {
            return Ok(None);
        };
        let export =
            joint_check_moments_bindings::JointCheckMomentsExport::new(&mut p.store, &instance)
                .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .ohl_plugin_joint_check_moments()
            .call_check_joints_moments(&mut p.store, method, input)
            .map_err(|e| classify(e, &p.manifest, "joint-check-moments", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        check_part_results(
            &name,
            input.parts.iter().map(|x| x.id),
            input.cases.len(),
            given.iter().map(|r| {
                (
                    r.id,
                    r.usages.iter().map(|u| (u.load_case, u.usage)).collect(),
                )
            }),
        )?;
        Ok(Some(given))
    }

    /// The joint bolt groups of `input` checked by method `method` of the
    /// plugin in `dir` through its `joint-check-groups` export (2026-11-19,
    /// stage 4.5 of the joint details), every group and load case in this
    /// one call. None: the plugin has no such export (the caller reports
    /// every group as not checked, never as passing). Errors as
    /// [`WasmHost::check_joints`]'s.
    pub fn check_joint_groups(
        &self,
        dir: &Path,
        method: &str,
        input: &joint_check_groups::GroupInput,
    ) -> Result<Option<Vec<joint_check_groups::GroupResult>>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, JOINT_CHECK_GROUPS_EXPORT)? else {
            return Ok(None);
        };
        let export = joint_check_groups_guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .call_check_joint_groups(&mut p.store, method, input)
            .map_err(|e| classify(e, &p.manifest, "joint-check-groups", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        check_part_results(
            &name,
            input.groups.iter().map(|x| x.id),
            input.cases.len(),
            given.iter().map(|r| {
                (
                    r.id,
                    r.usages.iter().map(|u| (u.load_case, u.usage)).collect(),
                )
            }),
        )?;
        Ok(Some(given))
    }

    /// The joint bolt groups of `input` with their bolts in tension
    /// (`tension`) checked by method `method` of the plugin in `dir`
    /// through its `joint-check-groups-tension` export (2026-11-19), every
    /// group and load case in this one call. None: the plugin has no such
    /// export (the caller then calls [`WasmHost::check_joint_groups`] and
    /// says the bolts in tension are not checked). Errors as
    /// [`WasmHost::check_joints`]'s.
    pub fn check_joint_groups_tension(
        &self,
        dir: &Path,
        method: &str,
        input: &joint_check_groups::GroupInput,
        tension: &[joint_check_groups_tension::GroupTension],
    ) -> Result<Option<Vec<joint_check_groups::GroupResult>>, PluginError> {
        let Some((mut p, instance)) =
            self.optional_export(dir, JOINT_CHECK_GROUPS_TENSION_EXPORT)?
        else {
            return Ok(None);
        };
        let export = joint_check_groups_tension_guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .call_check_joint_groups_tension(&mut p.store, method, input, tension)
            .map_err(|e| classify(e, &p.manifest, "joint-check-groups-tension", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        check_part_results(
            &name,
            input.groups.iter().map(|x| x.id),
            input.cases.len(),
            given.iter().map(|r| {
                (
                    r.id,
                    r.usages.iter().map(|u| (u.load_case, u.usage)).collect(),
                )
            }),
        )?;
        Ok(Some(given))
    }

    /// The joint bolt groups of `input` with their bolts in tension and the
    /// plates they bend (`tension`) checked by method `method` of the
    /// plugin in `dir` through its `joint-check-groups-prying` export
    /// (2026-11-19), every group and load case in this one call. None: the
    /// plugin has no such export (the caller then calls
    /// [`WasmHost::check_joint_groups_tension`] and says the plates'
    /// prying is not worked out). Errors as [`WasmHost::check_joints`]'s.
    pub fn check_joint_groups_prying(
        &self,
        dir: &Path,
        method: &str,
        input: &joint_check_groups::GroupInput,
        tension: &[joint_check_groups_prying::GroupPrying],
    ) -> Result<Option<Vec<joint_check_groups::GroupResult>>, PluginError> {
        let Some((mut p, instance)) =
            self.optional_export(dir, JOINT_CHECK_GROUPS_PRYING_EXPORT)?
        else {
            return Ok(None);
        };
        let export = joint_check_groups_prying_guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .call_check_joint_groups_prying(&mut p.store, method, input, tension)
            .map_err(|e| classify(e, &p.manifest, "joint-check-groups-prying", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        check_part_results(
            &name,
            input.groups.iter().map(|x| x.id),
            input.cases.len(),
            given.iter().map(|r| {
                (
                    r.id,
                    r.usages.iter().map(|u| (u.load_case, u.usage)).collect(),
                )
            }),
        )?;
        Ok(Some(given))
    }

    /// The joint bolt groups of `input` as
    /// [`WasmHost::check_joint_groups_prying`] checks them, each bolt with
    /// the packings in its grip (`packings`), through the plugin's
    /// `joint-check-groups-packing` export (2026-11-27, roadmap O49 stage
    /// 1c). None: the plugin has no such export (the caller then calls
    /// [`WasmHost::check_joint_groups_prying`] and says, on each group with
    /// a packing, that the packings were not sent). Errors as
    /// [`WasmHost::check_joints`]'s.
    pub fn check_joint_groups_packing(
        &self,
        dir: &Path,
        method: &str,
        input: &joint_check_groups::GroupInput,
        tension: &[joint_check_groups_prying::GroupPrying],
        packings: &[joint_check_groups_packing::GroupPacking],
    ) -> Result<Option<Vec<joint_check_groups::GroupResult>>, PluginError> {
        let Some((mut p, instance)) =
            self.optional_export(dir, JOINT_CHECK_GROUPS_PACKING_EXPORT)?
        else {
            return Ok(None);
        };
        let export = joint_check_groups_packing_guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .call_check_joint_groups_packing(&mut p.store, method, input, tension, packings)
            .map_err(|e| classify(e, &p.manifest, "joint-check-groups-packing", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        check_part_results(
            &name,
            input.groups.iter().map(|x| x.id),
            input.cases.len(),
            given.iter().map(|r| {
                (
                    r.id,
                    r.usages.iter().map(|u| (u.load_case, u.usage)).collect(),
                )
            }),
        )?;
        Ok(Some(given))
    }

    /// The bends of `input` as [`WasmHost::check_bends`] checks them, with
    /// the lap's eccentricity of each (`eccentric`: per bend and load case
    /// the part of its moment about the bend line that is the eccentricity
    /// of the angles bolted by one leg), through the plugin's
    /// `joint-check-bends-eccentric` export (2026-11-29, roadmap O44 L34,
    /// decision 21). None: the plugin has no such export (the caller then
    /// calls [`WasmHost::check_bends`]: the whole moment on the bend, as
    /// before). Errors as [`WasmHost::check_joints`]'s.
    pub fn check_bends_eccentric(
        &self,
        dir: &Path,
        method: &str,
        input: &joint_check_bends::BendInput,
        eccentric: &[joint_check_bends_eccentric::BendEccentric],
    ) -> Result<Option<Vec<joint_check_groups::GroupResult>>, PluginError> {
        let Some((mut p, instance)) =
            self.optional_export(dir, JOINT_CHECK_BENDS_ECCENTRIC_EXPORT)?
        else {
            return Ok(None);
        };
        let export = joint_check_bends_eccentric_guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .call_check_bends_eccentric(&mut p.store, method, input, eccentric)
            .map_err(|e| classify(e, &p.manifest, "joint-check-bends-eccentric", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        check_part_results(
            &name,
            input.bends.iter().map(|x| x.id),
            input.cases.len(),
            given.iter().map(|r| {
                (
                    r.id,
                    r.usages.iter().map(|u| (u.load_case, u.usage)).collect(),
                )
            }),
        )?;
        Ok(Some(given))
    }

    /// The bends of `input` checked by method `method` of the plugin in
    /// `dir` through its `joint-check-bends` export (2026-11-19), every bend
    /// and load case in this one call. None: the plugin has no such export
    /// (the caller says the bends' own bending is not checked, NOT ON THE
    /// SAFE SIDE). Errors as [`WasmHost::check_joints`]'s.
    pub fn check_bends(
        &self,
        dir: &Path,
        method: &str,
        input: &joint_check_bends::BendInput,
    ) -> Result<Option<Vec<joint_check_groups::GroupResult>>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, JOINT_CHECK_BENDS_EXPORT)? else {
            return Ok(None);
        };
        let export = joint_check_bends_guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .call_check_bends(&mut p.store, method, input)
            .map_err(|e| classify(e, &p.manifest, "joint-check-bends", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        check_part_results(
            &name,
            input.bends.iter().map(|x| x.id),
            input.cases.len(),
            given.iter().map(|r| {
                (
                    r.id,
                    r.usages.iter().map(|u| (u.load_case, u.usage)).collect(),
                )
            }),
        )?;
        Ok(Some(given))
    }

    /// The welds of `input` checked by method `method` of the plugin in
    /// `dir` through its `joint-check-welds` export (2026-11-25, roadmap O44
    /// J7b), every weld and load case in this one call. None: the plugin has
    /// no such export (the caller checks its welds through
    /// `joint-check-moments` as before and says where their sides were not
    /// sent). Errors as [`WasmHost::check_joints`]'s.
    pub fn check_welds(
        &self,
        dir: &Path,
        method: &str,
        input: &joint_check_welds::WeldInput,
    ) -> Result<Option<Vec<joint_check_groups::GroupResult>>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, JOINT_CHECK_WELDS_EXPORT)? else {
            return Ok(None);
        };
        let export = joint_check_welds_guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .call_check_welds(&mut p.store, method, input)
            .map_err(|e| classify(e, &p.manifest, "joint-check-welds", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        check_part_results(
            &name,
            input.welds.iter().map(|x| x.id),
            input.cases.len(),
            given.iter().map(|r| {
                (
                    r.id,
                    r.usages.iter().map(|u| (u.load_case, u.usage)).collect(),
                )
            }),
        )?;
        Ok(Some(given))
    }

    /// Whether the plugin in `dir` has the `member-check-full` export.
    pub fn has_member_check_full(&self, dir: &Path) -> Result<bool, PluginError> {
        let manifest = Manifest::load(dir)?;
        if manifest.plugin.tier != Tier::Wasm || !manifest.entry_path().is_file() {
            return Ok(false);
        }
        let p = self.prepare(dir, None)?;
        Ok(p.component
            .get_export_index(None, MEMBER_CHECK_FULL_EXPORT)
            .is_some())
    }

    /// The parameter template of method `method` of the plugin in `dir`
    /// (its `member-check-full` export). None: the plugin has no such
    /// export; `Some(None)`: the method takes no parameters.
    pub fn member_check_parameters_template(
        &self,
        dir: &Path,
        method: &str,
    ) -> Result<Option<Option<String>>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, MEMBER_CHECK_FULL_EXPORT)? else {
            return Ok(None);
        };
        let export = member_check_full_guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        p.limits.start(&mut p.store);
        export
            .call_parameters_template(&mut p.store, method)
            .map(Some)
            .map_err(|e| classify(e, &p.manifest, "member-check-full", p.limits))
    }

    /// The members of `input` checked by method `method` of the plugin in
    /// `dir` through its `member-check-full` export, every member and load
    /// case in this one call. None: the plugin has no such export (the
    /// caller then calls `member-check`'s [`WasmHost::check_members`]).
    /// What comes back is what the plugin gave, by member id: a member of
    /// `input` without a result, or a load case without one, is for the
    /// caller to report as not checked, never as passing; a usage may be
    /// empty (no capacity), infinite or not a number (failing). Errors,
    /// each naming the plugin: its own error, a result for a member or a
    /// load case that was not sent or sent twice, a negative usage, a
    /// capacity that is not a positive number.
    pub fn check_members_full(
        &self,
        dir: &Path,
        method: &str,
        input: &member_check_full::FullInput,
    ) -> Result<Option<member_check_full::FullOutput>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, MEMBER_CHECK_FULL_EXPORT)? else {
            return Ok(None);
        };
        let export = member_check_full_guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .call_check_members_full(&mut p.store, method, input)
            .map_err(|e| classify(e, &p.manifest, "member-check-full", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        check_full_output(&name, input, &given)?;
        Ok(Some(given))
    }

    /// Whether the plugin in `dir` has the `member-check-bracing` export.
    pub fn has_member_check_bracing(&self, dir: &Path) -> Result<bool, PluginError> {
        let manifest = Manifest::load(dir)?;
        if manifest.plugin.tier != Tier::Wasm || !manifest.entry_path().is_file() {
            return Ok(false);
        }
        let p = self.prepare(dir, None)?;
        Ok(p.component
            .get_export_index(None, MEMBER_CHECK_BRACING_EXPORT)
            .is_some())
    }

    /// The members of `input` checked as [`WasmHost::check_members_full`]
    /// does, with what braces them (`bracing`), through the plugin's
    /// `member-check-bracing` export (2026-11-19). None: the plugin has no
    /// such export (the caller then calls [`WasmHost::check_members_full`]).
    /// The results and errors as [`WasmHost::check_members_full`]'s.
    pub fn check_members_bracing(
        &self,
        dir: &Path,
        method: &str,
        input: &member_check_full::FullInput,
        bracing: &[member_check_bracing::MemberBracing],
    ) -> Result<Option<member_check_full::FullOutput>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, MEMBER_CHECK_BRACING_EXPORT)?
        else {
            return Ok(None);
        };
        let export = member_check_bracing_guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .call_check_members_bracing(&mut p.store, method, input, bracing)
            .map_err(|e| classify(e, &p.manifest, "member-check-bracing", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        check_full_output(&name, input, &given)?;
        Ok(Some(given))
    }

    /// The members of `input` checked as [`WasmHost::check_members_bracing`]
    /// does, with the default bolt of each member whose data gives no bolts
    /// (`defaults`), through the plugin's `member-check-default-bolts`
    /// export (2026-11-26). None: the plugin has no such export (the caller
    /// then calls [`WasmHost::check_members_bracing`], the plugin keeping
    /// its own default). The results and errors as
    /// [`WasmHost::check_members_full`]'s.
    pub fn check_members_default_bolts(
        &self,
        dir: &Path,
        method: &str,
        input: &member_check_full::FullInput,
        bracing: &[member_check_bracing::MemberBracing],
        defaults: &[member_check_default_bolts::DefaultBolt],
    ) -> Result<Option<member_check_full::FullOutput>, PluginError> {
        let Some((mut p, instance)) =
            self.optional_export(dir, MEMBER_CHECK_DEFAULT_BOLTS_EXPORT)?
        else {
            return Ok(None);
        };
        let export = member_check_default_bolts_guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .call_check_members_default_bolts(&mut p.store, method, input, bracing, defaults)
            .map_err(|e| classify(e, &p.manifest, "member-check-default-bolts", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        check_full_output(&name, input, &given)?;
        Ok(Some(given))
    }

    /// Whether the plugin in `dir` has the `member-check-whole-lengths`
    /// export.
    pub fn has_member_check_whole_lengths(&self, dir: &Path) -> Result<bool, PluginError> {
        let manifest = Manifest::load(dir)?;
        if manifest.plugin.tier != Tier::Wasm || !manifest.entry_path().is_file() {
            return Ok(false);
        }
        let p = self.prepare(dir, None)?;
        Ok(p.component
            .get_export_index(None, MEMBER_CHECK_WHOLE_LENGTHS_EXPORT)
            .is_some())
    }

    /// The members of `input` checked as
    /// [`WasmHost::check_members_default_bolts`] does, with the members cut
    /// at an attachment point (`whole`: their ids, whose `lk` is the whole
    /// member's length and not one given), through the plugin's
    /// `member-check-whole-lengths` export (2026-12-25). None: the plugin
    /// has no such export (the caller then calls
    /// [`WasmHost::check_members_default_bolts`]; their `lk` reads as
    /// given). The results and errors as [`WasmHost::check_members_full`]'s.
    pub fn check_members_whole_lengths(
        &self,
        dir: &Path,
        method: &str,
        input: &member_check_full::FullInput,
        bracing: &[member_check_bracing::MemberBracing],
        defaults: &[member_check_default_bolts::DefaultBolt],
        whole: &[String],
    ) -> Result<Option<member_check_full::FullOutput>, PluginError> {
        let Some((mut p, instance)) =
            self.optional_export(dir, MEMBER_CHECK_WHOLE_LENGTHS_EXPORT)?
        else {
            return Ok(None);
        };
        let export = member_check_whole_lengths_guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .call_check_members_whole_lengths(&mut p.store, method, input, bracing, defaults, whole)
            .map_err(|e| classify(e, &p.manifest, "member-check-whole-lengths", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        check_full_output(&name, input, &given)?;
        Ok(Some(given))
    }

    /// The limits as [`WasmHost::member_limits`], with the members cut at
    /// an attachment point (`whole`, as
    /// [`WasmHost::check_members_whole_lengths`]). None: the plugin has no
    /// `member-check-whole-lengths` export.
    pub fn member_limits_whole_lengths(
        &self,
        dir: &Path,
        method: &str,
        input: &member_check_full::FullInput,
        bracing: &[member_check_bracing::MemberBracing],
        whole: &[String],
    ) -> Result<Option<Vec<member_limits::MemberLimit>>, PluginError> {
        let Some((mut p, instance)) =
            self.optional_export(dir, MEMBER_CHECK_WHOLE_LENGTHS_EXPORT)?
        else {
            return Ok(None);
        };
        let export = member_check_whole_lengths_guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .call_member_limits_whole_lengths(&mut p.store, method, input, bracing, whole)
            .map_err(|e| classify(e, &p.manifest, "member-check-whole-lengths", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        check_limits_output(&name, input, &given)?;
        Ok(Some(given))
    }

    /// The limits the code of method `method` puts on the members of
    /// `input` (no load case in it), with what braces them (`bracing`),
    /// through the plugin's `member-limits` export (2026-11-26, O49). None:
    /// the plugin has no such export (no limits known, said by the
    /// caller). Errors name the plugin: its own error, a limit for a
    /// member not sent, a value or bound that is not a number.
    pub fn member_limits(
        &self,
        dir: &Path,
        method: &str,
        input: &member_check_full::FullInput,
        bracing: &[member_check_bracing::MemberBracing],
    ) -> Result<Option<Vec<member_limits::MemberLimit>>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, MEMBER_LIMITS_EXPORT)? else {
            return Ok(None);
        };
        let export = member_limits_guest(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .call_member_limits(&mut p.store, method, input, bracing)
            .map_err(|e| classify(e, &p.manifest, "member-limits", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        check_limits_output(&name, input, &given)?;
        Ok(Some(given))
    }

    /// The minimum bolt distances by method `method` of the plugin in
    /// `dir` (its `bolt-distances` export). None: the plugin has no such
    /// export; `Some(None)`: the method gives none for this bolt. Errors
    /// name the plugin: its own error, a distance that is not a positive
    /// number, clauses that are not three.
    pub fn minimum_distances(
        &self,
        dir: &Path,
        method: &str,
        input: &bolt_distances::DistanceInput,
    ) -> Result<Option<Option<bolt_distances::Distances>>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, BOLT_DISTANCES_EXPORT)? else {
            return Ok(None);
        };
        let export = bolt_distances_bindings::BoltDistancesExport::new(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .ohl_plugin_bolt_distances()
            .call_minimum_distances(&mut p.store, method, *input)
            .map_err(|e| classify(e, &p.manifest, "bolt-distances", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        if let Some(d) = &given {
            let positive = |x: f64| x.is_finite() && x > 0.0;
            if !(positive(d.end) && positive(d.spacing) && positive(d.edge))
                || d.hole.is_some_and(|h| !positive(h))
            {
                return Err(PluginError::Runtime(format!(
                    "plugin {name}: a minimum distance that is not a positive number"
                )));
            }
            if d.clauses.len() != 3 {
                return Err(PluginError::Runtime(format!(
                    "plugin {name}: the clauses of the minimum distances are not three (end, \
                     spacing, edge)"
                )));
            }
        }
        Ok(Some(given))
    }

    /// The minimum bolt distances by method `method` of the plugin in
    /// `dir` with the end's bolts and the parameter file (its
    /// `bolt-distances-full` export; 2026-11-18, third round). None: the
    /// plugin has no such export; `Some(None)`: the method gives none for
    /// this bolt. Errors as [`Self::minimum_distances`]'s, and a force per
    /// bolt that is not a positive number.
    pub fn minimum_distances_full(
        &self,
        dir: &Path,
        method: &str,
        input: &bolt_distances_full::DistanceInput,
    ) -> Result<Option<Option<bolt_distances_full::Distances>>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, BOLT_DISTANCES_FULL_EXPORT)? else {
            return Ok(None);
        };
        let export =
            bolt_distances_full_bindings::BoltDistancesFullExport::new(&mut p.store, &instance)
                .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .ohl_plugin_bolt_distances_full()
            .call_minimum_distances_full(&mut p.store, method, input)
            .map_err(|e| classify(e, &p.manifest, "bolt-distances-full", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        if let Some(d) = &given {
            let positive = |x: f64| x.is_finite() && x > 0.0;
            if !(positive(d.end) && positive(d.spacing) && positive(d.edge))
                || d.hole.is_some_and(|h| !positive(h))
                || d.bolt_force.is_some_and(|f| !positive(f))
            {
                return Err(PluginError::Runtime(format!(
                    "plugin {name}: a minimum distance or a force per bolt that is not a \
                     positive number"
                )));
            }
            if d.clauses.len() != 3 {
                return Err(PluginError::Runtime(format!(
                    "plugin {name}: the clauses of the minimum distances are not three (end, \
                     spacing, edge)"
                )));
            }
        }
        Ok(Some(given))
    }

    /// The detailing practice of method `method` of the plugin in `dir`
    /// (its `layout-practice` export; 2026-11-25, O44 L24), with the
    /// structure's parameter file `parameters` ("" none). None: the plugin
    /// has no such export; `Some(None)`: the method gives none. The text is
    /// not read here (the structure application reads and checks it);
    /// errors name the plugin: its own error, an empty text, a text longer
    /// than [`LAYOUT_PRACTICE_MAX`].
    pub fn layout_practice(
        &self,
        dir: &Path,
        method: &str,
        parameters: &str,
    ) -> Result<Option<Option<String>>, PluginError> {
        let Some((mut p, instance)) = self.optional_export(dir, LAYOUT_PRACTICE_EXPORT)? else {
            return Ok(None);
        };
        let export = layout_practice_bindings::LayoutPracticeExport::new(&mut p.store, &instance)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .ohl_plugin_layout_practice()
            .call_layout_practice(&mut p.store, method, parameters)
            .map_err(|e| classify(e, &p.manifest, "layout-practice", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        if let Some(t) = &given {
            if t.trim().is_empty() {
                return Err(PluginError::Runtime(format!(
                    "plugin {name}: an empty detailing practice (give none instead)"
                )));
            }
            if t.len() > LAYOUT_PRACTICE_MAX {
                return Err(PluginError::Runtime(format!(
                    "plugin {name}: a detailing practice of {} bytes, more than the {} a \
                     practice may have",
                    t.len(),
                    LAYOUT_PRACTICE_MAX
                )));
            }
        }
        Ok(Some(given))
    }

    /// The member-capacity methods of the plugin in `dir`, from its
    /// `member-capacity` export (none: built without it).
    pub fn member_capacity_methods(&self, dir: &Path) -> Result<Vec<MethodInfo>, PluginError> {
        let Some((mut p, export)) = self.member_capacity_export(dir)? else {
            return Ok(Vec::new());
        };
        p.limits.start(&mut p.store);
        export
            .ohl_plugin_member_capacity()
            .call_methods(&mut p.store)
            .map_err(|e| classify(e, &p.manifest, "member-capacity", p.limits))
    }

    /// The capacities of `members` (one each, in order) by method
    /// `method` of the plugin in `dir`, for a load case of strength factor
    /// `strength`. A plugin without the export, or without that method,
    /// is an error naming it, as are its own error, a list of another
    /// length and a capacity that is not a positive number.
    pub fn member_capacities(
        &self,
        dir: &Path,
        method: &str,
        strength: f64,
        members: &[MemberInput],
    ) -> Result<Vec<MemberResult>, PluginError> {
        let Some((mut p, export)) = self.member_capacity_export(dir)? else {
            return Err(PluginError::Runtime(format!(
                "plugin in {}: no member-capacity export",
                dir.display()
            )));
        };
        let name = p.manifest.plugin.name.clone();
        p.limits.start(&mut p.store);
        let given = export
            .ohl_plugin_member_capacity()
            .call_member_capacities(&mut p.store, method, strength, members)
            .map_err(|e| classify(e, &p.manifest, "member-capacity", p.limits))?
            .map_err(|e| PluginError::Runtime(format!("plugin {name}: {e}")))?;
        let bad = |m: String| PluginError::Runtime(format!("plugin {name}: {m}"));
        if given.len() != members.len() {
            return Err(bad(format!(
                "{} member capacities for {} members",
                given.len(),
                members.len()
            )));
        }
        for (r, m) in given.iter().zip(members) {
            for c in [r.compression, r.tension].into_iter().flatten() {
                if !(c.is_finite() && c > 0.0) {
                    return Err(bad(format!(
                        "member {}: a capacity that is not a positive number",
                        m.id
                    )));
                }
            }
        }
        Ok(given)
    }

    /// Loads the plugin in `dir` in the world of each extension point its
    /// manifest lists (`design-code`, `io`, `terrain`, `project`, `check`;
    /// none of these: the `field-preset-plugin` world when it has the
    /// `field-presets` export, else the minimal `plugin` world) and says
    /// what it describes: `ohl plugin info`.
    pub fn describe_any(&self, dir: &Path) -> Result<Description, PluginError> {
        let manifest = Manifest::load(dir)?;
        let has = |p: &str| manifest.plugin.extension_points.iter().any(|e| e == p);
        let mut worlds = Vec::new();
        let mut info: Option<PluginInfo> = None;
        let mut details = Vec::new();
        if has(DESIGN_CODE) {
            let mut code = self.load_code(dir)?;
            let c = code.describe()?;
            details.push(format!(
                "parameter template: {} lines",
                c.parameters_template.lines().count()
            ));
            let optional: Vec<&str> = [
                (code.has_structure_wind(), "structure-wind"),
                (code.has_rule_presets(), "rule-presets"),
            ]
            .into_iter()
            .filter_map(|(on, n)| on.then_some(n))
            .collect();
            if !optional.is_empty() {
                details.push(format!("optional exports: {}", optional.join(", ")));
            }
            info.get_or_insert(PluginInfo {
                name: c.name,
                version: c.version,
                description: c.description,
            });
            worlds.push("code-plugin");
        }
        if has("io") {
            let mut p = self.load_io(dir)?;
            let i = p.describe()?;
            for f in p.formats()? {
                details.push(format_line(
                    &f.id,
                    &f.description,
                    &f.extension,
                    Some(f.direction),
                ));
            }
            info.get_or_insert(i);
            worlds.push("io-plugin");
        }
        if has("terrain") {
            let mut p = self.load_terrain(dir)?;
            let i = p.describe()?;
            for f in p.formats()? {
                details.push(format_line(
                    &f.id,
                    &f.description,
                    &f.extension,
                    Some(f.direction),
                ));
            }
            info.get_or_insert(i);
            worlds.push("terrain-plugin");
        }
        if has("project") {
            let mut p = self.load_project(dir)?;
            let i = p.describe()?;
            for (id, description, extension) in p.formats()? {
                details.push(format_line(&id, &description, &extension, None));
            }
            info.get_or_insert(i);
            worlds.push("project-plugin");
        }
        if has(CHECK) {
            for c in self.load_check(dir)?.checks()? {
                details.push(format!("check {}: {}", c.id, c.title));
            }
            worlds.push("check-plugin");
        }
        if self.has_field_presets(dir)? {
            let template = self.field_parameters_template(dir)?;
            details.push(format!(
                "optional exports: field-presets (parameter template: {} lines)",
                template.lines().count()
            ));
            if worlds.is_empty()
                && let Some(i) = self.describe_field_preset_plugin(dir)?
            {
                info = Some(i);
                worlds.push("field-preset-plugin");
            }
        }
        if worlds.is_empty() {
            // A world of its plain `describe` and an interface (sheet
            // templates, wire colours, system styles, member capacities),
            // or the minimal one: its `describe` alone, whatever the world.
            info = Some(self.describe_plain(dir)?);
            let world = manifest
                .plugin
                .extension_points
                .iter()
                .find_map(|e| sdk::extension_point(e))
                .map_or("plugin", |p| p.world);
            worlds.push(world);
        }
        let info = info.unwrap_or_else(|| PluginInfo {
            name: manifest.plugin.name.clone(),
            version: manifest.plugin.version.clone(),
            description: manifest.plugin.description.clone(),
        });
        Ok(Description {
            worlds,
            info,
            details,
        })
    }
}

impl WasmHost {
    /// The plugin in `dir` described by its `describe` export, in any
    /// world that has it (`func() -> plugin-info`).
    fn describe_plain(&self, dir: &Path) -> Result<PluginInfo, PluginError> {
        let mut p = self.prepare(dir, None)?;
        let instance = self
            .linker
            .instantiate(&mut p.store, &p.component)
            .map_err(|e| classify(e, &p.manifest, "instantiation", p.limits))?;
        let describe = instance
            .get_typed_func::<(), (PluginInfo,)>(&mut p.store, "describe")
            .map_err(|e| classify(e, &p.manifest, "describe", p.limits))?;
        p.limits.start(&mut p.store);
        let (info,) = describe
            .call(&mut p.store, ())
            .map_err(|e| classify(e, &p.manifest, "describe", p.limits))?;
        Ok(info)
    }
}

/// A checked plugin, compiled, with its store ([`WasmHost::prepare`]).
struct Prepared {
    manifest: Manifest,
    component: Component,
    store: Store<HostState>,
    limits: Limits,
}

/// A loaded project plugin.
pub struct WasmProjectPlugin {
    manifest: Manifest,
    store: Store<HostState>,
    instance: project_bindings::ProjectPlugin,
    limits: Limits,
}

impl WasmProjectPlugin {
    /// The plugin's manifest.
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Calls `describe`.
    pub fn describe(&mut self) -> Result<PluginInfo, PluginError> {
        self.limits.start(&mut self.store);
        let limits = self.limits;
        let info = self
            .instance
            .call_describe(&mut self.store)
            .map_err(|e| classify(e, &self.manifest, "describe", limits))?;
        // Same WIT record, generated once per world.
        Ok(PluginInfo {
            name: info.name,
            version: info.version,
            description: info.description,
        })
    }

    /// Calls `formats` (their id, description, extension).
    pub fn formats(&mut self) -> Result<Vec<(String, String, String)>, PluginError> {
        self.limits.start(&mut self.store);
        let limits = self.limits;
        let formats = self
            .instance
            .call_formats(&mut self.store)
            .map_err(|e| classify(e, &self.manifest, "formats", limits))?;
        Ok(formats
            .into_iter()
            .map(|f| (f.id, f.description, f.extension))
            .collect())
    }

    /// Calls `import-project` (inner `Err`: the plugin's own error).
    pub fn import_project(
        &mut self,
        format: &str,
        data: &[u8],
        options: &[(String, String)],
    ) -> Result<Result<Project, String>, PluginError> {
        self.limits.start(&mut self.store);
        let limits = self.limits;
        self.instance
            .call_import_project(&mut self.store, format, data, options)
            .map_err(|e| classify(e, &self.manifest, "import-project", limits))
    }
}

/// A loaded terrain plugin.
pub struct WasmTerrainPlugin {
    manifest: Manifest,
    store: Store<HostState>,
    instance: terrain_bindings::TerrainPlugin,
    limits: Limits,
}

impl WasmTerrainPlugin {
    /// The plugin's manifest.
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn arm(&mut self) {
        self.limits.start(&mut self.store);
    }

    /// Calls `describe`.
    pub fn describe(&mut self) -> Result<PluginInfo, PluginError> {
        self.arm();
        let limits = self.limits;
        let info = self
            .instance
            .call_describe(&mut self.store)
            .map_err(|e| classify(e, &self.manifest, "describe", limits))?;
        // Same WIT record, generated once per world.
        Ok(PluginInfo {
            name: info.name,
            version: info.version,
            description: info.description,
        })
    }

    /// Calls `formats`.
    pub fn formats(&mut self) -> Result<Vec<Format>, PluginError> {
        self.arm();
        let limits = self.limits;
        let formats = self
            .instance
            .call_formats(&mut self.store)
            .map_err(|e| classify(e, &self.manifest, "formats", limits))?;
        // Same WIT record, generated once per world.
        Ok(formats
            .into_iter()
            .map(|f| Format {
                id: f.id,
                description: f.description,
                extension: f.extension,
                direction: match f.direction {
                    terrain_bindings::ohl::plugin::io_types::Direction::Exporter => {
                        Direction::Exporter
                    }
                    terrain_bindings::ohl::plugin::io_types::Direction::Importer => {
                        Direction::Importer
                    }
                },
            })
            .collect())
    }

    /// Calls `import-surfaces` (inner `Err`: the plugin's own error).
    pub fn import_surfaces(
        &mut self,
        format: &str,
        data: &[u8],
        options: &[(String, String)],
    ) -> Result<Result<Vec<Surface>, String>, PluginError> {
        self.arm();
        let limits = self.limits;
        self.instance
            .call_import_surfaces(&mut self.store, format, data, options)
            .map_err(|e| classify(e, &self.manifest, "import-surfaces", limits))
    }
}

/// A loaded file-format plugin.
pub struct WasmIoPlugin {
    manifest: Manifest,
    store: Store<HostState>,
    instance: io_bindings::IoPlugin,
    limits: Limits,
}

impl WasmIoPlugin {
    /// The plugin's manifest.
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn arm(&mut self) {
        self.limits.start(&mut self.store);
    }

    fn classify(&self, error: wasmtime::Error, function: &'static str) -> PluginError {
        classify(error, &self.manifest, function, self.limits)
    }

    /// Calls `describe`.
    pub fn describe(&mut self) -> Result<PluginInfo, PluginError> {
        self.arm();
        let info = self
            .instance
            .call_describe(&mut self.store)
            .map_err(|e| self.classify(e, "describe"))?;
        // Same WIT record, generated once per world.
        Ok(PluginInfo {
            name: info.name,
            version: info.version,
            description: info.description,
        })
    }

    /// Calls `formats`.
    pub fn formats(&mut self) -> Result<Vec<Format>, PluginError> {
        self.arm();
        self.instance
            .call_formats(&mut self.store)
            .map_err(|e| self.classify(e, "formats"))
    }

    /// Calls `export-model`; the plugin's own error comes back as `Err` in
    /// the inner result.
    pub fn export_model(
        &mut self,
        format: &str,
        model: &str,
        options: &[(String, String)],
    ) -> Result<Result<Vec<u8>, String>, PluginError> {
        self.arm();
        self.instance
            .call_export_model(&mut self.store, format, model, options)
            .map_err(|e| self.classify(e, "export-model"))
    }

    /// Calls `import-file`; returns the line file JSON (inner `Err`: the
    /// plugin's own error).
    pub fn import_file(
        &mut self,
        format: &str,
        data: &[u8],
        options: &[(String, String)],
    ) -> Result<Result<String, String>, PluginError> {
        self.arm();
        self.instance
            .call_import_file(&mut self.store, format, data, options)
            .map_err(|e| self.classify(e, "import-file"))
    }
}

/// A loaded WebAssembly plugin instance.
pub struct WasmPlugin {
    manifest: Manifest,
    store: Store<HostState>,
    instance: bindings::Plugin,
    limits: Limits,
}

/// Turns a runtime error into [`PluginError::Timeout`] when it is an epoch
/// interruption, so callers learn *why* the call stopped.
fn classify(
    error: wasmtime::Error,
    manifest: &Manifest,
    function: &'static str,
    limits: Limits,
) -> PluginError {
    // A plugin held below what its manifest asks (not allowed yet) mostly
    // fails as a trap when its memory runs out: say so, the trap alone
    // does not tell the user what to do.
    let asked = manifest.limits;
    let held = asked
        .seconds
        .is_some_and(|s| Duration::from_secs(s) > limits.call_timeout)
        || asked
            .memory_mib
            .is_some_and(|m| m.saturating_mul(1 << 20) > limits.max_memory_bytes as u64);
    if error.downcast_ref::<Trap>() == Some(&Trap::Interrupt) {
        PluginError::Timeout {
            plugin: manifest.plugin.name.clone(),
            function,
            limit: limits.call_timeout,
            held,
        }
    } else if held {
        PluginError::Runtime(format!("{}\n{error:#}", held_note(&manifest.plugin.name)))
    } else {
        error.into()
    }
}

/// The advice for a plugin that failed while held below its manifest's
/// `[limits]`.
fn held_note(plugin: &str) -> String {
    format!(
        "plugin {plugin} asks for more time or memory than it was given: \
         allow it in the plugin manager (OHL-Design: File › Plugins › Plugin manager…, \
         \"Allow…\") and try again"
    )
}

impl WasmPlugin {
    /// The plugin's manifest.
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Resets the time limit before a call.
    fn arm(&mut self) {
        self.limits.start(&mut self.store);
    }

    fn classify(&self, error: wasmtime::Error, function: &'static str) -> PluginError {
        classify(error, &self.manifest, function, self.limits)
    }

    /// Calls the plugin's `describe` export.
    pub fn describe(&mut self) -> Result<PluginInfo, PluginError> {
        self.arm();
        self.instance
            .call_describe(&mut self.store)
            .map_err(|e| self.classify(e, "describe"))
    }

    /// Calls the plugin's `span-load` export.
    pub fn span_load(&mut self, load_per_meter: f64, span_length: f64) -> Result<f64, PluginError> {
        self.arm();
        self.instance
            .call_span_load(&mut self.store, load_per_meter, span_length)
            .map_err(|e| self.classify(e, "span-load"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(sdk: &str, extra: &str) -> Manifest {
        let text = format!(
            "[plugin]\nname = \"t\"\nversion = \"1.0.0\"\nsdk = \"{sdk}\"\ntier = \"wasm\"\nentry = \"t.wasm\"\n{extra}"
        );
        Manifest::parse(&text, Path::new("/plugins/t")).unwrap()
    }

    /// A check's reach is optional manifest data (2026-11-20): a manifest
    /// without `[reach]` reads as before and declares none (the most
    /// conservative default applies); one with it gives each check its
    /// own or the default; a reach that is not a distance is refused.
    #[test]
    fn a_checks_reach_is_optional() {
        let none = manifest("0.3", "");
        assert_eq!(none.reach, None);
        assert_eq!(none.check_reach("phase-distance"), None);
        let some = manifest(
            "0.3",
            "[reach]\ndefault = 25.0\ncheck = { \"phase-distance\" = 0.0 }\n",
        );
        assert_eq!(some.check_reach("phase-distance"), Some(0.0));
        assert_eq!(some.check_reach("unequal-wind"), Some(25.0));
        let only = manifest("0.3", "[reach]\ncheck = { \"phase-distance\" = 3.5 }\n");
        assert_eq!(only.check_reach("phase-distance"), Some(3.5));
        assert_eq!(only.check_reach("other"), None);
        for bad in [
            "[reach]\ndefault = -1.0\n",
            "[reach]\ndefault = 20000.0\n",
            "[reach]\ncheck = { \"x\" = nan }\n",
            "[reach]\nmetres = 3.0\n",
        ] {
            let text = format!(
                "[plugin]\nname = \"t\"\nversion = \"1.0.0\"\nsdk = \"0.3\"\ntier = \"wasm\"\nentry = \"t.wasm\"\n{bad}"
            );
            assert!(
                Manifest::parse(&text, Path::new("/plugins/t")).is_err(),
                "{bad}"
            );
        }
    }

    /// The bundled plugins' longer time and larger memory (2026-11-18)
    /// apply inside OpenOHL's own `plugins/codes` only: a user plugin
    /// elsewhere, or beside it, keeps the defaults; within the most a
    /// manifest may ask.
    #[test]
    fn bundled_plugins_alone_get_the_longer_limits() {
        let root = std::env::temp_dir().join(format!("ohl-bundled-{}", std::process::id()));
        let codes = root.join("plugins").join("codes");
        std::fs::create_dir_all(codes.join("asce10")).unwrap();
        std::fs::create_dir_all(root.join("mine")).unwrap();
        let host = WasmHost::new()
            .unwrap()
            .with_bundled_root(Some(codes.clone()));
        assert!(host.is_bundled(&codes.join("asce10")));
        assert!(!host.is_bundled(&root.join("mine")));
        assert!(!host.is_bundled(&root.join("plugins")));
        assert!(!WasmHost::new().unwrap().is_bundled(&codes.join("asce10")));
        let d = Limits::default();
        let (time, memory) = (Limits::BUNDLED_CALL_TIMEOUT, Limits::BUNDLED_MAX_MEMORY);
        assert_eq!(d.call_timeout, Duration::from_secs(5));
        assert!(time > d.call_timeout && time <= Limits::MAX_TIMEOUT);
        assert!(memory > d.max_memory_bytes && memory <= Limits::MAX_MEMORY_BYTES);
        assert_eq!(host.limits().call_timeout, d.call_timeout);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn parses_manifest() {
        let m = manifest("0.3", "extension-points = [\"checks\"]");
        assert_eq!(m.plugin.tier, Tier::Wasm);
        assert_eq!(m.plugin.extension_points, ["checks"]);
        assert_eq!(m.entry_path(), Path::new("/plugins/t/t.wasm"));
        assert!(!m.permissions.network);
    }

    /// `[help]`: absent (none), present (the pages per topic), a page
    /// outside the folder or not Markdown left out and said (the plugin
    /// loads), an unknown topic refused, a missing page found.
    #[test]
    fn help_pages() {
        assert!(manifest("0.3", "").help.is_empty());
        let m = manifest(
            "0.3",
            "[help]\noverview = \"docs/index.md\"\ndesign-code = \"docs/cases.md\"\n\
             [help.check]\nmy-check = \"docs/check.md\"\n[help.preset]\n\"roads A\" = \"docs/roads.md\"",
        );
        assert_eq!(m.help.pages().len(), 4);
        assert_eq!(
            m.help.page(HelpTopic::Preset("roads A")),
            Some(Path::new("docs/roads.md"))
        );
        assert_eq!(
            m.help.page(HelpTopic::Check("my-check")),
            Some(Path::new("docs/check.md"))
        );
        assert_eq!(m.help.page(HelpTopic::Column("x")), None);
        // Not in /plugins/t: all four missing, none given as found.
        assert_eq!(m.help.missing(&m.dir).len(), 4);
        assert_eq!(m.help_page(HelpTopic::Overview), None);
        let text = |extra: &str| {
            format!(
                "[plugin]\nname = \"t\"\nversion = \"1.0.0\"\nsdk = \"0.3\"\ntier = \"wasm\"\nentry = \"t.wasm\"\n{extra}"
            )
        };
        for bad in [
            "[help]\noverview = \"../x.md\"",
            "[help]\noverview = \"docs/x.pdf\"",
            "[help]\noverview = \"docs/x.html\"",
        ] {
            let m = Manifest::parse(&text(bad), Path::new("/plugins/t")).unwrap();
            assert!(m.help.is_empty() && m.help.left_out.len() == 1, "{bad}");
        }
        let unknown = "[help]\nunknown = \"x.md\"";
        assert!(Manifest::parse(&text(unknown), Path::new("/plugins/t")).is_err());
    }

    /// A plugin's help pages travel with it when it is installed.
    #[test]
    fn help_pages_are_installed() {
        let root = std::env::temp_dir().join(format!("ohl-help-install-{}", std::process::id()));
        let from = root.join("src");
        std::fs::create_dir_all(from.join("docs")).unwrap();
        std::fs::write(
            manifest_path(&from),
            "[plugin]\nname = \"helped\"\nversion = \"0.1.0\"\nsdk = \"0.3\"\ntier = \"python\"\n\
             entry = \"main.py\"\n[help]\noverview = \"docs/index.md\"\n",
        )
        .unwrap();
        std::fs::write(from.join("main.py"), "").unwrap();
        std::fs::write(from.join("docs/index.md"), "# helped\n").unwrap();
        let to = install(&from, &root.join("installed"), false).unwrap();
        let m = Manifest::load(&to).unwrap();
        assert_eq!(
            m.help_page(HelpTopic::Overview),
            Some(to.join("docs/index.md"))
        );
        assert!(m.help.missing(&to).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `[[column]]`s: read, keyed `plugin.column`; a table, name or
    /// default not allowed is refused.
    #[test]
    fn table_columns() {
        let m = manifest(
            "0.3",
            "[[column]]\ntable = \"circuits\"\nname = \"level\"\nvalues = [\"low\", \"high\"]\ndefault = \"high\"",
        );
        assert_eq!(m.columns.len(), 1);
        assert_eq!(m.field_key(&m.columns[0]), "t.level");
        assert_eq!(m.columns[0].values, ["low", "high"]);
        for bad in [
            "table = \"nowhere\"\nname = \"x\"",
            "table = \"circuits\"\nname = \"a.b\"",
            "table = \"circuits\"\nname = \"x\"\nvalues = [\"a\"]\ndefault = \"b\"",
        ] {
            let text = format!(
                "[plugin]\nname=\"t\"\nversion=\"1\"\nsdk=\"0.3\"\ntier=\"wasm\"\nentry=\"t.wasm\"\n[[column]]\n{bad}"
            );
            assert!(
                Manifest::parse(&text, Path::new("/plugins/t")).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn the_entry_stays_inside_the_plugin_folder() {
        for entry in ["../x.wasm", "a/../../x.wasm", "/etc/x.wasm", ""] {
            let text = format!(
                "[plugin]\nname=\"t\"\nversion=\"1\"\nsdk=\"0.3\"\ntier=\"wasm\"\nentry=\"{entry}\""
            );
            assert!(
                Manifest::parse(&text, Path::new("/plugins/t")).is_err(),
                "{entry}"
            );
        }
        let text =
            "[plugin]\nname=\"t\"\nversion=\"1\"\nsdk=\"0.3\"\ntier=\"wasm\"\nentry=\"bin/t.wasm\"";
        assert!(Manifest::parse(text, Path::new("/plugins/t")).is_ok());
    }

    #[test]
    fn rejects_unknown_fields() {
        let text = "[plugin]\nname=\"t\"\nversion=\"1\"\nsdk=\"0.3\"\ntier=\"wasm\"\nentry=\"t.wasm\"\nunknown=1";
        assert!(matches!(
            Manifest::parse(text, Path::new(".")),
            Err(PluginError::Manifest { .. })
        ));
    }

    #[test]
    fn compatibility_rules() {
        assert!(manifest("0.3", "").check_compatible().is_ok());
        // 0.1: before the design codes' clearance presets.
        assert!(manifest("0.1", "").check_compatible().is_err());
        // 0.2: the ols:plugin interface of before 2026-10-18.
        assert!(manifest("0.2", "").check_compatible().is_err());
        assert!(manifest("0.4", "").check_compatible().is_err());
        assert!(manifest("1.0", "").check_compatible().is_err());
        assert!(manifest("zero", "").check_compatible().is_err());
    }

    #[test]
    fn permissions_denied_by_default() {
        assert!(manifest("0.3", "").check_permissions().is_ok());
        let net = manifest("0.3", "[permissions]\nnetwork = true");
        assert!(matches!(
            net.check_permissions(),
            Err(PluginError::PermissionDenied { .. })
        ));
        let fs = manifest("0.3", "[permissions]\nfilesystem = [\"/tmp\"]");
        assert!(fs.check_permissions().is_err());
    }

    /// A plugin failing while held below its manifest's `[limits]` (not
    /// allowed yet) says how to allow it: out of memory it fails as a
    /// plain trap (decided 2026-10-27, a large file through a project
    /// plugin).
    #[test]
    fn a_held_plugin_says_how_to_allow_it() {
        let greedy = manifest("0.3", "[limits]\nseconds = 300\nmemory-mib = 3072");
        let trap = || wasmtime::Error::msg("wasm `unreachable` instruction executed");
        let e = classify(trap(), &greedy, "import-project", Limits::default()).to_string();
        assert!(
            e.contains("unreachable") && e.contains("File › Plugins"),
            "{e}"
        );
        let given = Limits {
            call_timeout: Duration::from_secs(300),
            max_memory_bytes: 3072 << 20,
        };
        let e = classify(trap(), &greedy, "import-project", given).to_string();
        assert!(!e.contains("File › Plugins"), "allowed: {e}");
        let plain = manifest("0.3", "");
        let e = classify(trap(), &plain, "import-project", Limits::default()).to_string();
        assert!(!e.contains("File › Plugins"), "asks nothing: {e}");
        let timeout = PluginError::Timeout {
            plugin: "t".into(),
            function: "import-project",
            limit: Duration::from_secs(5),
            held: true,
        };
        assert!(timeout.to_string().contains("File › Plugins"));
    }

    /// M6 and L1 (security review 2026-10-26): a manifest asking for more
    /// time or memory gets it only as far as the user allowed this
    /// version; a Python plugin asks to run unsandboxed.
    #[test]
    fn limits_and_python_need_consent() {
        let greedy = manifest("0.3", "[limits]\nseconds = 600\nmemory-mib = 4096");
        let d = Limits::default();
        let l = d.for_manifest(&greedy);
        assert_eq!(l.call_timeout, d.call_timeout, "not allowed: not raised");
        assert_eq!(l.max_memory_bytes, d.max_memory_bytes);
        let asked = greedy.asks();
        assert_eq!((asked.seconds, asked.memory_mib), (Some(600), Some(4096)));
        assert!(!asked.unsandboxed);
        assert_eq!(greedy.to_allow(None), Some(asked));
        let some = Consent {
            seconds: Some(60),
            memory_mib: Some(1024),
            ..Consent::default()
        };
        let l = d.raised(&greedy.limits, &some);
        assert_eq!(l.call_timeout, Duration::from_secs(60));
        assert_eq!(l.max_memory_bytes, 1024 << 20);
        assert!(greedy.to_allow(Some(&some)).is_some(), "asks more still");
        // Allowed for this version (the plugin manager's answer).
        set_consents(&[(greedy.consent_key(), asked)].into());
        let l = d.for_manifest(&greedy);
        assert_eq!(l.call_timeout, Duration::from_secs(600));
        assert_eq!(l.max_memory_bytes, 4096 << 20);
        assert_eq!(
            greedy.to_allow(consent_for("t", "1.0.0").as_ref()),
            None,
            "asked once"
        );
        assert_eq!(
            consent_for("t", "1.0.1"),
            None,
            "another version: asked again"
        );
        set_consents(&std::collections::BTreeMap::new());
        // Within the defaults: nothing to allow.
        assert_eq!(
            manifest("0.3", "[limits]\nseconds = 2").to_allow(None),
            None
        );
        // Python: unsandboxed, its permissions not "checked".
        let python = Manifest::parse(
            "[plugin]\nname = \"p\"\nversion = \"1\"\nsdk = \"0.3\"\ntier = \"python\"\n\
             entry = \"p.py\"\n[permissions]\nnetwork = true",
            Path::new("/plugins/p"),
        )
        .unwrap();
        let asked = python.asks();
        assert!(asked.unsandboxed);
        assert!(asked.describe().contains("not sandboxed"));
        assert!(python.to_allow(None).is_some());
        let found = Found {
            dir: PathBuf::from("/plugins/p"),
            manifest: Ok(python),
        };
        let problem = found.problem().unwrap_or_default();
        assert!(!problem.contains("network"), "{problem}");
    }

    /// M6: the memories of a store together, not each, within the limit;
    /// few instances, memories and tables; tables bounded.
    #[test]
    fn store_budget_counts_all_memories() {
        let mut b = Budget::new(100);
        assert!(b.memory_growing(0, 60, None).unwrap());
        assert!(!b.memory_growing(0, 60, None).unwrap(), "a second memory");
        assert!(b.memory_growing(0, 40, None).unwrap());
        assert!(!b.memory_growing(60, 61, None).unwrap());
        assert!(b.table_growing(0, MAX_TABLE_ELEMENTS, None).unwrap());
        assert!(!b.table_growing(0, MAX_TABLE_ELEMENTS + 1, None).unwrap());
        assert!(b.instances() <= 64 && b.memories() <= 16 && b.tables() <= 64);
    }

    /// A plugin's program has a largest size: a longer file is refused
    /// before it is read (the file here has a length and no content).
    #[test]
    fn a_program_too_large_is_not_compiled() {
        let dir = std::env::temp_dir().join(format!("ohl-plugin-size-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(MANIFEST_FILE),
            "[plugin]\nname=\"large\"\nversion=\"1\"\nsdk=\"0.3\"\ntier=\"wasm\"\nentry=\"x.wasm\"",
        )
        .unwrap();
        let load = |bytes: u64| {
            let f = std::fs::File::create(dir.join("x.wasm")).unwrap();
            f.set_len(bytes).unwrap();
            let host = WasmHost::new().unwrap();
            host.load(&dir).err().unwrap().to_string()
        };
        let e = load(Limits::MAX_ENTRY_BYTES + 1);
        assert!(e.contains("33 MB, more than the 32 MB"), "{e}");
        let e = load(100);
        assert!(!e.contains("more than"), "small, and no program: {e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn deadline_never_shorter_than_limit() {
        for ms in [1, 10, 15, 200, 5000] {
            let limits = Limits {
                call_timeout: Duration::from_millis(ms),
                ..Limits::default()
            };
            let guaranteed = (limits.deadline_ticks() - 1) * EPOCH_TICK.as_millis() as u64;
            assert!(
                guaranteed >= ms,
                "{ms} ms -> {} ticks",
                limits.deadline_ticks()
            );
        }
    }

    #[test]
    fn plugins_are_found_and_installed() {
        let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/examples");
        let found = discover(&examples);
        let names: Vec<String> = found.iter().map(Found::name).collect();
        for n in ["geojson", "hello-python", "hello-wasm"] {
            assert!(names.iter().any(|x| x == n), "{names:?}");
        }
        // One plugin directory: itself.
        assert_eq!(discover(&examples.join("hello-python")).len(), 1);
        assert!(discover(Path::new("/no/such/dir")).is_empty());
        // A Python plugin is installed with its files; again only replacing.
        let root = std::env::temp_dir().join(format!("ohl-plugins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let to = install(&examples.join("hello-python"), &root, false).unwrap();
        assert!(to.join("hello.py").is_file());
        assert!(install(&examples.join("hello-python"), &root, false).is_err());
        install(&examples.join("hello-python"), &root, true).unwrap();
        let installed = discover(&root);
        assert_eq!(installed.len(), 1);
        assert_eq!(installed[0].problem(), None);
        // A WebAssembly plugin comes with the files beside its manifest
        // (those the manifest names) and its entry, not its build tree.
        let wasm = root.join("wasm-src");
        std::fs::create_dir_all(wasm.join("classes")).unwrap();
        std::fs::create_dir_all(wasm.join("target/release/deps")).unwrap();
        std::fs::write(
            wasm.join(MANIFEST_FILE),
            "[plugin]\nname=\"with-files\"\nversion=\"1\"\nsdk=\"0.3\"\ntier=\"wasm\"\nentry=\"target/release/x.wasm\"",
        )
        .unwrap();
        std::fs::write(wasm.join("classes/a.ohlc"), "").unwrap();
        std::fs::write(wasm.join("target/release/x.wasm"), "").unwrap();
        std::fs::write(wasm.join("target/release/deps/big"), "").unwrap();
        let to = install(&wasm, &root, false).unwrap();
        assert!(to.join("classes/a.ohlc").is_file());
        assert!(to.join("target/release/x.wasm").is_file());
        assert!(!to.join("target/release/deps").exists());
        std::fs::remove_dir_all(&to).unwrap();
        std::fs::remove_dir_all(&wasm).unwrap();
        // Another interface version: found, not usable, not installed.
        let other = root.join("other-src");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(
            other.join(MANIFEST_FILE),
            "[plugin]\nname=\"other\"\nversion=\"1\"\nsdk=\"9.0\"\ntier=\"python\"\nentry=\"x.py\"",
        )
        .unwrap();
        std::fs::write(other.join("x.py"), "").unwrap();
        let f = discover(&other);
        assert!(
            f[0].problem().unwrap().contains("9.0"),
            "{:?}",
            f[0].problem()
        );
        assert!(install(&other, &root, false).is_err());
        // A manifest under its name of before 2026-10-18 is not read.
        let old = root.join("old-src");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(
            old.join("ols-plugin.toml"),
            "[plugin]\nname=\"old\"\nversion=\"1\"\nsdk=\"0.3\"\ntier=\"python\"\nentry=\"x.py\"",
        )
        .unwrap();
        std::fs::write(old.join("x.py"), "").unwrap();
        assert!(discover(&old).is_empty());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn host_is_created() {
        assert!(WasmHost::new().is_ok());
    }

    /// Returns the plugin directory if its WebAssembly file has been built
    /// (CI builds it first; see CONTRIBUTING.md), `None` to skip the test.
    fn built_plugin(relative: &str) -> Option<PathBuf> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugins")
            .join(relative);
        let manifest = Manifest::load(&dir).unwrap();
        if manifest.entry_path().exists() {
            return Some(dir);
        }
        assert!(
            ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
            "plugin not built: {}",
            manifest.entry_path().display()
        );
        eprintln!("skipping: {relative} not built");
        None
    }

    #[test]
    fn runs_example_plugin_when_built() {
        let Some(dir) = built_plugin("examples/hello-wasm") else {
            return;
        };
        let host = WasmHost::new().unwrap();
        let mut plugin = host.load(&dir).unwrap();
        let info = plugin.describe().unwrap();
        assert_eq!(info.name, "hello-wasm");
        assert_eq!(plugin.span_load(16.0, 400.0).unwrap(), 6400.0);
    }

    /// A plugin stuck in an endless loop must be interrupted at the time
    /// limit, report why, and leave the host usable.
    #[test]
    fn interrupts_endless_loop() {
        let Some(dir) = built_plugin("tests/runaway") else {
            return;
        };
        let limits = Limits {
            call_timeout: Duration::from_millis(200),
            ..Limits::default()
        };
        let host = WasmHost::with_limits(limits).unwrap();
        let mut plugin = host.load(&dir).unwrap();
        assert_eq!(plugin.describe().unwrap().name, "runaway");

        let started = std::time::Instant::now();
        let error = plugin.span_load(1.0, 1.0).unwrap_err();
        let elapsed = started.elapsed();
        assert!(
            matches!(
                error,
                PluginError::Timeout {
                    function: "span-load",
                    ..
                }
            ),
            "{error}"
        );
        // Never interrupted before the limit (regression: CI saw 193.9 ms).
        assert!(elapsed >= Duration::from_millis(200), "{elapsed:?}");
        assert!(elapsed < Duration::from_secs(3), "{elapsed:?}");

        // The host still works after the interruption.
        let mut other = host.load(&dir).unwrap();
        assert_eq!(other.describe().unwrap().name, "runaway");
    }

    /// The time limit holds while a plugin waits instead of computing; a
    /// wait within it is one (2026-12-24).
    #[test]
    fn a_sleeping_plugin_is_stopped_at_its_limit() {
        let Some(dir) = built_plugin("tests/runaway") else {
            return;
        };
        let limits = Limits {
            call_timeout: Duration::from_millis(400),
            ..Limits::default()
        };
        let host = WasmHost::with_limits(limits).unwrap();
        let mut plugin = host.load(&dir).unwrap();
        // A negative span: sleeps that many seconds.
        let started = Instant::now();
        assert_eq!(plugin.span_load(2.5, -0.1).unwrap(), 2.5);
        assert!(started.elapsed() >= Duration::from_millis(100));
        // Each call has the whole time again: this one after the first.
        let started = Instant::now();
        assert_eq!(plugin.span_load(3.5, -0.3).unwrap(), 3.5);
        assert!(started.elapsed() >= Duration::from_millis(300));
        let started = Instant::now();
        let error = plugin.span_load(1.0, -20.0).unwrap_err();
        let elapsed = started.elapsed();
        assert!(
            matches!(
                error,
                PluginError::Timeout {
                    function: "span-load",
                    ..
                }
            ),
            "{error}"
        );
        assert!(elapsed >= Duration::from_millis(400), "{elapsed:?}");
        assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
    }

    /// A plugin suggests wire colours from its `wire-colours` export, one
    /// per group in order (none where it has none); its error names it; a
    /// plugin built without the export gives none.
    #[test]
    fn plugins_suggest_wire_colours() {
        let Some(dir) = built_plugin("tests/wire-colours") else {
            return;
        };
        let group = |circuit: &str, phase: &str, owner: &str, system: bool| WireGroup {
            circuit: circuit.into(),
            phase: phase.into(),
            system: system.then(|| "s1".into()),
            system_name: String::new(),
            owner: owner.into(),
            number: String::new(),
            voltage_kv: system.then_some(220.0),
            frequency_hz: system.then_some(50.0),
            dc: false,
            fields: Vec::new(),
            sections: 1,
        };
        let mut pale = group("c1", "L2", "Utility A", true);
        pale.fields = vec![("tint".into(), "pale".into())];
        let groups = [
            group("c1", "L1", "Utility A", true),
            pale,
            group("c2", "L1", "Utility B", true),
            group("ew", "", "", false),
        ];
        let host = WasmHost::new().unwrap();
        let got = host.wire_colours(&dir, &groups).unwrap();
        assert_eq!(
            got,
            [
                Some("#ff0000".to_owned()),
                Some("#80ff80".to_owned()),
                None,
                Some("#ff8000".to_owned())
            ]
        );
        let e = host
            .wire_colours(&dir, &[group("fail", "L1", "", true)])
            .unwrap_err()
            .to_string();
        assert!(e.contains("wire-colours") && e.contains("fail"), "{e}");
        if let Some(old) = built_plugin("tests/code-old") {
            assert_eq!(
                host.wire_colours(&old, &groups).unwrap(),
                [None, None, None, None]
            );
        }
    }

    /// A plugin suggests system styles from its `system-styles` export:
    /// a colour and per phase a line code and an angle, in order; none for
    /// a system it has nothing for; its error names it; a plugin built
    /// without the export gives none.
    #[test]
    fn plugins_give_member_capacities() {
        let Some(dir) = built_plugin("tests/member-capacity") else {
            return;
        };
        let member = |id: &str, fy: Option<f64>, design: &str, partner: Option<f64>| MemberInput {
            id: id.into(),
            kind: "truss".into(),
            shape: "equal_angle".into(),
            dimensions: vec![("h".into(), 0.06), ("t".into(), 0.006)],
            area: 6.91e-4,
            iy: 2.28e-7,
            iz: 2.28e-7,
            iv: 9.4e-8,
            wy: None,
            wz: None,
            e: 210e9,
            fy,
            fu: Some(490e6),
            length: 2.0,
            k: 1.0,
            lk: None,
            design: design.into(),
            axial: -10e3,
            moments: vec![0.0; 4],
            partner_axial: partner,
        };
        let host = WasmHost::new().unwrap();
        let methods = host.member_capacity_methods(&dir).unwrap();
        assert_eq!(methods[0].name, "area-yield");
        let got = host
            .member_capacities(
                &dir,
                "area-yield",
                0.9,
                &[
                    member("a", Some(355e6), "class = \"bracing\"\n", Some(5e3)),
                    member("b", None, "", None),
                ],
            )
            .unwrap();
        assert!((got[0].compression.unwrap() - 6.91e-4 * 355e6).abs() < 1e-6);
        assert_eq!(got[0].tension_governs, "area × yield");
        assert_eq!(got[0].notes, ["design: class", "partner 5000 N"]);
        assert!(got[1].compression.is_none() && got[1].notes.is_empty());
        let e = host
            .member_capacities(&dir, "fail", 1.0, &[member("a", None, "", None)])
            .unwrap_err()
            .to_string();
        assert!(e.contains("fail"), "{e}");
        // A plugin built without the export: no methods, and asking is an
        // error naming it.
        if let Some(old) = built_plugin("tests/code-old") {
            assert!(host.member_capacity_methods(&old).unwrap().is_empty());
            assert!(host.member_capacities(&old, "x", 1.0, &[]).is_err());
        }
    }

    #[test]
    fn plugins_suggest_system_styles() {
        let Some(dir) = built_plugin("tests/wire-colours") else {
            return;
        };
        let system = |name: &str, owner: &str, kv: f64| SystemInfo {
            id: name.into(),
            name: name.into(),
            owner: owner.into(),
            number: String::new(),
            voltage_kv: kv,
            frequency_hz: Some(50.0),
            dc: false,
            phases: vec!["L1".into(), "L2".into(), "L3".into()],
            fields: Vec::new(),
            sections: 3,
        };
        let host = WasmHost::new().unwrap();
        let got = host
            .system_styles(
                &dir,
                &[
                    system("a", "Utility A", 380.0),
                    system("b", "Utility A", 220.0),
                    system("c", "B", 220.0),
                ],
            )
            .unwrap();
        assert_eq!(got[0].color.as_deref(), Some("#ff0000"));
        assert_eq!(got[1].color.as_deref(), Some("#00ff00"));
        assert_eq!(got[2].color, None);
        let codes: Vec<Option<&str>> = got[0].phases.iter().map(|p| p.code.as_deref()).collect();
        assert_eq!(codes, [Some("-"), Some(".-"), Some(".--")]);
        assert_eq!(got[0].phases[1].angle_deg, Some(-120.0));
        let e = host
            .system_styles(&dir, &[system("fail", "", 1.0)])
            .unwrap_err()
            .to_string();
        assert!(e.contains("system-styles") || e.contains("fail"), "{e}");
        if let Some(old) = built_plugin("tests/code-old") {
            let none = host.system_styles(&old, &[system("a", "", 1.0)]).unwrap();
            assert!(none[0].color.is_none() && none[0].phases.is_empty());
        }
    }

    /// A plugin gives sheet templates from its `sheet-templates` export
    /// (with its images) and from its manifest's files (no code); a plugin
    /// built without the export (or before it) still loads and gives
    /// none.
    #[test]
    fn plugins_give_sheet_templates() {
        let Some(dir) = built_plugin("tests/sheet-presets") else {
            return;
        };
        let host = WasmHost::new().unwrap();
        let list = host.sheet_templates(&dir).unwrap();
        let names: Vec<&str> = list.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["test-a3", "test-a1"]);
        // The file: read as it is, its images next to it.
        assert!(list[0].template.contains("name = \"test-a3\""));
        assert_eq!(
            list[0].dir.as_deref(),
            Some(dir.join("templates").as_path())
        );
        // The export: its text and its logo.
        assert!(list[1].template.contains("format = \"ohl-sheet-template\""));
        assert_eq!(list[1].images.len(), 1);
        assert_eq!(list[1].images[0].0, "test-logo.svg");
        assert!(list[1].images[0].2.starts_with(b"<svg"));
        let found = discover_sheet_templates(&[dir.join("..")]);
        assert!(found.iter().any(|f| f.name() == "sheet-presets"));
        assert!(!found.iter().any(|f| f.name() == "code-old"));
        // An old plugin (no such export): loads, none.
        if let Some(old) = built_plugin("tests/code-old") {
            assert!(host.sheet_templates(&old).unwrap().is_empty());
            assert!(host.load_code(&old).is_ok());
        }
        // A manifest naming a file outside its folder is refused.
        let text = "[plugin]\nname=\"t\"\nversion=\"1\"\nsdk=\"0.3\"\ntier=\"wasm\"\nentry=\"t.wasm\"\n[[sheet-template]]\nfile = \"../x.ohlsheet\"";
        assert!(Manifest::parse(text, Path::new("/plugins/t")).is_err());
        // LiDAR class schemes (2026-10-27): listed by name and path, kept
        // inside the plugin's folder.
        let head =
            "[plugin]\nname=\"t\"\nversion=\"1\"\nsdk=\"0.3\"\ntier=\"wasm\"\nentry=\"t.wasm\"\n";
        let dir = std::env::temp_dir().join(format!("ohl-plugins-{}-classes", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            manifest_path(&dir),
            format!("{head}[[class-scheme]]\nfile = \"classes/survey.ohlc\"\n"),
        )
        .unwrap();
        assert_eq!(
            class_schemes(&dir).unwrap(),
            [("survey".to_owned(), dir.join("classes/survey.ohlc"))]
        );
        let outside = format!("{head}[[class-scheme]]\nfile = \"../x.ohlc\"");
        assert!(Manifest::parse(&outside, Path::new("/plugins/t")).is_err());
    }
}
