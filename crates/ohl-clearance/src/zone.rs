// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Clearance zones under and around the wires, with the wind stepped — the
//! **Vertical clearances** and **Radial clearances** windows of the
//! desktop application.
//!
//! - **Vertical** ([`Measure::Vertical`]): the zone straight under the
//!   wire is `width` wide on each side across the line (in plan; a rule
//!   may give its own, [`ZoneRule::width`]) and cut
//!   along the line in slices `depth` deep. A target in the zone is
//!   compared with the wire's lowest point over its slice (its highest for
//!   a target above the wire): the clearance is that height difference.
//! - **Radial** ([`Measure::Radial`]): the shortest 3D distance from the
//!   wire.
//!
//! Each rule ([`ZoneRule`]) gives the wires' voltages (or any), the weather
//! cases, the distance to keep and the targets: LiDAR classes, the ground
//! surface. A window's rules are kept as a rule file (`.ohlr`,
//! [`to_rule_set`], [`from_rule_set`]): one `[[rule]]` per row and target,
//! read by `ohl line --rules` too.
//!
//! **Wind.** A case with wind is solved from each side chosen
//! ([`WindSteps::sides`]). With the wind stepped, it is also solved at
//! every pressure from 0 up to the case's in steps ([`WindSteps::pressures`]):
//! the wires at all of them form the surface the wire sweeps as the wind
//! rises, and each span's clearance is the lowest over all of them
//! ([`wind_states`], [`solve_states`], [`check_zones`]).
//!
//! The whole check, as the windows and `ohl zones` run it: [`run_zone_check`].

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use ohl_core::budget::Budget;
use ohl_core::units::Stress;
use ohl_line::Line;
use ohl_line::solve::SectionShape;
use ohl_terrain::Terrain;
use ohl_terrain::scan::Gaps;
use ohl_weather::{WeatherCase, WindSide};

use crate::checks::{
    GroundMax, Hit, PointCheck, PointEvent, Tally, Wire, WireResult, WireSet, checked_parts,
    wires_of,
};
use crate::not_checked::{NotChecked, SpanWithout, Why};
use crate::pass::Pass;
use crate::rules::{
    CheckScope, CircuitFilter, DEFAULT_SEARCH_MARGIN, PairVoltage, Requirement, Rule, RuleSet,
    Target, WindSides, WindSteps, Wires, default_band,
};
pub use crate::zone_arc::{ARC_TOLERANCE, ArcCase, ZoneArc, arc_cases, arc_polylines, zone_arcs};
use crate::zone_arc::{ArcPointCheck, arc_ground, arcs_of_rule};
pub use crate::zone_run::{
    BASE_TIME_LIMIT, GapReader, GroundReader, PointReader, SECONDS_PER_MILLION_POINTS,
    ZoneCheckResult, ZoneGround, breakdown, line_voltages, millions, run_zone_check,
    run_zone_check_reading, time_limit, time_limit_text,
};
use ohl_line::jumper::JumperShape;

/// What the results say when jumpers were checked on their swing bands
/// with no margin and without the wind steps (decided 2026-11-12: the
/// combination the window allows, never silent).
pub const JUMPER_BAND_NOTE: &str = "NOT ON THE SAFE SIDE: jumpers checked on their swing band \
     without a margin (jumper band margin 0 m): between its blowouts a jumper can lie outside its \
     band, so a clearance can be smaller than shown (measured with 10 Pa steps: up to 0.36 m on the example line, 2.1 m on a real line; with the default band levels 0.07 m on the example line and, solving the jumpers as the wind rises and falls, up to 0.13 m on the real line (0.62 m before 2026-11-17, 1.9 m before 2026-11-16)). Enter a jumper band \
     margin for your jumpers, or tick the wind steps (exact at the pressures they solve).";

/// What the results say when the radial check measured to LiDAR points
/// (decided 2026-11-12): the distance is only to the points the scan
/// holds, so whatever it missed is not checked.
pub const RADIAL_POINTS_NOTE: &str = "NOT ON THE SAFE SIDE: the radial distance is measured only \
     to the points scanned; anything the scan missed (a wall, a roof edge, a thin object) is not \
     checked and can be closer than shown. Draw such objects, or check them on site.";

/// Default half width of the vertical zone, m.
pub const DEFAULT_WIDTH: f64 = ohl_line::Defaults::PROGRAM.clearance_zone_width;
/// Default depth of the slices of the vertical zone, m.
pub const DEFAULT_DEPTH: f64 = ohl_line::Defaults::PROGRAM.clearance_zone_depth;
/// Most wind pressures per case and side (the step is made larger).
pub const MAX_STEPS: usize = 200;

/// The clearance a window checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    /// Straight under (or over) the wire.
    Vertical,
    /// The direct 3D distance.
    Radial,
}

impl Measure {
    /// `vertical` or `radial`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Vertical => "vertical",
            Self::Radial => "radial",
        }
    }
}

/// The zone around the wire where targets count.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zone {
    /// Vertical or radial.
    pub measure: Measure,
    /// Vertical: half width across the line, m.
    pub width: f64,
    /// Vertical: depth of a slice along the line, m.
    pub depth: f64,
    /// LiDAR points farther from the wires are ignored, m (`None`: as far
    /// as the rules reach).
    pub search: Option<f64>,
}

impl Zone {
    /// The default zone of `measure`.
    pub fn new(measure: Measure) -> Self {
        Self {
            measure,
            width: DEFAULT_WIDTH,
            depth: DEFAULT_DEPTH,
            search: None,
        }
    }

    /// The zone of `measure` a project's default values give.
    pub fn with_defaults(measure: Measure, d: &ohl_line::Defaults) -> Self {
        Self {
            measure,
            width: d.clearance_zone_width,
            depth: d.clearance_zone_depth,
            search: None,
        }
    }
}

/// One rule of a clearance window.
#[derive(Debug, Clone, PartialEq)]
pub struct ZoneRule {
    /// Name, for reports.
    pub name: String,
    /// Nominal voltages of the wires checked, kV (0: earthed wires); empty:
    /// every wire. Optional with any distance: a table by voltage or base
    /// + per kV already depends on the voltage (decided 2026-10-21).
    pub voltages: Vec<f64>,
    /// Weather cases (names, `*` `?` wildcards); empty: every case.
    pub cases: Vec<String>,
    /// Clearance to keep: a distance, or by the wire's nominal voltage (a
    /// table "up to kV", or a base plus an amount per kV).
    pub distance: Requirement,
    /// LiDAR classes of the targets.
    pub classes: Vec<u8>,
    /// The ground surface is a target too.
    pub ground: bool,
    /// The terrain surface (TIN layer) of the ground, by name (none: the
    /// surface the checks use: the project's check surface or
    /// `--terrain`).
    pub surface: Option<String>,
    /// The wires checked: the sections' spans, the jumpers or both.
    pub wires: Wires,
    /// Vertical: its own half width of the zone across the line, m
    /// (`None`: the window's, [`Zone::width`]).
    pub width: Option<f64>,
    /// A screen ([`Rule::screen`]): the distance is the half width of a
    /// band in plan, every point within it reported (kept as the rule
    /// file has it).
    pub screen: bool,
    /// Vertical, its classes: **down to the ground**
    /// ([`Rule::to_ground`]) — each point stands for the whole height
    /// from the ground up to it (kept as the rule file has it; the
    /// ground target and the radial window do not use it). Not given: by
    /// the terrain's classes ([`default_to_ground`]).
    pub to_ground: crate::rules::ToGround,
    /// How the wires are solved for it (decided 2026-11-01: e.g. the
    /// ground at max sag; none: each section's own, or the `[check]`
    /// method) — the rule file's `calculation`.
    pub calculation: crate::calculation::Calc,
    /// The distance's increase with the altitude ([`Rule::altitude`]; the
    /// rule file's `altitude`).
    pub altitude: Option<crate::rules::Altitude>,
}

impl ZoneRule {
    /// Whether the rule applies to weather case `case`.
    pub fn applies(&self, case: &str) -> bool {
        ohl_core::pattern::matches_list(&self.cases, case)
    }

    /// The rules of a rule file: one for the classes, one for the ground.
    pub fn to_rules(&self, zone: &Zone) -> Vec<Rule> {
        let vertical = zone.measure == Measure::Vertical;
        let rule = |target: Target| {
            let required = Some(self.distance.clone());
            Rule {
                name: self.name.clone(),
                vertical: if vertical { required.clone() } else { None },
                radial: if vertical { None } else { required },
                pair_voltage: PairVoltage::Higher,
                vertical_band: if vertical {
                    self.width.unwrap_or(zone.width)
                } else {
                    default_band(&target)
                },
                search_margin: DEFAULT_SEARCH_MARGIN,
                cases: self.cases.clone(),
                case_pairs: Vec::new(),
                calculation: self.calculation,
                exclude_near_ends: 0.0,
                exclude_spans_at: Vec::new(),
                circuits: CircuitFilter::Any,
                voltages: self.voltages.clone(),
                wires: self.wires,
                vertical_depth: if vertical { zone.depth } else { 0.0 },
                // The window's zone, written as stated.
                stated: crate::rules::Stated {
                    band: vertical,
                    depth: vertical,
                },
                surface: matches!(target, Target::Ground)
                    .then(|| self.surface.clone())
                    .flatten(),
                // A screen is a vertical rule: in the radial window its
                // 1000 m would set the reach of a radial check (2026-10-27).
                screen: self.screen && vertical,
                // (Elsewhere: not given, never on, nothing written.)
                to_ground: if vertical && !self.screen && matches!(target, Target::Points { .. }) {
                    self.to_ground
                } else {
                    crate::rules::ToGround::ByTerrain
                },
                altitude: self.altitude,
                target,
            }
        };
        let mut out = Vec::new();
        if !self.classes.is_empty() {
            out.push(rule(Target::Points {
                classes: self.classes.clone(),
                roles: Vec::new(),
            }));
        }
        if self.ground {
            out.push(rule(Target::Ground));
        }
        out
    }
}

impl ZoneRule {
    /// Whether the row, not giving "down to the ground" itself, could
    /// take it by default in a window of `measure`: a vertical rule on
    /// LiDAR classes that is not a screen.
    pub fn to_ground_open(&self, measure: Measure) -> bool {
        measure == Measure::Vertical
            && !self.classes.is_empty()
            && !self.screen
            && self.to_ground == crate::rules::ToGround::ByTerrain
    }

    /// Whether its points are taken down to the ground in a window of
    /// `measure` with the terrain's classes `terrain`: as given, else by
    /// default when all its classes are among them
    /// ([`crate::rules::to_ground_by_terrain`]).
    pub fn down_to_ground(&self, measure: Measure, terrain: &[u8]) -> bool {
        if self.to_ground_open(measure) {
            crate::rules::to_ground_by_terrain(&self.name, &self.classes, terrain).0
        } else {
            measure == Measure::Vertical
                && !self.classes.is_empty()
                && !self.screen
                && self.to_ground.on()
        }
    }
}

/// Gives the rows of a window of `measure` that do not say "down to the
/// ground" themselves their default for a run (decided 2026-11-11: "use
/// the same as for the TIN; if none then mention it"): taken when all a
/// row's classes are classes the terrain surface is built from
/// (`terrain`). What the results say of it: one note per row taken or
/// left because its classes are mixed, or
/// [`crate::rules::NO_TERRAIN_CLASSES_NOTE`]
/// ([`crate::rules::default_to_ground`], the same for rule files).
pub fn default_to_ground(rules: &mut [ZoneRule], measure: Measure, terrain: &[u8]) -> Vec<String> {
    let mut notes: Vec<String> = Vec::new();
    let mut open = false;
    for r in rules.iter_mut().filter(|r| r.to_ground_open(measure)) {
        open = true;
        let (taken, note) = crate::rules::to_ground_by_terrain(&r.name, &r.classes, terrain);
        if taken {
            r.to_ground = crate::rules::ToGround::Taken;
        }
        notes.extend(note.filter(|n| !notes.contains(n)));
    }
    if open && terrain.is_empty() {
        notes.push(crate::rules::NO_TERRAIN_CLASSES_NOTE.to_owned());
    }
    notes
}

/// A rule file of a window's rules, its zone, its wind and what it
/// solves (`check`, with the zone's search distance: written when it
/// changes something).
pub fn to_rule_set(
    name: &str,
    zone: &Zone,
    wind: &WindSteps,
    check: &CheckScope,
    rules: &[ZoneRule],
) -> RuleSet {
    RuleSet {
        name: name.to_owned(),
        rules: rules.iter().flat_map(|r| r.to_rules(zone)).collect(),
        wind: Some(*wind),
        check: Some(CheckScope {
            search_distance: zone.search,
            ..check.clone()
        })
        .filter(|c| !c.is_empty()),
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

/// The rules of a rule file as a window reads them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Imported {
    /// The rules.
    pub rules: Vec<ZoneRule>,
    /// Half width of the vertical zone (from the first rule), m.
    pub width: Option<f64>,
    /// Depth of its slices, m.
    pub depth: Option<f64>,
    /// The wind of the file.
    pub wind: Option<WindSteps>,
    /// What the file's window solves (`[check]`).
    pub check: Option<CheckScope>,
    /// Rules left out or changed, and why.
    pub notes: Vec<String>,
    /// The rules no row was made of, as they were read — of one with both a
    /// vertical and a radial distance the other distance: what a window
    /// writing the file back keeps ([`crate::kept`]).
    pub left: Vec<Rule>,
}

/// The rules of `set` for a window of `measure`: ground and point rules
/// with a requirement of that measure, one row per rule with the rule's
/// voltages (none: any voltage; never one row per voltage, 2026-10-21)
/// and its requirement as written — a distance, a table by voltage or base + per
/// kV (`voltages`: those of the line, 0 for earthed wires: those a
/// table does not reach are noted). Roles become the classes of `classes_with_role`. A ground
/// rule following a point rule with the same name and requirement joins
/// its row (as [`to_rule_set`] writes a row with both).
pub fn from_rule_set(
    set: &RuleSet,
    measure: Measure,
    classes_with_role: impl Fn(&str) -> Vec<u8>,
    voltages: &[f64],
) -> Imported {
    let mut out = Imported {
        wind: set.wind,
        check: set.check.clone(),
        ..Imported::default()
    };
    let mut first = true;
    for rule in &set.rules {
        let note = |why: &str| format!("\"{}\": {why}", rule.name);
        let classes = match &rule.target {
            Target::Ground => Vec::new(),
            Target::Points { .. } => {
                let c = rule.point_classes(&classes_with_role);
                if c.is_empty() {
                    out.notes
                        .push(note("left out: no class of the scheme matches its roles"));
                    out.left.push(rule.clone());
                    continue;
                }
                c
            }
            Target::SameLine { .. } | Target::OtherLines => {
                out.notes.push(note(
                    "left out: a rule between wires (Clearances tab, ohl line)",
                ));
                out.left.push(rule.clone());
                continue;
            }
        };
        let required = match measure {
            Measure::Vertical => &rule.vertical,
            Measure::Radial => &rule.radial,
        };
        let Some(required) = required else {
            out.notes.push(note(&format!(
                "left out: no {} clearance",
                measure.as_str()
            )));
            out.left.push(rule.clone());
            continue;
        };
        let mut other = rule.clone();
        match measure {
            Measure::Vertical => other.vertical = None,
            Measure::Radial => other.radial = None,
        }
        if other.vertical.is_some() || other.radial.is_some() {
            out.left.push(other);
        }
        if rule.exclude_near_ends > 0.0 || !rule.exclude_spans_at.is_empty() {
            out.notes.push(note("its exclusion zones are not kept"));
        }
        // One row per rule, with the rule's voltages (none: any voltage)
        // and its requirement: a requirement by voltage stays one, the
        // voltages it does not reach noted (and left out of the row).
        let rows: Vec<(Vec<f64>, Requirement)> = if rule.voltages.is_empty() {
            if required.by_voltage() {
                for &kv in voltages {
                    if let Err(e) = required.at(kv) {
                        out.notes.push(note(&e));
                    }
                }
            }
            vec![(Vec::new(), required.clone())]
        } else {
            let mut kept = Vec::new();
            for &kv in &rule.voltages {
                match required.at(kv) {
                    Ok(_) => kept.push(kv),
                    Err(e) => out.notes.push(note(&e)),
                }
            }
            if kept.is_empty() {
                out.notes
                    .push(note("left out: no required clearance for its voltages"));
                // (With its other distance, if it has one: whole again.)
                if rule.vertical.is_some() && rule.radial.is_some() {
                    out.left.pop();
                }
                out.left.push(rule.clone());
                Vec::new()
            } else {
                vec![(kept, required.clone())]
            }
        };
        // The window's zone: the first rule's, where its file states it
        // (2026-11-12: a value not given is the window's default, the
        // project's — not the band of `ohl line`, nor a depth of 0). The
        // radial window has no zone: nothing taken (2026-11-12, a file
        // with both measures read by the radial window).
        if first && !rows.is_empty() && measure == Measure::Vertical {
            first = false;
            out.width = rule.stated.band.then_some(rule.vertical_band);
            out.depth = rule.stated.depth.then_some(rule.vertical_depth);
        }
        // A vertical rule's own half width: one stated other than the
        // window's (the first rule's).
        let width = (measure == Measure::Vertical && rule.stated.band)
            .then_some(rule.vertical_band)
            .filter(|w| out.width.is_none_or(|z| (z - w).abs() > 1e-9));
        for (voltages, distance) in rows {
            let row = ZoneRule {
                altitude: rule.altitude,
                name: rule.name.clone(),
                voltages,
                cases: rule.cases.clone(),
                distance,
                classes: classes.clone(),
                ground: matches!(rule.target, Target::Ground),
                surface: rule.surface.clone(),
                wires: rule.wires,
                width,
                screen: rule.screen,
                to_ground: rule.to_ground,
                calculation: rule.calculation,
            };
            // The ground half of a row written as two rules.
            if let Some(last) = out.rules.last_mut()
                && row.ground
                && !last.ground
                && !last.classes.is_empty()
                && (
                    &last.name,
                    &last.voltages,
                    &last.cases,
                    &last.distance,
                    last.wires,
                    last.altitude,
                ) == (
                    &row.name,
                    &row.voltages,
                    &row.cases,
                    &row.distance,
                    row.wires,
                    row.altitude,
                )
                && last.width == row.width
            {
                last.ground = true;
                last.surface = row.surface;
                continue;
            }
            out.rules.push(row);
        }
    }
    out
}

/// The terrain surface of a ground rule naming `surface` (none: the
/// checks' own, [`ZoneTargets::ground`]).
fn ground_of<'a>(
    surface: &Option<String>,
    ground: Option<&'a Terrain>,
    surfaces: &[(String, &'a Terrain)],
) -> Option<&'a Terrain> {
    match surface {
        Some(name) => surfaces.iter().find(|(n, _)| n == name).map(|(_, t)| *t),
        None => ground,
    }
}

/// A jumper's second stable shape in still air: its id, its points, how
/// far apart from the shape checked, m.
pub type OtherStill = (String, Vec<[f64; 3]>, f64);

/// The line solves of a run: per line solve, one result per section.
type LineSolves = Mutex<Vec<Option<Vec<Option<Result<SectionShape, String>>>>>>;

/// One state solved: one result per section, then per jumper (None: not of
/// what is solved, [`Pass`]).
type StateSolve = (
    Vec<Option<Result<SectionShape, String>>>,
    Vec<Option<Result<JumperShape, String>>>,
);

/// One position of the wires: a weather case with its wind at one
/// pressure, from one side.
#[derive(Debug, Clone, PartialEq)]
pub struct WindState {
    /// The weather case as solved (its wind pressure and side set).
    pub case: WeatherCase,
    /// The case's own name.
    pub name: String,
    /// Wind pressure, Pa.
    pub pressure: f64,
    /// The case's full wind pressure, Pa.
    pub full: f64,
    /// Side the wind blows from (`None`: no wind).
    pub side: Option<WindSide>,
    /// Solved for the swing band only (one of its levels, 2026-11-16:
    /// [`crate::positions::BandLevels::at`]), not checked itself.
    pub band_only: bool,
    /// The jumpers' second stable shapes in still air alone (2026-12-14,
    /// [`other_shape_states`]: the case's still air, each jumper with
    /// another stable shape in it checked in that shape too), no sections;
    /// added after the solve.
    pub other_shapes: bool,
    /// A wind step solved for the spans the swing band does not hold alone
    /// (2026-12-14, the second solve pass of [`run_zone_check`]): its
    /// sections hold those spans only, no jumpers.
    pub lifted_only: bool,
}

impl WindState {
    /// This still air with the jumpers in their second stable shapes
    /// ([`WindState::other_shapes`]).
    pub fn in_other_shapes(&self) -> WindState {
        WindState {
            other_shapes: true,
            band_only: false,
            ..self.clone()
        }
    }

    /// Still air reached as the wind falls from its side (2026-11-17;
    /// [`wind_states`]): solved for the jumpers' other shapes alone
    /// ([`ohl_line::jumper::JumperShape::fallen`]), the sections being
    /// those of still air.
    pub fn fallen_only(&self) -> bool {
        self.side.is_some() && self.pressure == 0.0 && self.full > 0.0
    }

    /// The case's own pressure when this state lies below it on a side (a
    /// step, a level, still air reached falling): its jumpers are also
    /// solved as the wind falls from there (2026-11-17,
    /// [`ohl_line::jumper::WindPath::falling_from`]). None at the full
    /// pressure and in the case's still air.
    pub fn top(&self) -> Option<f64> {
        (self.side.is_some() && self.pressure < self.full - 1e-9).then_some(self.full)
    }

    /// "high wind, 300 of 600 Pa from the left", "everyday"; a wind at an
    /// angle: "storm, 300 of 600 Pa from 45°".
    pub fn describe(&self) -> String {
        if self.other_shapes {
            return if self.full > 0.0 {
                format!("{}, no wind, the jumpers' other stable shape", self.name)
            } else {
                format!("{}, the jumpers' other stable shape", self.name)
            };
        }
        if self.fallen_only() {
            return format!(
                "{}, still air after {:.0} Pa {} (jumpers' other shapes)",
                self.name,
                self.full,
                self.from()
            );
        }
        match self.side {
            None if self.full > 0.0 => format!("{}, no wind", self.name),
            None => self.name.clone(),
            Some(_) => format!(
                "{}, {:.0} of {:.0} Pa {}",
                self.name,
                self.pressure,
                self.full,
                self.from()
            ),
        }
    }

    /// Where its wind comes from in words: "from the left", a wind at an
    /// angle "from 45°" ([`ohl_weather::WindDirection::words`]); empty
    /// without wind.
    pub fn from(&self) -> String {
        match (self.case.oblique(), self.side) {
            (Some(d), _) => d.words(),
            (None, Some(side)) => format!("from the {}", side.as_str()),
            (None, None) => String::new(),
        }
    }
}

/// The positions of the wires to check: of every case `wanted`, the
/// pressures of `wind` ([`WindSteps::pressures`]) from each of its sides
/// (0 Pa once; with the swing arc, still air too, and the band's levels
/// the steps do not solve, marked [`WindState::band_only`]: after the
/// case's other states; with the arc or the steps, last, still air reached
/// as the wind falls from each side, [`WindState::fallen_only`],
/// 2026-11-17).
pub fn wind_states(
    cases: &[WeatherCase],
    wanted: impl Fn(&str) -> bool,
    wind: &WindSteps,
) -> Vec<WindState> {
    let mut out = Vec::new();
    for case in cases.iter().filter(|c| wanted(&c.name)) {
        let full = case.wind_pressure.si();
        let mut pressures = wind.pressures(full, MAX_STEPS);
        // The swing arc swings through still air: solved too.
        if wind.arc && full > 0.0 && pressures.first().is_some_and(|p| *p > 0.0) {
            pressures.insert(0, 0.0);
        }
        // The swing band's levels (2026-11-16): those not stepped.
        let levels: Vec<f64> = if wind.arc {
            wind.band_levels
                .at(full)
                .into_iter()
                .filter(|p| !pressures.contains(p))
                .collect()
        } else {
            Vec::new()
        };
        let all = pressures
            .iter()
            .map(|&p| (p, false))
            .chain(levels.iter().map(|&p| (p, true)));
        // Still air reached as the wind falls from each side (2026-11-17):
        // the jumpers' other shapes then alone ([`WindState::fallen_only`]),
        // checked with the steps, held by the band.
        let falling = full > 0.0 && (wind.arc || wind.stepped);
        let all = all
            .map(|(p, band_only)| (p, band_only, false))
            .chain(falling.then_some((0.0, !wind.stepped, true)));
        for (p, band_only, fallen) in all {
            let sides: Vec<Option<WindSide>> = if p > 0.0 || fallen {
                wind.sides.sides().iter().copied().map(Some).collect()
            } else {
                vec![None]
            };
            let mut seen: Vec<Option<WindSide>> = Vec::new();
            for side in sides {
                let mut c = case.clone();
                c.wind_pressure = Stress::from_si(p);
                let side = side.map(|s| own_position(&mut c, s, wind.sides));
                // (A case with its own direction checked from one side
                // gives that position once.)
                if seen.contains(&side) {
                    continue;
                }
                seen.push(side);
                out.push(WindState {
                    name: case.name.clone(),
                    case: c,
                    pressure: p,
                    full,
                    side,
                    band_only,
                    other_shapes: false,
                    lifted_only: false,
                });
            }
        }
    }
    out
}

/// The still air of each case once more, for the jumpers' second stable
/// shapes alone (2026-12-14, [`WindState::other_shapes`];
/// [`JumperShape::other_still_shape`]): one per still-air state of
/// `states` (as `solved` gives them, [`solve_states`]) in which a jumper
/// has another stable shape, with those shapes — both still-air shapes of
/// a jumper checked as positions, the findings naming the shape. Nothing
/// solved; none without such a jumper.
pub fn other_shape_states(
    states: &[WindState],
    solved: &Solved,
) -> Vec<(WindState, Vec<JumperShape>)> {
    states
        .iter()
        .zip(&solved.jumpers)
        .filter(|(s, _)| s.side.is_none() && s.pressure == 0.0 && !s.other_shapes)
        .filter_map(|(s, jumpers)| {
            let other: Vec<JumperShape> = jumpers
                .iter()
                .filter_map(JumperShape::other_still_shape)
                .collect();
            (!other.is_empty()).then(|| (s.in_other_shapes(), other))
        })
        .collect()
}

/// Puts the wind of `c` from `side` of `sides` and gives the side the
/// position is marked with (decided 2026-11-15). A case without a direction:
/// from that side, as before. A case with its own direction (its
/// `wind_direction`, never turned by a setting): with both sides, the
/// direction (right) and its mirror about the line (left; θ → 360° − θ);
/// with one side only, the direction alone — across the line marked with
/// the side it really blows from (90°: right, 270°: left), at an angle
/// right as it is, left mirrored. Along the line (0°, 180°: its own
/// mirror) the direction once, marked right (2026-11-16; before, both
/// sides gave the same position twice).
fn own_position(c: &mut WeatherCase, side: WindSide, sides: WindSides) -> WindSide {
    let mirror = sides == WindSides::Both && side == WindSide::Left;
    match (c.own_side(), c.wind_direction) {
        (Some(own), _) => {
            // The across rule from that side (the direction kept: the
            // case's own, as the desktop application keeps it).
            c.wind_from = if mirror { own.opposite() } else { own };
            c.wind_from
        }
        (None, Some(d)) => {
            if mirror && !d.along() {
                c.wind_direction = Some(d.mirrored());
                c.wind_from = c.wind_from.opposite();
                WindSide::Left
            } else {
                WindSide::Right
            }
        }
        (None, None) => {
            c.wind_from = side;
            side
        }
    }
}

/// The solved sections of every state, and the sections that failed.
#[derive(Debug, Clone, Default)]
pub struct Solved {
    /// Per state: the sections solved.
    pub shapes: Vec<Vec<SectionShape>>,
    /// Per state: the jumpers solved (those between the sections solved)
    /// as the wind rises, then those with another shape as it falls from
    /// the case's own pressure ([`JumperShape::fallen`], 2026-11-17); of
    /// still air reached falling ([`WindState::fallen_only`]) those other
    /// shapes alone (and no sections).
    pub jumpers: Vec<Vec<JumperShape>>,
    /// Per state: the jumpers whose falling wind was solved (2026-11-17;
    /// the same shape or another, [`ohl_line::jumper::Falling`]).
    pub fell: Vec<Vec<String>>,
    /// Per state: the jumpers with a second stable shape in still air
    /// ([`JumperShape::other_still`]): id, its points, how far apart, m.
    pub other_still: Vec<Vec<OtherStill>>,
    /// Per state: the jumps of each jumper on its way along the wind, Pa
    /// ([`JumperShape::jumps`]).
    pub jumps: Vec<Vec<(String, Vec<f64>)>>,
    /// Sections that failed, with why (once per section).
    pub failed: Vec<String>,
    /// What the results should say of the solves (2026-11-17: the jumpers
    /// solved between the swing band's pressures, [`crate::jumper_swaps`]).
    pub notes: Vec<String>,
}

/// Solves the sections `sections` (ids; empty: every one) of `line` in
/// every state, spread over the cores, and with `jumpers` the jumpers
/// between them ([`jumpers_needed`]). Sections hanging on a common
/// assembly are solved together. `done` counts the states solved. Stops
/// when `budget` runs out (time limit, cancelled), with an error.
pub fn solve_states(
    line: &Line,
    library: &ohl_cables::Library,
    states: &[WindState],
    sections: &[String],
    jumpers: bool,
    budget: &Budget,
    done: &AtomicUsize,
) -> Result<Solved, String> {
    // Only the sections asked for, and those coupled to them.
    let mut part;
    let line = if sections.is_empty() {
        line
    } else {
        let asked: HashSet<&str> = sections.iter().map(String::as_str).collect();
        let mut keep: Vec<bool> = line
            .sections
            .iter()
            .map(|s| asked.contains(s.id.as_str()))
            .collect();
        for group in ohl_line::solve::coupled_groups(line) {
            if group.iter().any(|&k| keep[k]) {
                for k in group {
                    keep[k] = true;
                }
            }
        }
        part = line.clone();
        let mut k = 0;
        part.sections.retain(|_| {
            k += 1;
            keep[k - 1]
        });
        // The jumpers whose sections are solved: those on no wire point of
        // a section left out (found once, 2026-12-17: each jumper searched
        // every section, half a minute of the check of one route of a
        // country network).
        let (mut kept, mut left_out) = (HashSet::new(), HashSet::new());
        for (s, &keep) in line.sections.iter().zip(&keep) {
            if keep {
                kept.insert(s.id.as_str());
            } else {
                left_out.extend(&s.points);
            }
        }
        let jumpers: Vec<ohl_line::Jumper> = line
            .jumpers
            .iter()
            .filter(|j| {
                [&j.from, &j.to].into_iter().all(|end| match end {
                    ohl_line::JumperEnd::Wire(at) => !left_out.contains(at),
                    ohl_line::JumperEnd::Tap { tap } => line
                        .tap_section(tap, 0)
                        .is_none_or(|s| kept.contains(s.id.as_str())),
                })
            })
            .cloned()
            .collect();
        part.jumpers = jumpers;
        &part
    };
    solve_pass(&Pass::drawn(line), library, states, jumpers, budget, done)
}

/// [`solve_states`] of the wires of `pass`.
pub(crate) fn solve_pass(
    pass: &Pass<'_>,
    library: &ohl_cables::Library,
    states: &[WindState],
    jumpers: bool,
    budget: &Budget,
    done: &AtomicUsize,
) -> Result<Solved, String> {
    let line = pass.line();
    let run = budget.start();
    // Each distinct solve once (2026-11-16): states of cases differing by
    // their name alone — the steps of cases differing by their pressure
    // alone, at the same pressure — share theirs, bit for bit
    // ([`crate::positions::solve_key`]); the jumpers' falling wind from
    // a case's own pressure (2026-11-17) a solve of its own on the
    // sections of the same line solve.
    let mut line_keys: HashMap<String, usize> = HashMap::new();
    let mut lines: Vec<usize> = Vec::new();
    let mut keys: HashMap<String, usize> = HashMap::new();
    let mut unique: Vec<(usize, usize)> = Vec::new();
    let mut shares: Vec<usize> = Vec::new();
    let of_state: Vec<usize> = states
        .iter()
        .enumerate()
        .map(|(k, s)| {
            let section = crate::positions::solve_key(&s.case);
            let l = *line_keys.entry(section.clone()).or_insert_with(|| {
                lines.push(k);
                lines.len() - 1
            });
            let u = *keys
                .entry(format!("{section}|{:?}|{}", s.top(), s.fallen_only()))
                .or_insert_with(|| {
                    unique.push((k, l));
                    shares.push(0);
                    unique.len() - 1
                });
            shares[u] += 1;
            u
        })
        .collect();
    let mut fe = ohl_wirefe::default_fe_budget();
    if let Some(token) = budget.token() {
        fe = fe.cancel_token(token.clone());
    }
    let stopped: Mutex<Option<String>> = Mutex::new(None);
    // Runs `work(k)` for every k < n over the cores (each on its share of
    // them), stopping when the budget runs out.
    let spread = |n: usize, work: &(dyn Fn(usize) + Sync)| {
        let next = AtomicUsize::new(0);
        let stop = AtomicBool::new(false);
        let (threads, inner) = crate::positions::shares(n);
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| {
                    loop {
                        if stop.load(Ordering::Relaxed) {
                            return;
                        }
                        if let Err(e) = run.check() {
                            stop.store(true, Ordering::Relaxed);
                            *stopped.lock().expect("not poisoned") = Some(e.to_string());
                            return;
                        }
                        let k = next.fetch_add(1, Ordering::Relaxed);
                        if k >= n {
                            return;
                        }
                        ohl_line::jumper::with_threads(inner, || work(k));
                    }
                });
            }
        });
    };
    // The line solves.
    let sections_of: LineSolves = Mutex::new(vec![None; lines.len()]);
    spread(lines.len(), &|k| {
        let state = &states[lines[k]];
        let solved = pass.sections(library, &state.case, &fe);
        sections_of.lock().expect("not poisoned")[k] = Some(solved);
    });
    let sections_of = sections_of.into_inner().expect("not poisoned");
    // The jumpers of each distinct solve on its line solve's sections, each
    // under its route's parameters (2026-12-29; before, the line's own).
    let (_, threads) = crate::positions::shares(unique.len());
    let results: Mutex<Vec<Option<StateSolve>>> = Mutex::new(vec![None; unique.len()]);
    spread(unique.len(), &|k| {
        let (s, l) = unique[k];
        let state = &states[s];
        let solved = sections_of[l].clone().unwrap_or_default();
        let ok: Vec<SectionShape> = solved
            .iter()
            .filter_map(|r| r.as_ref()?.as_ref().ok().cloned())
            .collect();
        let jumpers = if !jumpers || line.jumpers.is_empty() {
            Vec::new()
        } else {
            let path = ohl_line::jumper::WindPath {
                falling_from: state.top(),
                still_shapes: state.top().is_none() && state.pressure == 0.0,
            };
            pass.jumpers(library, &state.case, &ok, path, threads)
        };
        results.lock().expect("not poisoned")[k] = Some((solved, jumpers));
        done.fetch_add(shares[k], Ordering::Relaxed);
    });
    if let Some(e) = stopped.into_inner().expect("not poisoned") {
        return Err(format!(
            "solving the wind positions {e} ({} of {} solved)",
            done.load(Ordering::Relaxed),
            states.len()
        ));
    }
    let mut out = Solved::default();
    let results = results.into_inner().expect("not poisoned");
    // The sections and jumpers said failed (once each, by id).
    let mut said: HashSet<String> = HashSet::new();
    for (state, &u) in states.iter().zip(&of_state) {
        let (r, jr) = results[u].clone().unwrap_or_default();
        let fallen_only = state.fallen_only();
        let mut solved_jumpers = Vec::new();
        for (jumper, r) in line.jumpers.iter().zip(jr) {
            let Some(r) = r else { continue };
            match r {
                Ok(j) => solved_jumpers.push(j),
                // Said by the still air's own solve.
                Err(_) if fallen_only => {}
                Err(e) => {
                    let id = format!("jumper {}", jumper.id);
                    if said.insert(id.clone()) {
                        let at = pass.case(&state.describe());
                        out.failed.push(format!("{id} ({at}): {e}"));
                    }
                }
            }
        }
        let (_, fell, _, other_still, jumps) = crate::positions::jumper_paths(&solved_jumpers);
        out.fell.push(fell);
        out.other_still.push(other_still);
        out.jumps.push(jumps);
        let fallen: Vec<JumperShape> = solved_jumpers
            .iter()
            .filter_map(JumperShape::fallen)
            .collect();
        if fallen_only {
            out.jumpers.push(fallen);
            out.shapes.push(Vec::new());
            continue;
        }
        solved_jumpers.extend(fallen);
        out.jumpers.push(solved_jumpers);
        let mut shapes = Vec::new();
        for (section, r) in line.sections.iter().zip(r) {
            let Some(r) = r else { continue };
            match r {
                Ok(s) => shapes.push(s),
                Err(e) => {
                    if said.insert(section.id.clone()) {
                        let at = pass.case(&state.describe());
                        out.failed.push(format!("{} ({at}): {e}", section.id));
                    }
                }
            }
        }
        out.shapes.push(shapes);
    }
    if jumpers && !line.jumpers.is_empty() {
        swaps_between_levels(pass, library, states, &mut out, budget)?;
    }
    Ok(out)
}

/// The jumpers whose shape jumps between the solved pressures of a side of
/// a case ([`crate::jumper_swaps`], 2026-11-17): solved every 10 Pa over
/// that interval alone; their shapes join the jumpers of the case's still
/// air reached falling from that side ([`WindState::fallen_only`], a level
/// of the band — checked with the steps), said in `out.notes`.
fn swaps_between_levels(
    pass: &Pass<'_>,
    library: &ohl_cables::Library,
    states: &[WindState],
    out: &mut Solved,
    budget: &Budget,
) -> Result<(), String> {
    let mut names: Vec<&str> = Vec::new();
    for s in states {
        if s.fallen_only() && !names.contains(&s.name.as_str()) {
            names.push(&s.name);
        }
    }
    for name in names {
        let of: Vec<usize> = (0..states.len())
            .filter(|&k| states[k].name == name)
            .collect();
        let mut solved: Vec<(WindSide, f64)> = vec![(WindSide::Right, 0.0), (WindSide::Left, 0.0)];
        let mut swaps = Vec::new();
        for &k in &of {
            let Some(side) = states[k].side else { continue };
            if !states[k].fallen_only() {
                solved.push((side, states[k].pressure));
            }
            for (id, at) in &out.jumps[k] {
                for &x in at {
                    swaps.push(crate::jumper_swaps::Swap {
                        side,
                        jumper: id.clone(),
                        at: x,
                    });
                }
            }
        }
        // Neighbouring solved pressures whose jumper shapes do not lead to
        // each other.
        let still = of.iter().copied().find(|&k| {
            states[k].side.is_none() && states[k].pressure == 0.0 && !states[k].other_shapes
        });
        let mut pairs: Vec<(WindSide, usize, usize)> = Vec::new();
        for side in [WindSide::Right, WindSide::Left] {
            let mut at: Vec<(f64, usize)> = of
                .iter()
                .copied()
                .filter(|&k| states[k].side == Some(side) && !states[k].fallen_only())
                .map(|k| (states[k].pressure, k))
                .collect();
            if at.is_empty() {
                continue;
            }
            if let Some(s) = still {
                at.push((0.0, s));
            }
            at.sort_by(|a, b| a.0.total_cmp(&b.0));
            for w in at.windows(2) {
                pairs.push((side, w[0].1, w[1].1));
            }
        }
        let found = crate::positions::parallel(pairs.len(), budget, |i| {
            let (side, lo, up) = pairs[i];
            let at = |k: usize| crate::jumper_swaps::Solved {
                pressure: states[k].pressure,
                case: &states[k].case,
                shapes: &out.shapes[k],
                jumpers: &out.jumpers[k],
            };
            Ok(crate::jumper_swaps::cross_swaps(
                pass,
                library,
                side,
                &at(lo),
                &at(up),
            ))
        })?;
        swaps.extend(found.into_iter().flatten());
        let wanted = crate::jumper_swaps::swap_pressures(&solved, &swaps);
        if wanted.is_empty() {
            continue;
        }
        let full = states[of[0]].full;
        let at = |side: WindSide, p: f64| {
            let mut c = of
                .iter()
                .map(|&k| &states[k])
                .find(|s| s.side == Some(side))
                .map_or_else(|| states[of[0]].case.clone(), |s| s.case.clone());
            c.wind_pressure = Stress::from_si(p);
            c
        };
        let more = crate::jumper_swaps::solve_swaps(pass, library, &wanted, full, at, budget)?;
        for m in more {
            let Some(&k) = of
                .iter()
                .find(|&&k| states[k].fallen_only() && states[k].side == Some(m.side))
            else {
                continue;
            };
            for f in &m.failed {
                let name = pass.case(name);
                out.notes.push(format!(
                    "\"{name}\" ({:.0} Pa from the {}, a jumper's band): {f}",
                    m.pressure,
                    m.side.as_str()
                ));
            }
            out.jumpers[k].extend(m.jumpers);
        }
        if let Some(n) = crate::jumper_swaps::swaps_note(&pass.case(name), &wanted) {
            out.notes.push(n);
        }
    }
    Ok(())
}

/// A screen rule's finding in words (decided 2026-10-27: "say it
/// plainly"): the distance in plan between the wire and the point, within
/// the band b — instead of a vertical clearance against a requirement no
/// point can meet.
pub fn screen_text(band: f64, wire: [f64; 3], target: [f64; 3]) -> String {
    let plan = (wire[0] - target[0]).hypot(wire[1] - target[1]);
    format!("{plan:.2} m in plan, within b = {band:.2} m")
}

/// One clearance below its requirement (or the lowest found for a rule).
#[derive(Debug, Clone, PartialEq)]
pub struct ZoneFinding {
    /// Index of the rule.
    pub rule: usize,
    /// Section of the span.
    pub section: String,
    /// Span index in the section.
    pub span: usize,
    /// Clearance found, m.
    pub distance: f64,
    /// Clearance required, m.
    pub required: f64,
    /// Point on the wire.
    pub wire: [f64; 3],
    /// Point of the target.
    pub target: [f64; 3],
    /// LiDAR class of the target (`None`: the ground surface).
    pub class: Option<u8>,
    /// Points too close at any wind position (each counted once); for the
    /// ground, wire pieces too close at the worst one.
    pub count: u64,
    /// The wind position of the lowest clearance (index in the states;
    /// on a swing arc, its case's still air).
    pub state: usize,
    /// On a swing arc: the angle where the clearance is found, degrees
    /// from the downward vertical about the span's attachment axis,
    /// positive to the right looking along the span.
    pub arc: Option<f64>,
    /// A screen rule ([`crate::Rule::screen`]): its band in plan, m — the
    /// finding is a point within it, the required distance no distance
    /// of a code ([`screen_text`]).
    pub band: Option<f64>,
    /// The parameters its wire is under there, where the routes of its section
    /// (of the sections at a jumper's ends) give it several sets and another
    /// one than it is drawn with is the worst
    /// (`docs/theory/route-parameters.md`). None: as drawn.
    pub under: Option<crate::internal_sets::Under>,
}

impl ZoneFinding {
    /// The segment drawn for it in a check of `measure`: (its end at the
    /// wire, its end at the target) — vertically straight above (below)
    /// the target ([`crate::checks::Hit::drawn`]).
    pub fn drawn(&self, measure: Measure) -> ([f64; 3], [f64; 3]) {
        match measure {
            Measure::Vertical => (
                crate::checks::vertical_mark(self.wire, self.target),
                self.target,
            ),
            Measure::Radial => (self.wire, self.target),
        }
    }

    /// Where the wire is: "high wind, 600 of 600 Pa from the left",
    /// "high wind, swing arc at 23° to the right".
    pub fn position(&self, states: &[WindState]) -> String {
        let s = &states[self.state];
        let at = match self.arc {
            Some(a) => format!("{}, swing arc at {}", s.name, arc_angle(a)),
            None => s.describe(),
        };
        self.with_parameters(at)
    }

    /// `at` with the parameters its wire is under ([`ZoneFinding::under`]).
    fn with_parameters(&self, at: String) -> String {
        match &self.under {
            Some(u) => format!("{at}, {}", u.words),
            None => at,
        }
    }

    /// The wind in short: "300 Pa from the right", "no wind", "arc 23° to
    /// the right".
    pub fn wind(&self, states: &[WindState]) -> String {
        let s = &states[self.state];
        let at = match (self.arc, s.side) {
            (Some(a), _) => format!("arc {}", arc_angle(a)),
            (None, Some(_)) => format!("{:.0} Pa {}", s.pressure, s.from()),
            (None, None) if s.other_shapes => "no wind, other shape".into(),
            (None, None) => "no wind".into(),
        };
        self.with_parameters(at)
    }
}

/// "23° to the right", "4° to the left", "0° (hanging)".
pub fn arc_angle(deg: f64) -> String {
    if deg.abs() < 0.5 {
        "0° (hanging)".into()
    } else if deg > 0.0 {
        format!("{deg:.0}° to the right")
    } else {
        format!("{:.0}° to the left", -deg)
    }
}

/// What a check found.
#[derive(Debug, Clone, Default)]
pub struct ZoneReport {
    /// Spans below a requirement, worst (largest shortfall) first.
    pub findings: Vec<ZoneFinding>,
    /// Per rule: the lowest clearance found within reach.
    pub lowest: Vec<Option<ZoneFinding>>,
    /// Points of the rules' classes read.
    pub points: u64,
    /// What was assumed or left out, in words.
    pub notes: Vec<String>,
    /// What was not checked (2026-12-24): rules without their weather
    /// cases, surface or points, spans without ground under them.
    pub not_checked: NotChecked,
    /// Where the time went (measured).
    pub timing: ZoneTiming,
}

/// Where a zone check's time went, measured (2026-10-27: shown after a
/// run, so that the user sees what makes it slow).
#[derive(Debug, Clone, Default)]
pub struct ZoneTiming {
    /// Indexing the wires (and the swing arcs) for the points.
    pub preparing: Duration,
    /// Reading the points (decoding the point cloud, outside the checks).
    pub reading: Duration,
    /// Checking the points, every rule together (wall time).
    pub checking: Duration,
    /// Looking where the wires have no ground under them.
    pub looking: Duration,
    /// Per rule and target: the time (the points': summed over the cores).
    pub parts: Vec<PartTiming>,
}

/// One rule's check of one kind of target, timed.
#[derive(Debug, Clone, PartialEq)]
pub struct PartTiming {
    /// The rule (index in the rules).
    pub rule: usize,
    /// The ground (else the LiDAR points).
    pub ground: bool,
    /// Time spent (the points': summed over the cores).
    pub took: Duration,
    /// The wires checked: every span (and jumper) in every wind state.
    pub wires: usize,
    /// The swing arcs checked.
    pub arcs: usize,
    /// The widest distance in plan from a wire at which a point counts,
    /// m (0 for the ground).
    pub plan: f64,
}

/// What a zone check runs against.
pub struct ZoneTargets<'a> {
    /// The ground surface (of the rules naming none).
    pub ground: Option<&'a Terrain>,
    /// The terrain surfaces the rules name ([`ZoneRule::surface`]), by
    /// name.
    pub surfaces: &'a [(String, &'a Terrain)],
    /// Feeds the points of the classes asked for to the visitor; `None`:
    /// no points.
    #[allow(clippy::type_complexity)]
    pub points:
        Option<&'a mut dyn FnMut(&[u8], &mut dyn FnMut(f64, f64, f64, u8)) -> Result<(), String>>,
    /// Where the point cloud has no points around the wires (none: not
    /// known, nothing said).
    pub gaps: Option<&'a Gaps>,
    /// The structure and section overrides (decided 2026-10-25): a span
    /// takes only the cases its section's and its ends' groups give.
    pub filter: &'a ohl_weather::CaseFilter,
    /// Where the steps are said (none: not said).
    pub progress: Option<&'a crate::zone_progress::ZoneProgress>,
}

/// One rule's check of one kind of target.
struct Part {
    rule: usize,
    def: Rule,
    /// The wires checked: (state, span group) of each.
    meta: Vec<(usize, usize)>,
    wires: Vec<Wire>,
    points: Option<PointCheck>,
    set: Option<WireSet>,
    /// The swing arcs checked (index in the arcs) and their groups.
    arcs: Vec<usize>,
    arc_groups: Vec<usize>,
    arc_points: Option<ArcPointCheck>,
    /// The widest reach in plan of its point check, m
    /// ([`crate::checks::plan_reach`]).
    plan: f64,
}

/// Whether the overrides let span wire `w` (a section's span; a jumper
/// is never left out) take weather case `case`.
fn span_takes(line: &Line, filter: &ohl_weather::CaseFilter, w: &Wire, case: &str) -> bool {
    if filter.is_none() {
        return true;
    }
    match line.sections.iter().find(|s| s.id == w.section) {
        Some(sec) => {
            let end = |k: usize| sec.points.get(k).map_or("", |p| p.structure.as_str());
            filter.takes_span(&sec.id, [end(w.span), end(w.span + 1)], case)
        }
        None => true,
    }
}

/// Checks `rules` in the zone `zone` against the wires of every state
/// (`shapes` and `jumpers`, as [`solve_states`] gives them; `jumpers` may
/// be empty) and the spans' swing arcs `arcs` ([`zone_arcs`]; none: no
/// arc): each span's (and jumper's) lowest clearance over all the
/// states of each rule's cases and their arcs.
#[allow(clippy::too_many_arguments)]
pub fn check_zones(
    line: &Line,
    zone: &Zone,
    rules: &[ZoneRule],
    states: &[WindState],
    shapes: &[Vec<SectionShape>],
    jumpers: &[Vec<JumperShape>],
    arcs: &[ZoneArc],
    targets: ZoneTargets,
    budget: &Budget,
) -> Result<ZoneReport, String> {
    let run = budget.start();
    let begun = Instant::now();
    let mut report = ZoneReport {
        lowest: vec![None; rules.len()],
        notes: vec![crate::rigid_structures(line)],
        ..ZoneReport::default()
    };
    let wires: Vec<Vec<Wire>> = shapes
        .iter()
        .enumerate()
        .map(|(k, s)| wires_of(line, s, jumpers.get(k).map_or(&[][..], Vec::as_slice)))
        .collect();
    let mut groups: HashMap<(String, usize), usize> = HashMap::new();
    let mut spans: Vec<(String, usize)> = Vec::new();
    let mut group = |w: &Wire| -> usize {
        let key = (w.section.clone(), w.span);
        *groups.entry(key.clone()).or_insert_with(|| {
            spans.push(key);
            spans.len() - 1
        })
    };
    let mut parts: Vec<Part> = Vec::new();
    for (k, rule) in rules.iter().enumerate() {
        // Checked by another calculation ([`crate::calculation::only_zone`]).
        if rule.cases == [crate::calculation::NO_CASE] {
            continue;
        }
        if rule.classes.is_empty() && !rule.ground {
            report
                .notes
                .push(format!("\"{}\": no class and no ground ticked", rule.name));
            continue;
        }
        // (The swing band's levels: for the band only.)
        let used: Vec<usize> = (0..states.len())
            .filter(|&s| !states[s].band_only && rule.applies(&states[s].name))
            .collect();
        if used.is_empty() {
            report
                .not_checked
                .rule(&rule.name, Why::NoCase(rule.cases.clone()));
            continue;
        }
        for def in rule.to_rules(zone) {
            let mut meta = Vec::new();
            let mut ws = Vec::new();
            for &s in &used {
                for w in checked_parts(&def, &wires[s]) {
                    if w.points.len() < 2 {
                        continue;
                    }
                    if !span_takes(line, targets.filter, &w, &states[s].name) {
                        continue;
                    }
                    // A requirement by voltage reaches every wire checked
                    // (else an error before any check, as `ohl line`).
                    if let Err(e) = rule.distance.at(w.kv().unwrap_or(0.0)) {
                        return Err(format!("rule \"{}\": {e}", rule.name));
                    }
                    meta.push((s, group(&w)));
                    ws.push(w);
                }
            }
            if ws.is_empty() {
                report
                    .notes
                    .push(crate::no_wire(&rule.name, rule.wires, &rule.voltages));
                continue;
            }
            let arc_items: Vec<usize> = arcs_of_rule(&def, arcs, &used)
                .into_iter()
                .filter(|&a| {
                    span_takes(
                        line,
                        targets.filter,
                        &arcs[a].wire,
                        &states[arcs[a].state].name,
                    )
                })
                .collect();
            let arc_groups = arc_items.iter().map(|&a| group(&arcs[a].wire)).collect();
            parts.push(Part {
                rule: k,
                def,
                meta,
                wires: ws,
                points: None,
                set: None,
                arcs: arc_items,
                arc_groups,
                arc_points: None,
                plan: 0.0,
            });
        }
    }
    // Vertical point rules that cannot see a wire beside a tall object
    // (2026-11-11), once per rule.
    let point_defs: Vec<(&Rule, Vec<u8>)> = parts
        .iter()
        .filter_map(|p| match &p.def.target {
            Target::Points { classes, .. } => Some((&p.def, classes.clone())),
            _ => None,
        })
        .collect();
    report.notes.extend(crate::rules::beside_notes(&point_defs));
    drop(point_defs);
    // Ignore LiDAR points farther than below what a rule needs (decided
    // 2026-12-06): NOT ON THE SAFE SIDE, said once with the largest need.
    if targets.points.is_some()
        && let Some(search) = zone.search
    {
        let mut short: Option<(f64, &str)> = None;
        for p in &parts {
            if !matches!(p.def.target, Target::Points { .. }) {
                continue;
            }
            let wires = p.wires.iter().chain(p.arcs.iter().map(|&a| &arcs[a].wire));
            for w in wires {
                let needed = search_needed(&p.def, &w.required(&p.def));
                if needed > search && short.is_none_or(|s| needed > s.0) {
                    short = Some((needed, p.def.name.as_str()));
                }
            }
        }
        if let Some((needed, name)) = short {
            report.notes.push(search_note(search, needed, name));
        }
    }
    let groups_n = spans.len();
    // Points: one pass for every point rule.
    let mut wanted = [false; 256];
    for p in &parts {
        if let Target::Points { classes, .. } = &p.def.target {
            for c in classes {
                wanted[*c as usize] = true;
            }
        }
    }
    // Each part's index of its wires (and arcs), the parts spread over the
    // cores (2026-10-27: tens of seconds on one with a preset's rules).
    let index = |p: &mut Part| {
        let Target::Points { classes, .. } = &p.def.target else {
            return;
        };
        // The index reaches the zone's edge too, not beyond the search
        // distance.
        // The largest requirement of its wires (by their voltages).
        let largest = p
            .wires
            .iter()
            .map(|w| w.required(&p.def).largest())
            .fold(0.0, f64::max);
        // The widest band (a screen's by the wires' voltages).
        let band = p
            .wires
            .iter()
            .filter_map(|w| w.required(&p.def).band)
            .fold(p.def.vertical_band, f64::max);
        let reach = (largest + p.def.search_margin)
            .max(band)
            .min(zone.search.unwrap_or(f64::INFINITY));
        let mut group: Vec<usize> = p.meta.iter().map(|m| m.1).collect();
        // A span's pieces in every state together: passed over as one
        // where out of reach.
        // Each wire's segments listed only as far in plan as a point can
        // count (a screen: its band, not its 1000 m; 2026-10-27).
        let measures = [p.def.vertical.is_some(), p.def.radial.is_some()];
        let plan: Vec<f64> = p
            .wires
            .iter()
            .map(|w| crate::checks::plan_reach(&p.def, w, reach, measures))
            .collect();
        p.plan = plan.iter().copied().fold(0.0, f64::max);
        let set = WireSet::within(p.wires.clone(), reach, Some(&group), &plan);
        // Room for the arcs' groups too.
        group.extend(p.arc_groups.iter().copied());
        p.points = Some(
            PointCheck::new(&p.def, classes, &set)
                .only(p.def.vertical.is_some(), p.def.radial.is_some())
                .grouped(group),
        );
        p.set = Some(set);
        if !p.arcs.is_empty() {
            p.arc_points = Some(ArcPointCheck::new(
                &p.def,
                arcs,
                p.arcs.clone(),
                p.arc_groups.clone(),
                reach,
            ));
        }
    };
    let progress = targets.progress;
    let say = |step: crate::zone_progress::Step, total: usize| {
        if let Some(p) = progress {
            p.begin(step, total as u64);
        }
    };
    let tick = |n: usize| {
        if let Some(p) = progress {
            p.add(n as u64);
        }
    };
    say(crate::zone_progress::Step::Indexing, parts.len());
    let next = AtomicUsize::new(0);
    let slots: Vec<Mutex<&mut Part>> = parts.iter_mut().map(Mutex::new).collect();
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(slots.len())
        .max(1);
    // Stopped (Stop, the time limit): between the parts.
    let stopped = AtomicBool::new(false);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some(slot) = slots.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if stopped.load(Ordering::Relaxed) || run.check().is_err() {
                        stopped.store(true, Ordering::Relaxed);
                        return;
                    }
                    index(&mut slot.lock().expect("not poisoned"));
                    tick(1);
                }
            });
        }
    });
    drop(slots);
    run.check().map_err(|e| format!("indexing the wires {e}"))?;
    report.timing.preparing = begun.elapsed();
    let have_points = targets.points.is_some();
    let classes: Vec<u8> = (0..=255u8).filter(|c| wanted[*c as usize]).collect();
    if !classes.is_empty() {
        match targets.points {
            None => {
                for p in &parts {
                    if matches!(p.def.target, Target::Points { .. }) {
                        report.not_checked.rule(&rules[p.rule].name, Why::NoPoints);
                    }
                }
            }
            Some(feed) => {
                let mut n = 0u64;
                // In blocks, worked out on every core and applied in the
                // points' order: the results of one point at a time.
                let mut block: Vec<([f64; 3], u8)> = Vec::with_capacity(BLOCK);
                let mut spent = vec![Duration::ZERO; parts.len()];
                let mut checking = Duration::ZERO;
                let started = Instant::now();
                // The point reader counts this step (the points of the
                // blocks read).
                say(crate::zone_progress::Step::Points, 0);
                // Stop and the time limit: before each block of points and
                // within it every few thousand points (2026-11-04: Stop
                // did nothing while the points were checked); the points
                // read after are passed over, the reader stopping at its
                // next batch.
                let mut stop = false;
                feed(&classes, &mut |x, y, z, c| {
                    if stop {
                        return;
                    }
                    n += 1;
                    block.push(([x, y, z], c));
                    if block.len() == BLOCK {
                        let t = Instant::now();
                        stop = !check_block(&mut parts, arcs, &block, &mut spent, &run);
                        checking += t.elapsed();
                        block.clear();
                    }
                })?;
                let t = Instant::now();
                if !stop {
                    stop = !check_block(&mut parts, arcs, &block, &mut spent, &run);
                }
                checking += t.elapsed();
                if stop {
                    run.check()
                        .map_err(|e| format!("checking the points {e}"))?;
                }
                report.points = n;
                report.timing.reading = started.elapsed().saturating_sub(checking);
                report.timing.checking = checking;
                for (p, took) in parts.iter().zip(spent) {
                    if p.points.is_some() {
                        report.timing.parts.push(PartTiming {
                            rule: p.rule,
                            ground: false,
                            took,
                            wires: p.wires.len(),
                            arcs: p.arcs.len(),
                            plan: p.plan,
                        });
                    }
                }
            }
        }
    }
    run.check()
        .map_err(|e| format!("checking the clearances {e}"))?;
    let vertical = zone.measure == Measure::Vertical;
    let mut findings: Vec<ZoneFinding> = Vec::new();
    // The ground's step: every wire of the ground rules and every line
    // of their swing arcs' boundaries (an arc is some hundreds).
    let ground_work: usize = parts
        .iter()
        .filter(|p| !matches!(p.def.target, Target::Points { .. }))
        .filter(|p| ground_of(&p.def.surface, targets.ground, targets.surfaces).is_some())
        .map(|p| {
            p.wires.len()
                + p.arcs
                    .iter()
                    .map(|&a| crate::zone_arc::arc_ground_lines(&arcs[a]))
                    .sum::<usize>()
        })
        .sum();
    if ground_work > 0 {
        say(crate::zone_progress::Step::Ground, ground_work);
    }
    // Where the ground rules' wires have no ground under them (2026-12-24):
    // a look of its own, the search below cannot tell it from far ground.
    let started = Instant::now();
    let mut looked: Vec<(&Part, Vec<Wire>, Vec<SpanWithout>)> = Vec::new();
    for p in &parts {
        // The swing arcs: their band's levels between the blowouts too.
        let between = || -> Vec<Wire> {
            if p.arcs.is_empty() {
                return Vec::new();
            }
            (0..states.len())
                .filter(|&s| states[s].band_only && rules[p.rule].applies(&states[s].name))
                .flat_map(|s| checked_parts(&p.def, &wires[s]))
                .collect()
        };
        // An arc is wider than the wires in it by at most its band's margin.
        let margin = p.arcs.iter().map(|&a| arcs[a].arc.margin());
        let margin = margin.fold(0.0, f64::max);
        if matches!(p.def.target, Target::Points { .. }) {
            // Where the points end beside them nearer than the rule looks
            // (2026-12-26).
            if let Some(gaps) = targets.gaps.filter(|_| have_points) {
                let between = between();
                let needed: Vec<(&Wire, f64)> = (p.wires.iter().chain(&between))
                    .map(|w| (w, crate::reach::points_needed(&p.def, w) + margin))
                    .collect();
                let ends = crate::not_checked::scan_ends_beside(&needed, gaps, budget)
                    .map_err(|e| format!("looking for where the points end {e}"))?;
                report.not_checked.scan_ends(&rules[p.rule].name, &ends);
            }
            continue;
        }
        let Some(ground) = ground_of(&p.def.surface, targets.ground, targets.surfaces) else {
            continue;
        };
        let name = p.def.surface.as_ref();
        let name = name.map_or(String::new(), |n| format!(" \"{n}\""));
        let none = (ground.no_heights() > 0).then(|| {
            format!(
                "{}: there is no ground there",
                ohl_terrain::no_height_words(ground.no_heights())
            )
        });
        let two = (ground.doubled() > 0).then(|| ohl_terrain::doubled_words(ground.doubled()));
        for what in none.into_iter().chain(two) {
            let note = format!("ground{name}: {what}");
            if !report.notes.contains(&note) {
                report.notes.push(note);
            }
        }
        let between = between();
        // The same wires over the same surface as a rule before: its answer.
        let known = looked
            .iter()
            .find(|(q, b, _)| q.def.surface == p.def.surface && q.wires == p.wires && *b == between)
            .map(|(_, _, spans)| spans.clone());
        let spans = match known {
            Some(s) => s,
            None => crate::not_checked::without_ground(
                &p.wires.iter().chain(&between).collect::<Vec<_>>(),
                ground,
                budget,
            )
            .map_err(|e| format!("looking for the ground {e}"))?,
        };
        report
            .not_checked
            .ground_missing(&rules[p.rule].name, &spans);
        // Where it ends beside them nearer than the rule needs it
        // (2026-12-26).
        let needed: Vec<(&Wire, Option<f64>)> = p
            .wires
            .iter()
            .chain(&between)
            .map(|w| {
                (
                    w,
                    crate::reach::ground_needed(&p.def, w).map(|d| d + margin),
                )
            })
            .collect();
        let ends = crate::not_checked::ground_ends_beside(&needed, &spans, ground, budget)
            .map_err(|e| format!("looking for the ground {e}"))?;
        report.not_checked.ground_ends(&rules[p.rule].name, &ends);
        looked.push((p, between, spans));
    }
    drop(looked);
    report.timing.looking = started.elapsed();
    // The highest ground per cell, made once per surface for every rule.
    let mut tops: Vec<(Option<String>, GroundMax)> = Vec::new();
    for p in &parts {
        // (result, state, group, arc index) of every wire and arc.
        type Entry = (WireResult, usize, usize, Option<usize>);
        let (results, counts): (Vec<Entry>, Option<&[[u64; 2]]>) = match (&p.def.target, &p.points)
        {
            (Target::Points { .. }, Some(check)) if have_points => {
                let mut all: Vec<Entry> = check
                    .results
                    .iter()
                    .zip(&p.meta)
                    .map(|(r, &(s, g))| (r.clone(), s, g, None))
                    .collect();
                if let Some(a) = &p.arc_points {
                    for (k, r) in a.results.iter().enumerate() {
                        let arc = a.items[k];
                        all.push((r.clone(), arcs[arc].state, a.groups[k], Some(arc)));
                    }
                }
                (all, Some(&check.group_violations))
            }
            (Target::Points { .. }, _) => continue,
            _ => match ground_of(&p.def.surface, targets.ground, targets.surfaces) {
                Some(ground) => {
                    let k = match tops.iter().position(|(n, _)| *n == p.def.surface) {
                        Some(k) => k,
                        None => {
                            tops.push((p.def.surface.clone(), GroundMax::new(ground)));
                            tops.len() - 1
                        }
                    };
                    let top = &tops[k].1;
                    // A span's positions in its states with a shared bound:
                    // only the span's lowest and counts are reported
                    // (decided 2026-10-26).
                    let group: Vec<usize> = p.meta.iter().map(|m| m.1).collect();
                    let started = Instant::now();
                    let stop = || run.check().is_err();
                    let mut all: Vec<Entry> = crate::checks::ground_check_grouped_with(
                        &p.def, &p.wires, &group, ground, top, &stop, &tick,
                    )
                    .ok_or_else(|| stopped_text("checking the ground", &run))?
                    .into_iter()
                    .zip(&p.meta)
                    .map(|(r, &(s, g))| (r, s, g, None))
                    .collect();
                    let found = crate::positions::parallel(p.arcs.len(), budget, |k| {
                        arc_ground(&p.def, &arcs[p.arcs[k]], ground, top, &stop, &tick)
                            .ok_or_else(|| stopped_text("checking the swing arcs", &run))
                    })
                    .map_err(|e| format!("checking the clearances {e}"))?;
                    for ((&arc, &g), r) in p.arcs.iter().zip(&p.arc_groups).zip(found) {
                        all.push((r, arcs[arc].state, g, Some(arc)));
                    }
                    report.timing.parts.push(PartTiming {
                        rule: p.rule,
                        ground: true,
                        took: started.elapsed(),
                        wires: p.wires.len(),
                        arcs: p.arcs.len(),
                        plan: 0.0,
                    });
                    (all, None)
                }
                None => {
                    report
                        .not_checked
                        .rule(&rules[p.rule].name, Why::no_ground(&p.def.surface));
                    continue;
                }
            },
        };
        run.check()
            .map_err(|e| format!("checking the clearances {e}"))?;
        // The lowest per span over the states, and the count.
        // (hit, state, the wire's requirement: a span's wires are of one
        // section, one voltage)
        // (hit, state, requirement, arc) of each span.
        type Lowest = Option<(Hit, usize, f64, Option<usize>)>;
        let mut best: Vec<Lowest> = vec![None; groups_n];
        let mut ground_counts = vec![0u64; groups_n];
        // A screen's band in plan per span (its wires' voltage).
        let mut bands: Vec<Option<f64>> = vec![None; groups_n];
        for (r, state, g, arc) in &results {
            let (state, g, arc) = (*state, *g, *arc);
            if vertical && r.required.band.is_some() {
                bands[g] = r.required.band;
            }
            let (hit, n, required) = if vertical {
                (r.vertical, r.vertical_violations, r.required.vertical)
            } else {
                (r.radial, r.radial_violations, r.required.radial)
            };
            let required = required.unwrap_or(0.0);
            ground_counts[g] = ground_counts[g].max(n);
            if let Some(h) = hit
                && best[g].is_none_or(|(b, ..)| h.distance < b.distance)
            {
                best[g] = Some((h, state, required, arc));
            }
        }
        for (g, b) in best.into_iter().enumerate() {
            let Some((hit, state, required, arc)) = b else {
                continue;
            };
            let count = match counts {
                Some(c) => c.get(g).map_or(0, |v| v[usize::from(!vertical)]),
                None => ground_counts[g],
            };
            let f = ZoneFinding {
                rule: p.rule,
                section: spans[g].0.clone(),
                span: spans[g].1,
                distance: hit.distance,
                required,
                wire: hit.wire,
                target: hit.target,
                class: hit.class,
                count: count.max(1),
                state,
                arc: arc.map(|a| arcs[a].arc.angle_of(hit.wire).to_degrees()),
                band: bands[g],
                under: None,
            };
            let low = &mut report.lowest[p.rule];
            if low.as_ref().is_none_or(|l| f.distance < l.distance) {
                *low = Some(f.clone());
            }
            if f.distance < required {
                findings.push(f);
            }
        }
    }
    findings.sort_by(|a, b| (a.distance - a.required).total_cmp(&(b.distance - b.required)));
    report.findings = findings;
    Ok(report)
}

/// Points worked out together on every core.
const BLOCK: usize = 1 << 16;

/// Points worked out between two looks at Stop and the time limit, per
/// core.
const STOP_EVERY: usize = 2048;

/// Why `run` stopped, after `what` ("checking the ground stopped after
/// the time limit …").
fn stopped_text(what: &str, run: &ohl_core::budget::Run<'_>) -> String {
    match run.check() {
        Err(e) => format!("{what} {e}"),
        Ok(()) => format!("{what} stopped"),
    }
}

/// Checks a block of points against every part, in one pass (decided
/// 2026-10-27): each core takes a stretch of the block and works it out
/// for every part — every rule and measure, with the wires of every wind
/// state ([`PointCheck::eval`], [`ArcPointCheck::eval`]) — from the
/// results so far; then each part's events are applied in the points'
/// order: the results, the counts and the first of equal clearances as
/// one point at a time gives them. `spent` adds each part's time (summed
/// over the cores). False, and nothing applied, when `run` stopped
/// (looked at every [`STOP_EVERY`] points on each core).
fn check_block(
    parts: &mut [Part],
    arcs: &[ZoneArc],
    block: &[([f64; 3], u8)],
    spent: &mut [Duration],
    run: &ohl_core::budget::Run<'_>,
) -> bool {
    if block.is_empty() {
        return true;
    }
    if run.check().is_err() {
        return false;
    }
    let halted = AtomicBool::new(false);
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(block.len().div_ceil(1024))
        .max(1);
    let size = block.len().div_ceil(threads);
    /// One stretch's events for one part: per point, whether it was taken
    /// and where its wire and arc events end.
    struct Stretch {
        taken: Vec<bool>,
        wire_end: Vec<usize>,
        arc_end: Vec<usize>,
        wire: Vec<PointEvent>,
        arc: Vec<PointEvent>,
        /// The counts (added up in any order).
        tally: Tally,
        /// Time spent on it.
        took: Duration,
    }
    // Per stretch (core), per part.
    let stretches: Vec<Vec<Option<Stretch>>> = {
        let parts = &*parts;
        let halted = &halted;
        std::thread::scope(|s| {
            let handles: Vec<_> = block
                .chunks(size)
                .enumerate()
                .map(|(k, chunk)| {
                    s.spawn(move || {
                        parts
                            .iter()
                            .map(|p| {
                                let (Some(check), Some(set)) = (p.points.as_ref(), p.set.as_ref())
                                else {
                                    return None;
                                };
                                let started = Instant::now();
                                let arc_check = p.arc_points.as_ref();
                                // The points' numbers, above every one before.
                                let first = check.offered + (k * size) as u64;
                                let mut best = check.best.clone();
                                let mut arc_best =
                                    arc_check.map(|a| a.best.clone()).unwrap_or_default();
                                let mut out = Stretch {
                                    taken: Vec::with_capacity(chunk.len()),
                                    wire_end: Vec::with_capacity(chunk.len()),
                                    arc_end: Vec::with_capacity(chunk.len()),
                                    wire: Vec::new(),
                                    arc: Vec::new(),
                                    tally: Tally::new(check.best.len(), check.groups()),
                                    took: Duration::ZERO,
                                };
                                for (i, &(q, c)) in chunk.iter().enumerate() {
                                    if i % STOP_EVERY == STOP_EVERY - 1
                                        && (halted.load(Ordering::Relaxed) || run.check().is_err())
                                    {
                                        halted.store(true, Ordering::Relaxed);
                                        break;
                                    }
                                    let stamp = first + i as u64 + 1;
                                    let taken = check.eval(
                                        set,
                                        &mut best,
                                        Some(&mut out.tally),
                                        stamp,
                                        q[0],
                                        q[1],
                                        q[2],
                                        c,
                                        &mut out.wire,
                                    );
                                    if taken && let Some(a) = arc_check {
                                        a.eval(
                                            arcs,
                                            &mut arc_best,
                                            Some(&mut out.tally),
                                            stamp,
                                            q,
                                            c,
                                            &mut out.arc,
                                        );
                                    }
                                    out.taken.push(taken);
                                    out.wire_end.push(out.wire.len());
                                    out.arc_end.push(out.arc.len());
                                }
                                out.took = started.elapsed();
                                Some(out)
                            })
                            .collect()
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("a point check thread"))
                .collect()
        })
    };
    if halted.load(Ordering::Relaxed) {
        return false;
    }
    for (n, p) in parts.iter_mut().enumerate() {
        let Some(check) = p.points.as_mut() else {
            continue;
        };
        if p.set.is_none() {
            continue;
        }
        check.offered += block.len() as u64;
        let mut arc_check = p.arc_points.as_mut();
        for st in stretches.iter().filter_map(|per| per[n].as_ref()) {
            let (mut w0, mut a0) = (0, 0);
            for k in 0..st.taken.len() {
                let (w1, a1) = (st.wire_end[k], st.arc_end[k]);
                if st.taken[k] {
                    check.apply(&st.wire[w0..w1]);
                    if let Some(a) = arc_check.as_deref_mut() {
                        a.apply(&st.arc[a0..a1], check);
                    }
                }
                (w0, a0) = (w1, a1);
            }
            check.take_tally(&st.tally);
            if let Some(t) = spent.get_mut(n) {
                *t += st.took;
            }
        }
    }
    true
}

/// A rule's voltages in words: "any voltage", "220 kV", "110 or 220 kV".
pub fn voltages_text(voltages: &[f64]) -> String {
    match voltages {
        [] => "any voltage".into(),
        [v] => format!("{v} kV"),
        [first @ .., last] => format!(
            "{} or {last} kV",
            first
                .iter()
                .map(f64::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// How far from a wire the LiDAR points of point rule `rule` must be read
/// for every point that can break it to be compared, m, with `required`
/// what the rule asks of the wire ([`Wire::required`]): its largest
/// distance (a screen: every height, [`crate::rules::SCREEN_DISTANCE`])
/// and, measured vertically, the zone's half width in plan (a screen's
/// band) — the reach of [`check_zones`] without the search margin, which
/// only adds points that cannot break the rule.
pub fn search_needed(rule: &Rule, required: &crate::rules::Required) -> f64 {
    let mut needed = required.largest();
    if rule.vertical.is_some() {
        needed = needed.max(required.band.unwrap_or(rule.vertical_band));
    }
    needed
}

/// A length in metres as the notes write it: at most two decimals,
/// trailing zeros left out ("30", "12.5", "7.33").
fn metres(x: f64) -> String {
    let t = format!("{x:.2}");
    t.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// What the window and the results say when **Ignore LiDAR points farther
/// than** (`search`, m) is below what rule `name` needs (`needed`, m:
/// [`search_needed`]; decided 2026-12-06): NOT ON THE SAFE SIDE, the
/// points between the two distances are not compared. The setting is kept
/// as the user gave it.
pub fn search_note(search: f64, needed: f64, name: &str) -> String {
    // Rounded up: the distance that covers it.
    let cover = (needed * 100.0 - 1e-6).ceil() / 100.0;
    let screen = if needed >= crate::rules::SCREEN_DISTANCE {
        " (a screen: every point of its band at any height)"
    } else {
        ""
    };
    format!(
        "NOT ON THE SAFE SIDE: LiDAR points farther than {} m from the wires ignored, below the \
         {} m that \"{name}\"{screen} asks: the points between {} m and {} m from the wires are \
         not compared, so a nearer obstacle there is not reported. Set Ignore LiDAR points \
         farther than to at least {} m, or untick it.",
        metres(search),
        metres(needed),
        metres(search),
        metres(needed),
        metres(cover)
    )
}

/// The highest point of `line`'s structures, m (their origins, points and
/// wire points; 0 without any): where a rule's altitude term is largest —
/// for the window's warning before a run ([`search_short`]; a run takes
/// each wire's own highest point).
pub fn line_top(line: &Line) -> f64 {
    line.structures
        .iter()
        .flat_map(|s| {
            std::iter::once(s.position[2])
                .chain(s.points.iter().map(|p| p.position[2]))
                .chain(s.wires.iter().map(|w| w.position[2]))
        })
        .fold(None, |a: Option<f64>, z| Some(a.map_or(z, |a| a.max(z))))
        .unwrap_or(0.0)
}

/// Whether the window's **Ignore LiDAR points farther than** is below what
/// a point rule of `rules` needs ([`search_needed`] at the line's
/// `voltages` and the height `top`, m: [`line_top`]): the largest need and
/// its rule's name, else `None` (no distance set, or every need within
/// it). Said beside the setting before Run ([`search_note`]).
pub fn search_short(
    zone: &Zone,
    rules: &[ZoneRule],
    voltages: &[f64],
    top: f64,
) -> Option<(f64, String)> {
    let search = zone.search?;
    let kvs: Vec<f64> = if voltages.is_empty() {
        vec![0.0]
    } else {
        voltages.to_vec()
    };
    let mut short: Option<(f64, String)> = None;
    for rule in rules.iter().filter(|r| !r.classes.is_empty()) {
        for def in rule.to_rules(zone) {
            if !matches!(def.target, Target::Points { .. }) {
                continue;
            }
            for &kv in &kvs {
                if !def.checks_voltage(Some(kv)) {
                    continue;
                }
                let needed = search_needed(&def, &def.required(Some(kv), top));
                if needed > search && short.as_ref().is_none_or(|s| needed > s.0) {
                    short = Some((needed, def.name.clone()));
                }
            }
        }
    }
    short
}

/// Whether a rule checks jumpers.
pub fn jumpers_needed(rules: &[ZoneRule]) -> bool {
    rules.iter().any(|r| r.wires != Wires::Sections)
}

/// The sections the rules check: those of the voltages asked for (every
/// section when a rule takes any voltage).
pub fn sections_needed(line: &Line, rules: &[ZoneRule]) -> Vec<String> {
    let potentials = line.potentials().unwrap_or_default();
    line.sections
        .iter()
        .filter(|s| {
            let kv = potentials
                .get(&s.id)
                .copied()
                .flatten()
                .map_or(0.0, |p| p.nominal_kv);
            rules
                .iter()
                .any(|r| r.voltages.is_empty() || r.voltages.iter().any(|v| (v - kv).abs() < 1e-6))
        })
        .map(|s| s.id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_core::units::Temperature;
    use std::path::Path;

    fn example() -> (Line, ohl_cables::Library) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let line =
            Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        (line, library)
    }

    /// The sections that fail are said once each, by their id (2026-12-14):
    /// a section whose id begins another's ("S1", "S10") is said too —
    /// until then a failed "S10" hid a failed "S1" (its id searched as the
    /// beginning of the words said).
    #[test]
    fn every_failed_section_is_said_once() {
        let (mut line, library) = example();
        let mut s10 = line.sections[0].clone();
        s10.id = "S10".into();
        for s in [&mut s10, &mut line.sections[0]] {
            s.cable = "no such wire".into();
        }
        line.sections.insert(0, s10);
        let states = wind_states(
            &[
                WeatherCase::still("still", Temperature::from_celsius(15.0)),
                windy(300.0),
            ],
            |_| true,
            &Default::default(),
        );
        assert!(states.len() > 1);
        let done = AtomicUsize::new(0);
        let solved =
            solve_states(&line, &library, &states, &[], false, &Budget::new(), &done).unwrap();
        let ids: Vec<&str> = solved
            .failed
            .iter()
            .map(|f| f.split(' ').next().unwrap())
            .collect();
        assert_eq!(ids, ["S10", "S1"], "{:?}", solved.failed);
    }

    /// With some of the sections asked for, the jumpers solved are those
    /// whose every section is solved, whatever way they are found.
    #[test]
    fn the_jumpers_of_the_sections_asked_for_are_solved() {
        let (line, library) = example();
        assert!(!line.jumpers.is_empty());
        let states = wind_states(
            &[WeatherCase::still("calm", Temperature::from_celsius(15.0))],
            |_| true,
            &WindSteps::default(),
        );
        let (mut some, mut left_out) = (false, false);
        for half in 0..4 {
            let asked: Vec<String> = line
                .sections
                .iter()
                .enumerate()
                .filter(|(k, _)| k % 4 != half)
                .map(|(_, s)| s.id.clone())
                .collect();
            let solved = solve_states(
                &line,
                &library,
                &states,
                &asked,
                true,
                &Budget::new(),
                &AtomicUsize::new(0),
            )
            .unwrap();
            let on: Vec<&str> = solved.shapes[0]
                .iter()
                .map(|s| s.section.as_str())
                .collect();
            let expected: Vec<&str> = line
                .jumpers
                .iter()
                .filter(|j| {
                    [&j.from, &j.to].into_iter().all(|end| match end {
                        ohl_line::JumperEnd::Wire(at) => line
                            .sections
                            .iter()
                            .filter(|s| s.points.contains(at))
                            .all(|s| on.contains(&s.id.as_str())),
                        ohl_line::JumperEnd::Tap { tap } => line
                            .tap_section(tap, 0)
                            .is_none_or(|s| on.contains(&s.id.as_str())),
                    })
                })
                .map(|j| j.id.as_str())
                .collect();
            let got: Vec<&str> = solved.jumpers[0]
                .iter()
                .map(|j| j.jumper.as_str())
                .collect();
            assert_eq!(got, expected, "{asked:?}");
            some |= !got.is_empty();
            left_out |= got.len() < line.jumpers.len();
        }
        assert!(some && left_out);
    }

    /// A windy case: 15 °C, `pa` Pa.
    fn windy(pa: f64) -> WeatherCase {
        let mut c = WeatherCase::still("wind", Temperature::from_celsius(15.0));
        c.wind_pressure = Stress::from_si(pa);
        c
    }

    fn rule(distance: f64, classes: &[u8]) -> ZoneRule {
        ZoneRule {
            altitude: None,
            name: "r".into(),
            voltages: Vec::new(),
            cases: Vec::new(),
            distance: Requirement::Fixed(distance),
            classes: classes.to_vec(),
            ground: false,
            surface: None,
            wires: Wires::Both,
            width: None,
            screen: false,
            to_ground: crate::rules::ToGround::ByTerrain,
            calculation: None,
        }
    }

    /// Solves and checks `rules` against `points` ([x, y, z], class 5).
    fn check(
        zone: &Zone,
        rules: &[ZoneRule],
        cases: &[WeatherCase],
        wind: &WindSteps,
        points: &[[f64; 3]],
    ) -> (Vec<WindState>, ZoneReport) {
        let (line, library) = example();
        let states = wind_states(cases, |_| true, wind);
        let budget = Budget::new();
        let solved = solve_states(
            &line,
            &library,
            &states,
            &sections_needed(&line, rules),
            jumpers_needed(rules),
            &budget,
            &AtomicUsize::new(0),
        )
        .unwrap();
        // Taut jumpers in strong wind are reported, the sections solve.
        assert!(
            solved.failed.iter().all(|f| f.starts_with("jumper ")),
            "{:?}",
            solved.failed
        );
        let mut feed = |classes: &[u8], visit: &mut dyn FnMut(f64, f64, f64, u8)| {
            if classes.contains(&5) {
                for p in points {
                    visit(p[0], p[1], p[2], 5);
                }
            }
            Ok(())
        };
        let report = check_zones(
            &line,
            zone,
            rules,
            &states,
            &solved.shapes,
            &solved.jumpers,
            &[],
            ZoneTargets {
                gaps: None,
                ground: None,
                surfaces: &[],
                points: Some(&mut feed),
                filter: &Default::default(),
                progress: None,
            },
            &budget,
        )
        .unwrap();
        // The structures rigid in the wire solve: said with every report.
        assert!(report.notes.iter().any(|n| n == crate::RIGID_STRUCTURES));
        (states, report)
    }

    /// The finding of S1's first span.
    fn s1(report: &ZoneReport) -> Option<&ZoneFinding> {
        report
            .findings
            .iter()
            .find(|f| (f.section.as_str(), f.span) == ("S1", 0))
    }

    /// The middle of S1's first span in `case`.
    fn s1_middle(case: &WeatherCase) -> [f64; 3] {
        let (line, library) = example();
        let s = &line.sections[0];
        ohl_line::solve::solve_one(&line, s, &library, case)
            .unwrap()
            .spans[0]
            .mid_point
    }

    /// `n` invented points (a fixed sequence) over the example line's
    /// spans, ±30 m beside, from 470 m to 40 m above it, classes 5 and 6.
    fn scattered(n: usize) -> Vec<([f64; 3], u8)> {
        let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        (0..n)
            .map(|_| {
                let p = [
                    -50.0 + next() * 1400.0,
                    -60.0 + next() * 600.0,
                    470.0 + next() * 70.0,
                ];
                (p, 5 + (next() * 2.0) as u8)
            })
            .collect()
    }

    /// Ignore LiDAR points farther than below a rule's distance (decided
    /// 2026-12-06): the results' NOT ON THE SAFE SIDE note just below the
    /// rule's 5 m, none at 5 m exactly nor without a distance, radially
    /// and vertically; vertically a zone wider than the distance counts
    /// too; the window's warning before Run by the same boundary (the
    /// altitude term at the line's highest point); the setting kept.
    #[test]
    fn search_distance_below_a_rules_distance() {
        let still = WeatherCase::still("still", Temperature::from_celsius(15.0));
        let m = s1_middle(&still);
        let under = [m[0], m[1], m[2] - 3.0];
        let wind = WindSteps::default();
        let rules = [rule(5.0, &[5])];
        let notes = |zone: Zone| -> Vec<String> {
            let (_, r) = check(&zone, &rules, std::slice::from_ref(&still), &wind, &[under]);
            r.notes
                .into_iter()
                .filter(|n| n.contains("LiDAR points farther than"))
                .collect()
        };
        assert_eq!(
            search_note(4.99, 5.0, "r"),
            "NOT ON THE SAFE SIDE: LiDAR points farther than 4.99 m from the wires ignored, \
             below the 5 m that \"r\" asks: the points between 4.99 m and 5 m from the wires \
             are not compared, so a nearer obstacle there is not reported. Set Ignore LiDAR \
             points farther than to at least 5 m, or untick it."
        );
        let (line, _) = example();
        let voltages = line_voltages(&line);
        let top = line_top(&line);
        assert!(top > 400.0, "{top}");
        for measure in [Measure::Radial, Measure::Vertical] {
            let at = |search| Zone {
                search,
                ..Zone::new(measure)
            };
            assert!(notes(at(None)).is_empty());
            assert!(notes(at(Some(5.0))).is_empty());
            assert_eq!(notes(at(Some(4.99))), vec![search_note(4.99, 5.0, "r")]);
            let short = |search| search_short(&at(search), &rules, &voltages, top);
            assert_eq!(short(None), None);
            assert_eq!(short(Some(5.0)), None);
            assert_eq!(short(Some(4.99)), Some((5.0, "r".to_owned())));
        }
        // Vertically, a zone wider than the distance: its width.
        let wide = Zone {
            width: 6.0,
            search: Some(5.5),
            ..Zone::new(Measure::Vertical)
        };
        assert_eq!(notes(wide), vec![search_note(5.5, 6.0, "r")]);
        assert_eq!(
            search_short(&wide, &rules, &voltages, top),
            Some((6.0, "r".to_owned()))
        );
        let radial = Zone {
            search: Some(1.0),
            ..Zone::new(Measure::Radial)
        };
        // No point rule (the ground only): nothing to say.
        let ground = [ZoneRule {
            ground: true,
            ..rule(5.0, &[])
        }];
        assert_eq!(search_short(&radial, &ground, &voltages, top), None);
        // The altitude term, before Run at the line's highest point.
        let high = [ZoneRule {
            altitude: Some(crate::rules::Altitude {
                from: 0.0,
                per_1000_m: 0.1,
            }),
            ..rule(5.0, &[5])
        }];
        let need = 5.0 * (1.0 + 0.1 * (top.max(0.0) / 1000.0));
        let five = Zone {
            search: Some(5.0),
            ..Zone::new(Measure::Radial)
        };
        assert_eq!(
            search_short(&five, &high, &voltages, top),
            Some((need, "r".to_owned()))
        );
        // The run: by each wire's own highest point, below the line's.
        let said = {
            let (_, r) = check(&five, &high, std::slice::from_ref(&still), &wind, &[under]);
            r.notes
                .into_iter()
                .filter(|n| n.contains("LiDAR points farther than"))
                .count()
        };
        assert_eq!(said, 1);
    }

    /// Speed work of 2026-10-27, results unchanged: the cells listing a
    /// wire's segments only as far in plan as a point can count (a
    /// screen: its band, not its 1000 m), the one pass of every rule
    /// through each block — the same findings, lowest clearances and
    /// counts, bit for bit, as with the cells of the whole reach; vertical
    /// and radial, with wind steps and swing arcs, a screen, a rule's own
    /// width and a search distance.
    #[test]
    fn narrow_cells_give_the_results_of_before() {
        let (line, library) = example();
        let points = scattered(20_000);
        let cases = [
            windy(600.0),
            WeatherCase::still("cold", Temperature::from_celsius(-5.0)),
        ];
        let wind = WindSteps {
            stepped: true,
            step: 300.0,
            sides: WindSides::Both,
            arc: true,
            ..Default::default()
        };
        let states = wind_states(&cases, |_| true, &wind);
        let budget = Budget::new();
        let mut rules = vec![
            rule(6.0, &[5]),
            ZoneRule {
                altitude: None,
                name: "wide".into(),
                width: Some(4.0),
                ..rule(9.0, &[6])
            },
            ZoneRule {
                altitude: None,
                name: "screen".into(),
                screen: true,
                to_ground: crate::rules::ToGround::ByTerrain,
                distance: Requirement::Formula {
                    base: 5.0,
                    per_kv: 0.01,
                    above_kv: 0.0,
                },
                ..rule(0.0, &[6])
            },
        ];
        rules[0].wires = Wires::Sections;
        let solved = solve_states(
            &line,
            &library,
            &states,
            &sections_needed(&line, &rules),
            jumpers_needed(&rules),
            &budget,
            &AtomicUsize::new(0),
        )
        .unwrap();
        let (arcs, _) = zone_arcs(
            &line,
            &solved.shapes,
            &solved.jumpers,
            &arc_cases(&states),
            wind.margins(),
        );
        assert!(!arcs.is_empty());
        let run = |zone: &Zone, rules: &[ZoneRule], full: bool| {
            crate::checks::FULL_CELLS.store(full, Ordering::Relaxed);
            let mut feed = |classes: &[u8], visit: &mut dyn FnMut(f64, f64, f64, u8)| {
                for (p, c) in &points {
                    if classes.contains(c) {
                        visit(p[0], p[1], p[2], *c);
                    }
                }
                Ok(())
            };
            let r = check_zones(
                &line,
                zone,
                rules,
                &states,
                &solved.shapes,
                &solved.jumpers,
                &arcs,
                ZoneTargets {
                    gaps: None,
                    ground: None,
                    surfaces: &[],
                    points: Some(&mut feed),
                    filter: &Default::default(),
                    progress: None,
                },
                &budget,
            )
            .unwrap();
            crate::checks::FULL_CELLS.store(false, Ordering::Relaxed);
            r
        };
        let mut searched = Zone::new(Measure::Vertical);
        // The screen with a search distance: the cells of before reach
        // 1000 m without one (minutes in a test build).
        searched.search = Some(40.0);
        for (zone, rules) in [
            (Zone::new(Measure::Vertical), &rules[..2]),
            (searched, &rules[..]),
            (Zone::new(Measure::Radial), &rules[..2]),
        ] {
            let (now, before) = (run(&zone, rules, false), run(&zone, rules, true));
            assert!(!now.findings.is_empty(), "{:?}", zone.measure);
            assert_eq!(now.findings, before.findings, "{:?}", zone.measure);
            assert_eq!(now.lowest, before.lowest);
            assert_eq!(now.points, before.points);
            // Measured: every point rule timed.
            assert_eq!(now.timing.parts.len(), rules.len());
            assert!(now.points > 0);
        }
        // The screen's cells: its band (5 m + 0.01 m/kV) in plan, not
        // its 1000 m.
        let screen = run(&Zone::new(Measure::Vertical), &rules[2..], false);
        let plan = screen.timing.parts[0].plan;
        assert!(plan > 5.0 && plan < 10.0, "{plan}");
    }

    /// The time limit scales with the work (decided 2026-10-27): 900 s, and
    /// 20 s more per million LiDAR points of the rules' classes.
    #[test]
    fn the_time_limit_grows_with_the_points() {
        assert_eq!(time_limit(0).as_secs(), 900);
        assert_eq!(time_limit(71_000_000).as_secs(), 2320);
        assert!(
            time_limit_text(71_000_000).starts_with("39 min (900 s + 20 s per million of 71.0 M")
        );
    }

    /// The whole check: the points through the caller's reader, the
    /// circuits chosen.
    #[test]
    fn a_whole_zone_check() {
        let (line, library) = example();
        let case = WeatherCase::still("still", Temperature::from_celsius(15.0));
        let mid = s1_middle(&case);
        let states = wind_states(std::slice::from_ref(&case), |_| true, &WindSteps::default());
        let read = |polylines: &[Vec<[f64; 2]>],
                    reach: f64,
                    classes: &[u8],
                    _: &Budget,
                    visit: &mut dyn FnMut(f64, f64, f64, u8)| {
            assert!(!polylines.is_empty());
            // The rule's 5 m, the margin, the zone's width and 1 m.
            assert!(reach > 5.0, "{reach}");
            assert_eq!(classes, [5]);
            visit(mid[0], mid[1], mid[2] - 3.0, 5);
            Ok(())
        };
        let run = |check: &CheckScope| {
            run_zone_check(
                &line,
                &library,
                Zone::new(Measure::Vertical),
                check,
                vec![rule(5.0, &[5])],
                states.clone(),
                None,
                Some(&read),
                None,
                &[],
                None,
                &Budget::new(),
                &crate::zone_progress::ZoneProgress::new(),
                &Default::default(),
            )
        };
        let r = run(&CheckScope::default()).unwrap();
        assert_eq!(r.sections.len(), line.sections.len());
        assert_eq!(r.zone.points, 1);
        let f = s1(&r.zone).unwrap();
        assert!((f.distance - 3.0).abs() < 0.05, "{}", f.distance);
        assert_eq!(r.violations(), 1);
        let none = run(&CheckScope {
            circuits: vec!["no such circuit".into()],
            ..CheckScope::default()
        })
        .unwrap_err();
        // A name the line does not have: refused as such (2026-12-15).
        assert!(
            none.contains("no circuit named \"no such circuit\" on the line"),
            "{none}"
        );
        // The routes and alignments chosen (2026-10-27): their sections
        // only; none of the line: refused.
        let mut part = line.clone();
        part.sections
            .iter_mut()
            .find(|s| s.id == "S3")
            .unwrap()
            .points
            .retain(|p| p.structure != "T3");
        let main = run_zone_check(
            &part,
            &library,
            Zone::new(Measure::Vertical),
            &CheckScope {
                alignments: vec!["main".into()],
                ..CheckScope::default()
            },
            vec![rule(5.0, &[5])],
            states.clone(),
            None,
            Some(&read),
            None,
            &[],
            None,
            &Budget::new(),
            &crate::zone_progress::ZoneProgress::new(),
            &Default::default(),
        )
        .unwrap();
        assert_eq!(main.sections, ["S1", "S2"]);
        let nowhere = run(&CheckScope {
            routes: vec!["nowhere".into()],
            ..CheckScope::default()
        })
        .unwrap_err();
        // An id the line does not have: refused as such (2026-12-15).
        assert!(
            nowhere.contains("no route with the id \"nowhere\" on the line"),
            "{nowhere}"
        );
    }

    /// Down to the ground in a vertical window (decided 2026-11-11): a
    /// point 1 m beside S1's middle and 8 m above the wire — the top of
    /// something tall the wire passes beside. The vertical rule alone
    /// (3 m to keep) finds nothing and its report says that it is not on
    /// the safe side, once; with the option the wire is in the point's
    /// column: a finding at 0 m, and no such note. The row is kept by the
    /// rule file (version 2 only then); the radial window ignores it.
    #[test]
    fn a_zone_rule_down_to_the_ground() {
        let case = WeatherCase::still("still", Temperature::from_celsius(15.0));
        let mid = s1_middle(&case);
        let top = [mid[0], mid[1] + 1.0, mid[2] + 8.0];
        let zone = Zone {
            width: 2.0,
            ..Zone::new(Measure::Vertical)
        };
        let run = |r: &ZoneRule| {
            check(
                &zone,
                std::slice::from_ref(r),
                std::slice::from_ref(&case),
                &WindSteps::default(),
                &[top],
            )
            .1
        };
        let unsafe_notes = |r: &ZoneReport| {
            r.notes
                .iter()
                .filter(|n| n.contains("passing beside a tall object"))
                .cloned()
                .collect::<Vec<_>>()
        };
        let plain = rule(3.0, &[5]);
        let report = run(&plain);
        assert!(s1(&report).is_none(), "{:?}", report.findings);
        let said = unsafe_notes(&report);
        assert_eq!(said.len(), 1, "{:?}", report.notes);
        assert!(
            said[0].starts_with("NOT ON THE SAFE SIDE: \"r\": "),
            "{}",
            said[0]
        );
        let down = ZoneRule {
            to_ground: crate::rules::ToGround::Given(true),
            ..plain.clone()
        };
        let report = run(&down);
        let f = s1(&report).expect("the wire is inside the column");
        assert_eq!(f.distance, 0.0);
        assert_eq!(f.required, 3.0);
        assert!(unsafe_notes(&report).is_empty(), "{:?}", report.notes);
        // A screen says every point of its band: no note either.
        let screen = ZoneRule {
            screen: true,
            ..plain.clone()
        };
        assert!(unsafe_notes(&run(&screen)).is_empty());
        // Kept by the rule file, on the classes' rule only.
        let both = ZoneRule {
            ground: true,
            ..down.clone()
        };
        let wind = WindSteps::default();
        let set = to_rule_set(
            "x",
            &zone,
            &wind,
            &CheckScope::default(),
            std::slice::from_ref(&both),
        );
        assert_eq!(
            set.rules
                .iter()
                .map(|r| r.to_ground.on())
                .collect::<Vec<_>>(),
            [true, false]
        );
        assert_eq!(set.written_version(), 2);
        let back = RuleSet::parse(&set.to_toml()).unwrap();
        let rows = from_rule_set(&back, Measure::Vertical, |_| Vec::new(), &[]).rules;
        assert_eq!(rows, [both]);
        let before = to_rule_set("x", &zone, &wind, &CheckScope::default(), &[plain]);
        assert_eq!(before.written_version(), 1);
        // The radial window: not a measure of the option.
        let radial = Zone::new(Measure::Radial);
        assert!(down.to_rules(&radial).iter().all(|r| !r.to_ground.on()));
    }

    /// Down to the ground by the terrain's classes (decided 2026-11-11): a
    /// row that does not say it takes it for a run when all its classes
    /// are classes the terrain surface is built from — said, and the "not
    /// on the safe side" note gone; with mixed classes it is left off and
    /// says so; an explicit "off" wins; no terrain class known: said, and
    /// the "not on the safe side" note stays. The rows of the window are
    /// not changed by it (a copy is resolved for the run).
    #[test]
    fn a_zone_rule_takes_down_to_the_ground_by_the_terrains_classes() {
        use crate::rules::{NO_TERRAIN_CLASSES_NOTE, ToGround};
        let case = WeatherCase::still("still", Temperature::from_celsius(15.0));
        let mid = s1_middle(&case);
        // The top of something the wire passes beside, 8 m above it.
        let top = [mid[0], mid[1] + 1.0, mid[2] + 8.0];
        let zone = Zone {
            width: 2.0,
            ..Zone::new(Measure::Vertical)
        };
        let run = |row: &ZoneRule, terrain: &[u8]| {
            let mut rows = vec![row.clone()];
            let said = default_to_ground(&mut rows, zone.measure, terrain);
            let report = check(
                &zone,
                &rows,
                std::slice::from_ref(&case),
                &WindSteps::default(),
                &[top],
            )
            .1;
            let unsafe_side = report
                .notes
                .iter()
                .any(|n| n.contains("passing beside a tall object"));
            (
                s1(&report).map(|f| f.distance),
                said,
                unsafe_side,
                rows.remove(0),
            )
        };
        let row = rule(3.0, &[5]);
        assert_eq!(row.to_ground, ToGround::ByTerrain);
        // Its class is one the terrain is built from: on, said.
        let (found, said, unsafe_side, resolved) = run(&row, &[2, 5]);
        assert_eq!(found, Some(0.0));
        assert_eq!(resolved.to_ground, ToGround::Taken);
        assert!(row.down_to_ground(Measure::Vertical, &[2, 5]));
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].starts_with("\"r\": \"down to the ground\" taken by default: its classes are"),
            "{}",
            said[0]
        );
        assert!(!unsafe_side);
        // Written as the window has it: not given, version 1.
        let wind = WindSteps::default();
        let set = to_rule_set("x", &zone, &wind, &CheckScope::default(), &[resolved]);
        assert_eq!(set.written_version(), 1);
        assert!(!set.to_toml().contains("to_ground"));
        // Mixed classes: left off, said with both sides.
        let mixed = ZoneRule {
            classes: vec![5, 6],
            ..row.clone()
        };
        let (found, said, unsafe_side, resolved) = run(&mixed, &[2, 5]);
        assert_eq!(found, None);
        assert_eq!(resolved.to_ground, ToGround::ByTerrain);
        assert!(!mixed.down_to_ground(Measure::Vertical, &[2, 5]));
        assert!(
            said.len() == 1 && said[0].contains("(class 5 are, class 6 are not)"),
            "{said:?}"
        );
        assert!(unsafe_side);
        // An explicit off wins over the terrain's classes; nothing said.
        let off = ZoneRule {
            to_ground: ToGround::Given(false),
            ..row.clone()
        };
        let (found, said, unsafe_side, _) = run(&off, &[2, 5]);
        assert_eq!((found, said.len(), unsafe_side), (None, 0, true));
        // No terrain class known: nothing taken, said; still unsafe.
        let (found, said, unsafe_side, _) = run(&row, &[]);
        assert_eq!(found, None);
        assert_eq!(said, [NO_TERRAIN_CLASSES_NOTE]);
        assert!(unsafe_side);
        // The radial window: not a measure of it — nothing to say.
        let mut rows = vec![row.clone()];
        assert!(default_to_ground(&mut rows, Measure::Radial, &[5]).is_empty());
        assert_eq!(rows[0], row);
    }

    /// The plain case stays what it was: ground points under a normal
    /// span, their rule "down to the ground" — on, off or by default —
    /// gives the same clearances and findings (a wire is flagged only at
    /// or below a point's height plus the distance to keep, as without).
    #[test]
    fn down_to_the_ground_changes_nothing_over_ground_points() {
        use crate::rules::ToGround;
        let case = WeatherCase::still("still", Temperature::from_celsius(15.0));
        let mid = s1_middle(&case);
        // Ground points 18 to 22 m below the wire, across the zone.
        let ground: Vec<[f64; 3]> = (0..40)
            .map(|k| {
                let k = k as f64;
                [
                    mid[0] + (k % 8.0 - 3.5) * 0.4,
                    mid[1] + (k / 8.0).floor() * 0.3 - 0.6,
                    mid[2] - 18.0 - k * 0.1,
                ]
            })
            .collect();
        let zone = Zone {
            width: 2.0,
            ..Zone::new(Measure::Vertical)
        };
        for required in [3.0, 25.0] {
            let of = |to_ground: ToGround| {
                let mut rows = vec![ZoneRule {
                    to_ground,
                    ..rule(required, &[5])
                }];
                default_to_ground(&mut rows, zone.measure, &[5]);
                let report = check(
                    &zone,
                    &rows,
                    std::slice::from_ref(&case),
                    &WindSteps::default(),
                    &ground,
                )
                .1;
                (rows[0].to_ground.on(), report.findings, report.lowest)
            };
            let off = of(ToGround::Given(false));
            let on = of(ToGround::Given(true));
            let by_default = of(ToGround::ByTerrain);
            assert!(!off.0 && on.0 && by_default.0);
            assert_eq!(on.1, off.1, "{required} m");
            assert_eq!(on.2, off.2, "{required} m");
            assert_eq!(by_default.1, off.1);
            assert_eq!(by_default.2, off.2);
            // 25 m to keep: the spans over the points are findings, about
            // 18 m; 3 m: none.
            assert_eq!(
                off.1
                    .iter()
                    .any(|f| (f.section.as_str(), f.span) == ("S1", 0)),
                required > 20.0
            );
        }
    }

    /// A rule by voltage: each wire meets the row of its system's nominal
    /// voltage (S1 is of the 220 kV system: the 245 kV row, 4 m; a 3 m
    /// clearance is below it, below the 0 kV row's 1 m it would not be);
    /// a table that ends below 220 kV stops the check with an error.
    #[test]
    fn a_zone_rule_by_voltage() {
        let case = WeatherCase::still("still", Temperature::from_celsius(15.0));
        let mid = s1_middle(&case);
        let point = [mid[0], mid[1], mid[2] - 3.0];
        let mut r = rule(1.0, &[5]);
        r.distance = Requirement::ByVoltage(vec![(0.0, 1.0), (245.0, 4.0)]);
        let zone = Zone::new(Measure::Vertical);
        let (_, report) = check(
            &zone,
            std::slice::from_ref(&r),
            std::slice::from_ref(&case),
            &WindSteps::default(),
            &[point],
        );
        let f = s1(&report).unwrap();
        assert_eq!(f.required, 4.0);
        assert!((f.distance - 3.0).abs() < 0.05, "{}", f.distance);
        // base + per kV: 1 m + 0.02 m/kV · (220 − 100) kV = 3.4 m.
        r.distance = Requirement::Formula {
            base: 1.0,
            per_kv: 0.02,
            above_kv: 100.0,
        };
        let (_, report) = check(
            &zone,
            std::slice::from_ref(&r),
            std::slice::from_ref(&case),
            &WindSteps::default(),
            &[point],
        );
        assert!((s1(&report).unwrap().required - 3.4).abs() < 1e-12);
        // The table ends at 150 kV: no requirement for the 220 kV wires.
        let (line, library) = example();
        r.distance = Requirement::ByVoltage(vec![(0.0, 1.0), (150.0, 2.0)]);
        let states = wind_states(std::slice::from_ref(&case), |_| true, &WindSteps::default());
        let budget = Budget::new();
        let rules = vec![r];
        let solved = solve_states(
            &line,
            &library,
            &states,
            &sections_needed(&line, &rules),
            false,
            &budget,
            &AtomicUsize::new(0),
        )
        .unwrap();
        let e = check_zones(
            &line,
            &zone,
            &rules,
            &states,
            &solved.shapes,
            &[],
            &[],
            ZoneTargets {
                gaps: None,
                ground: None,
                surfaces: &[],
                points: None,
                filter: &Default::default(),
                progress: None,
            },
            &budget,
        )
        .unwrap_err();
        assert!(e.contains("220 kV") && e.contains("150 kV"), "{e}");
    }

    #[test]
    fn pressures_step_up_to_the_case() {
        let w = |stepped, step| WindSteps {
            stepped,
            step,
            sides: WindSides::Both,
            arc: false,
            ..Default::default()
        };
        assert_eq!(w(false, 50.0).pressures(600.0, 200), vec![600.0]);
        assert_eq!(w(true, 50.0).pressures(0.0, 200), vec![0.0]);
        assert_eq!(
            w(true, 250.0).pressures(600.0, 200),
            vec![0.0, 250.0, 500.0, 600.0]
        );
        assert_eq!(w(true, 50.0).pressures(600.0, 200).len(), 13);
        // At most `max` steps: the step grows.
        assert_eq!(w(true, 1.0).pressures(600.0, 10).len(), 11);
        // 0 Pa once, then each side; last, still air reached as the wind
        // falls from each side (2026-11-17: the jumpers' other shapes).
        let states = wind_states(&[windy(600.0)], |_| true, &w(true, 200.0));
        assert_eq!(states.len(), 1 + 3 * 2 + 2);
        assert!(states[7].fallen_only() && states[8].fallen_only());
        assert_eq!(
            states[7].describe(),
            "wind, still air after 600 Pa from the left (jumpers' other shapes)"
        );
        assert_eq!(states[0].side, None);
        assert_eq!(states[0].describe(), "wind, no wind");
        assert_eq!(states[2].describe(), "wind, 200 of 600 Pa from the right");
    }

    /// The swing band's levels are states of their own, for the band only
    /// (2026-11-16); the states of cases differing by their pressure
    /// alone share their solves, bit for bit (and the progress counts
    /// every state).
    #[test]
    fn band_levels_and_shared_solves_of_the_states() {
        let wind = WindSteps {
            stepped: true,
            step: 100.0,
            sides: WindSides::Both,
            arc: true,
            // An older file's 4 levels a side (2026-11-16).
            band_levels: crate::positions::BandLevels::from_count(4),
            ..Default::default()
        };
        let mut small = windy(300.0);
        small.name = "smaller".into();
        let states = wind_states(&[windy(600.0), small], |_| true, &wind);
        // The default spacing: one level every 200 Pa at most (200 and
        // 400 Pa for 600, steps here; 150 Pa for 300).
        let default = wind_states(
            &[windy(600.0), windy(300.0)],
            |_| true,
            &WindSteps {
                band_levels: crate::positions::BandLevels::DEFAULT,
                ..wind
            },
        );
        let only: Vec<f64> = default
            .iter()
            .filter(|s| s.band_only)
            .map(|s| s.pressure)
            .collect();
        assert_eq!(only, vec![150.0, 150.0]);
        // Stepped by 100 Pa: the levels (120, 240, 360, 480 Pa for 600;
        // 60, 120, 180, 240 for 300) those steps do not solve, each side.
        let only: Vec<f64> = states
            .iter()
            .filter(|s| s.band_only)
            .map(|s| s.pressure)
            .collect();
        assert_eq!(only.len(), 2 * 4 + 2 * 4, "{only:?}");
        assert!(only.iter().all(|p| p % 100.0 != 0.0));
        let (line, library) = example();
        let done = AtomicUsize::new(0);
        let solved =
            solve_states(&line, &library, &states, &[], false, &Budget::new(), &done).unwrap();
        assert_eq!(
            done.load(std::sync::atomic::Ordering::Relaxed),
            states.len()
        );
        // The smaller case's states at a pressure the larger's has (still
        // air, the steps, its blowouts, the levels 120 and 240 Pa): the
        // same shapes.
        let mut twins = 0;
        for (k, s) in states
            .iter()
            .enumerate()
            .filter(|(_, s)| s.name == "smaller")
        {
            let Some(twin) = states
                .iter()
                .position(|t| t.name != "smaller" && t.pressure == s.pressure && t.side == s.side)
            else {
                continue;
            };
            twins += 1;
            assert!(solved.shapes[k] == solved.shapes[twin], "{}", s.describe());
        }
        // 0 Pa; 100, 200, 300, 120 and 240 Pa from each side; still air
        // reached falling from each side (2026-11-17).
        assert_eq!(twins, 1 + 6 * 2);
    }

    /// The jumpers along the falling wind (2026-11-17), on a line whose
    /// jumpers have one shape each: every state below the full pressure on
    /// a side solves their falling wind (the same shape: no other shapes
    /// added, nothing said), still air reached falling carries no sections
    /// and no jumper (their shape there is still air's), no jumper swaps
    /// between the band's pressures, no second still-air shape.
    #[test]
    fn jumpers_with_one_shape_along_the_falling_wind() {
        let (line, library) = example();
        assert!(!line.jumpers.is_empty());
        let wind = WindSteps {
            arc: true,
            ..WindSteps::default()
        };
        let states = wind_states(&[windy(600.0)], |_| true, &wind);
        let done = AtomicUsize::new(0);
        let solved =
            solve_states(&line, &library, &states, &[], true, &Budget::new(), &done).unwrap();
        for (k, s) in states.iter().enumerate() {
            if s.fallen_only() {
                assert!(solved.shapes[k].is_empty() && solved.jumpers[k].is_empty());
            }
            if s.top().is_some() {
                assert!(!solved.fell[k].is_empty(), "{}", s.describe());
            } else {
                assert!(solved.fell[k].is_empty());
            }
            if !s.fallen_only() {
                assert_eq!(
                    solved.jumpers[k].len(),
                    line.jumpers.len(),
                    "{}",
                    s.describe()
                );
            }
            assert!(solved.other_still[k].is_empty());
        }
        assert!(solved.notes.is_empty(), "{:?}", solved.notes);
    }

    /// A rule takes the sections' spans, the jumpers or both: a point under
    /// a jumper is found by the jumper rules only.
    #[test]
    fn rules_for_sections_jumpers_or_both() {
        let (line, library) = example();
        let still = [windy(0.0)];
        let states = wind_states(&still, |_| true, &WindSteps::default());
        let solved = solve_states(
            &line,
            &library,
            &states,
            &[],
            true,
            &Budget::new(),
            &AtomicUsize::new(0),
        )
        .unwrap();
        let j = &solved.jumpers[0][0];
        let low = j.low_point;
        let point = [low[0], low[1], low[2] - 1.5];
        let zone = Zone::new(Measure::Vertical);
        let found = |wires: Wires| {
            let rules = [ZoneRule {
                altitude: None,
                wires,
                ..rule(3.0, &[5])
            }];
            let (_, report) = check(&zone, &rules, &still, &WindSteps::default(), &[point]);
            report
                .findings
                .iter()
                .map(|f| f.section.clone())
                .collect::<Vec<_>>()
        };
        let jumper = format!("jumper:{}", j.jumper);
        assert!(found(Wires::Jumpers).contains(&jumper));
        assert!(found(Wires::Both).contains(&jumper));
        assert!(!found(Wires::Sections).contains(&jumper));
        assert!(
            found(Wires::Jumpers)
                .iter()
                .all(|s| s.starts_with("jumper:"))
        );
        assert!(!jumpers_needed(&[ZoneRule {
            altitude: None,
            wires: Wires::Sections,
            ..rule(3.0, &[5])
        }]));
    }

    /// A point where the wire passes at half the wind: missed by the final
    /// state, found when the wind is stepped.
    #[test]
    fn the_wind_envelope_holds_the_intermediate_positions() {
        let full = windy(600.0);
        let mut half = full.clone();
        half.wind_pressure = Stress::from_si(300.0);
        half.wind_from = WindSide::Right;
        let p = s1_middle(&half);
        let last = s1_middle(&full);
        let between =
            ((p[0] - last[0]).powi(2) + (p[1] - last[1]).powi(2) + (p[2] - last[2]).powi(2)).sqrt();
        assert!(between > 2.0, "{between}");
        let zone = Zone::new(Measure::Radial);
        let rules = [rule(1.0, &[5])];
        let wind = |stepped| WindSteps {
            stepped,
            step: 100.0,
            sides: WindSides::Right,
            arc: false,
            ..Default::default()
        };
        let started = std::time::Instant::now();
        let (states, stepped) = check(
            &zone,
            &rules,
            std::slice::from_ref(&full),
            &wind(true),
            &[p],
        );
        eprintln!(
            "{} wind positions solved and checked in {:.2?}",
            states.len(),
            started.elapsed()
        );
        let f = s1(&stepped).expect("found at 300 Pa");
        assert!(f.distance < 0.1, "{f:?}");
        assert_eq!(states[f.state].pressure, 300.0);
        assert_eq!(states[f.state].side, Some(WindSide::Right));
        assert_eq!(f.count, 1);
        // Fine steps from both sides: still found (the cost, printed).
        let fine = WindSteps {
            stepped: true,
            step: 10.0,
            sides: WindSides::Both,
            arc: false,
            ..Default::default()
        };
        let started = std::time::Instant::now();
        let (states, r) = check(&zone, &rules, std::slice::from_ref(&full), &fine, &[p]);
        eprintln!(
            "{} wind positions solved and checked in {:.2?}",
            states.len(),
            started.elapsed()
        );
        // (And still air reached falling from each side, 2026-11-17.)
        assert_eq!(states.len(), 1 + 60 * 2 + 2);
        assert!(s1(&r).is_some_and(|f| f.distance < 0.1));
        let (_, last_only) = check(&zone, &rules, &[full], &wind(false), &[p]);
        assert!(s1(&last_only).is_none(), "{:?}", last_only.findings);
        let low = last_only.lowest[0].as_ref().unwrap();
        assert!(low.distance > 1.0);
    }

    /// A point 3 m under the wire and one 2 m to its side: the vertical
    /// zone (1 m each side) holds the first only, radially both are near.
    #[test]
    fn vertical_and_radial_zones() {
        let still = WeatherCase::still("still", Temperature::from_celsius(15.0));
        let m = s1_middle(&still);
        let (line, _) = example();
        let s = &line.sections[0];
        let a = line.wire_point(&s.points[0]).unwrap().position;
        let b = line.wire_point(&s.points[1]).unwrap().position;
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dy);
        let across = [-dy / l, dx / l];
        let under = [m[0], m[1], m[2] - 3.0];
        let beside = [m[0] + 2.0 * across[0], m[1] + 2.0 * across[1], m[2] - 3.0];
        let wind = WindSteps::default();
        let rules = [rule(5.0, &[5])];
        let (_, v) = check(
            &Zone::new(Measure::Vertical),
            &rules,
            std::slice::from_ref(&still),
            &wind,
            &[under, beside],
        );
        let f = s1(&v).unwrap();
        assert_eq!(f.count, 1);
        // 3 m, less the rise of the wire over half a 0.2 m slice (mm).
        assert!((f.distance - 3.0).abs() < 0.02, "{f:?}");
        assert!(f.distance <= 3.0);
        let (_, r) = check(
            &Zone::new(Measure::Radial),
            &rules,
            std::slice::from_ref(&still),
            &wind,
            &[under, beside],
        );
        let f = s1(&r).unwrap();
        assert_eq!(f.count, 2);
        assert!((f.distance - 3.0).abs() < 0.02, "{f:?}");
        // The beside point alone: radially √(2² + 3²), vertically not in
        // the zone.
        let (_, r) = check(
            &Zone::new(Measure::Radial),
            &rules,
            std::slice::from_ref(&still),
            &wind,
            &[beside],
        );
        assert!((s1(&r).unwrap().distance - 13f64.sqrt()).abs() < 0.05);
        // Points beyond the search distance are ignored.
        let near = Zone {
            search: Some(2.0),
            ..Zone::new(Measure::Radial)
        };
        let (_, r) = check(
            &near,
            &rules,
            std::slice::from_ref(&still),
            &wind,
            &[beside],
        );
        assert!(s1(&r).is_none());
        let (_, v) = check(
            &Zone::new(Measure::Vertical),
            &rules,
            std::slice::from_ref(&still),
            &wind,
            &[beside],
        );
        assert!(s1(&v).is_none());
        // A wider zone holds it.
        let wide = Zone {
            width: 2.5,
            ..Zone::new(Measure::Vertical)
        };
        let (_, v) = check(
            &wide,
            &rules,
            std::slice::from_ref(&still),
            &wind,
            &[beside],
        );
        assert!(s1(&v).is_some());
        // So does a rule's own width in the narrow zone.
        let own = [ZoneRule {
            altitude: None,
            width: Some(2.5),
            screen: false,
            to_ground: crate::rules::ToGround::ByTerrain,
            ..rules[0].clone()
        }];
        let (_, v) = check(
            &Zone::new(Measure::Vertical),
            &own,
            std::slice::from_ref(&still),
            &wind,
            &[beside],
        );
        assert!(s1(&v).is_some());
        // Every section is of the 220 kV system (S3 through the jumper):
        // a 110 kV rule checks none.
        let at = |kv| {
            [ZoneRule {
                altitude: None,
                voltages: vec![kv],
                ..rule(5.0, &[5])
            }]
        };
        assert_eq!(sections_needed(&line, &at(220.0)).len(), 3);
        assert!(sections_needed(&line, &at(110.0)).is_empty());
        let (_, v) = check(
            &Zone::new(Measure::Vertical),
            &at(110.0),
            std::slice::from_ref(&still),
            &wind,
            &[under],
        );
        assert!(s1(&v).is_none());
    }

    /// A point where the wire is blown from the left: found with the wind
    /// from the left or both sides, not from the right only.
    #[test]
    fn wind_sides() {
        let mut left = windy(600.0);
        left.wind_from = WindSide::Left;
        let p = s1_middle(&left);
        let zone = Zone::new(Measure::Radial);
        let rules = [rule(1.0, &[5])];
        let run = |sides| {
            let wind = WindSteps {
                stepped: false,
                step: 50.0,
                sides,
                arc: false,
                ..Default::default()
            };
            let (states, r) = check(&zone, &rules, &[windy(600.0)], &wind, &[p]);
            s1(&r).map(|f| states[f.state].side)
        };
        assert_eq!(run(WindSides::Left), Some(Some(WindSide::Left)));
        assert_eq!(run(WindSides::Both), Some(Some(WindSide::Left)));
        assert_eq!(run(WindSides::Right), None);
    }

    #[test]
    fn rules_export_and_import() {
        let zone = Zone {
            measure: Measure::Vertical,
            width: 1.5,
            depth: 0.3,
            search: Some(30.0),
        };
        let wind = WindSteps {
            stepped: true,
            step: 25.0,
            sides: WindSides::Left,
            arc: false,
            ..Default::default()
        };
        let rows = vec![
            ZoneRule {
                altitude: None,
                name: "Trees \"high\"".into(),
                voltages: vec![220.0],
                cases: vec!["high wind".into(), "max temperature".into()],
                distance: Requirement::Fixed(4.5),
                classes: vec![5, 6],
                ground: true,
                surface: None,
                wires: Wires::Both,
                width: None,
                screen: false,
                to_ground: crate::rules::ToGround::ByTerrain,
                calculation: None,
            },
            ZoneRule {
                altitude: None,
                name: "Ground points".into(),
                voltages: Vec::new(),
                cases: Vec::new(),
                distance: Requirement::Fixed(3.25),
                classes: vec![2],
                ground: false,
                surface: None,
                wires: Wires::Sections,
                // Its own half width.
                width: Some(4.0),
                screen: false,
                to_ground: crate::rules::ToGround::ByTerrain,
                calculation: None,
            },
            ZoneRule {
                altitude: None,
                name: "Terrain, earth wires".into(),
                voltages: vec![0.0],
                cases: Vec::new(),
                distance: Requirement::Fixed(2.0),
                classes: Vec::new(),
                ground: true,
                surface: None,
                wires: Wires::Jumpers,
                width: None,
                screen: false,
                to_ground: crate::rules::ToGround::ByTerrain,
                calculation: None,
            },
        ];
        let scope = CheckScope {
            circuits: vec!["North".into(), String::new()],
            method: Some(ohl_line::condition::Method::Fe),
            search_distance: None,
            local: true,
            // Routes and alignments chosen (2026-10-27): kept too.
            routes: vec!["north".into()],
            alignments: vec!["A 2".into()],
            // The weather cases run (2026-10-28): kept too.
            cases: vec!["hot*".into()],
            sections: vec!["S1".into()],
            ..Default::default()
        };
        let set = to_rule_set("Window rules", &zone, &wind, &scope, &rows);
        assert_eq!(set.rules.len(), 4);
        assert_eq!(set.rules[2].vertical_band, 4.0);
        assert_eq!(set.rules[3].vertical_band, 1.5);
        let text = set.to_toml();
        assert!(
            text.contains(
                "[check]\ncircuits = [\"North\", \"\"]\nroutes = [\"north\"]\n\
                 alignments = [\"A 2\"]\ncases = [\"hot*\"]\nsections = [\"S1\"]\n\
                 method = \"fe\"\n\
                 search_distance = \"30 m\"\n\
                 local = true\n"
            ),
            "{text}"
        );
        let back = RuleSet::parse(&text).unwrap();
        assert_eq!(back, set, "{text}");
        let imported = from_rule_set(&back, Measure::Vertical, |_| Vec::new(), &[]);
        assert_eq!(imported.rules, rows);
        assert_eq!((imported.width, imported.depth), (Some(1.5), Some(0.3)));
        assert_eq!(imported.wind, Some(wind));
        assert_eq!(
            imported.check,
            Some(CheckScope {
                search_distance: Some(30.0),
                ..scope
            })
        );
        // Nothing to say: no [check].
        let near = Zone {
            search: None,
            ..zone
        };
        let plain = to_rule_set("w", &near, &wind, &CheckScope::default(), &rows);
        assert!(plain.check.is_none() && !plain.to_toml().contains("[check]"));
        assert!(imported.notes.is_empty(), "{:?}", imported.notes);
        // The radial window finds no radial clearance in it.
        let radial = from_rule_set(&back, Measure::Radial, |_| Vec::new(), &[]);
        assert!(radial.rules.is_empty());
        assert_eq!(radial.notes.len(), 4);
    }

    /// Any rule file is written back as the same set; a requirement by
    /// voltage stays one row with its table or formula (the window edits
    /// it as written), the line's voltages it does not reach noted.
    #[test]
    fn rule_files_round_trip() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let set =
            RuleSet::load(&root.join("examples/synthetic-line/clearance-rules.ohlr")).unwrap();
        assert_eq!(RuleSet::parse(&set.to_toml()).unwrap(), set);
        let text = r#"
            [[rule]]
            name = "Buildings"
            target = "points"
            roles = ["building"]
            vertical = { by_voltage = [[0, "5 m"], [150, "6 m"], [245, "6.5 m"]] }
            radial = { base = "5 m", per_kv = "0.01 m", above_kv = 50 }
            exclude_near_ends = "10 m"
        "#;
        let set = RuleSet::parse(text).unwrap();
        assert_eq!(RuleSet::parse(&set.to_toml()).unwrap(), set);
        // The altitude term (2026-11-09) through the windows' rules and back.
        let high = RuleSet::parse(&format!(
            "{text}altitude = {{ from = \"1000 m\", per_1000_m = 0.14 }}\n"
        ))
        .unwrap();
        assert_eq!(RuleSet::parse(&high.to_toml()).unwrap(), high);
        let a = high.rules[0].altitude.unwrap();
        assert_eq!((a.from, a.per_1000_m), (1000.0, 0.14));
        let zr = from_rule_set(&high, Measure::Vertical, |_| vec![6], &[0.0, 220.0]);
        assert_eq!(zr.rules[0].altitude, Some(a));
        let back = to_rule_set(
            "w",
            &Zone::new(Measure::Vertical),
            &WindSteps::default(),
            &CheckScope::default(),
            &zr.rules,
        );
        assert!(back.rules.iter().all(|r| r.altitude == Some(a)));
        let roles = |r: &str| if r == "building" { vec![6] } else { vec![] };
        let v = from_rule_set(&set, Measure::Vertical, roles, &[0.0, 220.0]);
        let got: Vec<(Vec<f64>, Requirement, Vec<u8>)> = v
            .rules
            .iter()
            .map(|r| (r.voltages.clone(), r.distance.clone(), r.classes.clone()))
            .collect();
        assert_eq!(
            got,
            vec![(
                Vec::new(),
                Requirement::ByVoltage(vec![(0.0, 5.0), (150.0, 6.0), (245.0, 6.5)]),
                vec![6]
            )]
        );
        assert_eq!(v.notes.len(), 1, "exclusion zones: {:?}", v.notes);
        // At 220 kV: 6.5 m (the 245 kV row); 5 + 0.01 · (220 − 50) = 6.7 m.
        assert_eq!(v.rules[0].distance.at(220.0), Ok(6.5));
        let r = from_rule_set(&set, Measure::Radial, roles, &[220.0]);
        assert!((r.rules[0].distance.at(220.0).unwrap() - 6.7).abs() < 1e-12);
        // Written back by the window: the same requirements.
        let zone = Zone::new(Measure::Vertical);
        let back = to_rule_set(
            "w",
            &zone,
            &WindSteps::default(),
            &CheckScope::default(),
            &v.rules,
        );
        assert_eq!(back.rules[0].vertical, set.rules[0].vertical);
        // A line voltage beyond the table is noted.
        let high = from_rule_set(&set, Measure::Vertical, roles, &[380.0]);
        assert!(
            high.notes.iter().any(|n| n.contains("380 kV")),
            "{:?}",
            high.notes
        );
    }

    /// A rule with a table by voltage *and* a filter of several voltages
    /// (an older file): one window row with those voltages, never one row
    /// per voltage (2026-10-21); written back the same, and checking only
    /// the wires of its voltages. A voltage the table does not reach is
    /// noted and left out of the row.
    #[test]
    fn a_rule_of_several_voltages_is_one_row() {
        let text = r#"
            format = "ohl-clearance-rules"
            version = 1
            [[rule]]
            name = "Trees"
            target = "ground"
            vertical = { by_voltage = [[0, "5 m"], [150, "6 m"], [400, "7 m"]] }
            voltages = [110, 220, 500]
        "#;
        let set = RuleSet::parse(text).unwrap();
        let v = from_rule_set(&set, Measure::Vertical, |_| vec![], &[0.0, 220.0]);
        assert_eq!(v.rules.len(), 1);
        assert_eq!(v.rules[0].voltages, vec![110.0, 220.0]);
        assert!(v.notes.iter().any(|n| n.contains("500")), "{:?}", v.notes);
        let back = to_rule_set(
            "w",
            &Zone::new(Measure::Vertical),
            &WindSteps::default(),
            &CheckScope::default(),
            &v.rules,
        );
        assert_eq!(back.rules.len(), 1);
        assert_eq!(back.rules[0].voltages, vec![110.0, 220.0]);
        assert_eq!(back.rules[0].vertical, set.rules[0].vertical);
        assert!(back.rules[0].checks_voltage(Some(220.0)));
        assert!(!back.rules[0].checks_voltage(None));
        assert_eq!(voltages_text(&[110.0, 220.0]), "110 or 220 kV");
        assert_eq!(voltages_text(&[]), "any voltage");
    }

    /// A rule file stating no zone (a preset, a file written by hand)
    /// leaves the window its own (the project's 1 m and 0.2 m), not the
    /// band of `ohl line` nor a depth of 0 (2026-11-12); a window's zone
    /// is written and read back as stated, also at those values.
    #[test]
    fn only_a_stated_zone_is_taken() {
        let text = r#"
            format = "ohl-clearance-rules"
            version = 1
            [[rule]]
            name = "Ground"
            target = "ground"
            vertical = "7 m"
            [[rule]]
            name = "Roofs"
            target = "points"
            classes = [6]
            vertical = "5 m"
        "#;
        let set = RuleSet::parse(text).unwrap();
        let v = from_rule_set(&set, Measure::Vertical, |_| vec![], &[220.0]);
        assert_eq!((v.width, v.depth), (None, None));
        assert!(v.rules.iter().all(|r| r.width.is_none()), "{:?}", v.rules);
        // The window's zone at 0 m and 0.5 m: kept.
        let zone = Zone {
            width: 0.5,
            depth: 0.0,
            ..Zone::new(Measure::Vertical)
        };
        let back = to_rule_set(
            "w",
            &zone,
            &WindSteps::default(),
            &CheckScope::default(),
            &v.rules,
        );
        let again = RuleSet::parse(&back.to_toml()).unwrap();
        let v = from_rule_set(&again, Measure::Vertical, |_| vec![], &[220.0]);
        assert_eq!((v.width, v.depth), (Some(0.5), Some(0.0)));
        assert!(v.rules.iter().all(|r| r.width.is_none()), "{:?}", v.rules);
    }

    /// The radial window has no zone: a file stating one (a rule with
    /// both measures) gives it none, nor a rule its own width; its wind
    /// is taken as stated, a `[wind]` without `arc` keeping the arc off
    /// (2026-11-12, the vertical window's rules for the radial one).
    #[test]
    fn the_radial_window_takes_no_zone() {
        let text = r#"
            format = "ohl-clearance-rules"
            version = 1
            [wind]
            steps = true
            [[rule]]
            name = "Roofs"
            target = "points"
            classes = [6]
            vertical = "5 m"
            radial = "4 m"
            vertical_band = "2 m"
            vertical_depth = "0.5 m"
        "#;
        let set = RuleSet::parse(text).unwrap();
        let r = from_rule_set(&set, Measure::Radial, |_| vec![], &[220.0]);
        assert_eq!((r.width, r.depth), (None, None));
        assert_eq!(r.rules.len(), 1);
        assert_eq!(r.rules[0].width, None);
        let wind = r.wind.unwrap();
        assert!(wind.stepped && !wind.arc);
        // The vertical window takes the zone stated.
        let v = from_rule_set(&set, Measure::Vertical, |_| vec![], &[220.0]);
        assert_eq!((v.width, v.depth), (Some(2.0), Some(0.5)));
    }

    /// The positions of a case with its own direction (decided 2026-11-15):
    /// both sides, the direction and its mirror — at an angle θ and
    /// 360° − θ, said by the angle; across, the two sides, said as before;
    /// along the line (0°: its own mirror) once (2026-11-16); one side,
    /// the direction alone (never turned to it). A case without a
    /// direction: the sides asked for, as before.
    #[test]
    fn an_own_direction_takes_itself_and_its_mirror() {
        use ohl_weather::WindDirection;
        let set = ohl_weather::WeatherCases::parse(
            "format = \"ohl-weather-cases\"\nversion = 2\n\
             [[case]]\nname = \"gust\"\ntemperature = \"10 °C\"\nwind_pressure = \"300 Pa\"\n\
             wind_direction = 45\n\
             [[case]]\nname = \"storm\"\ntemperature = \"10 °C\"\nwind_pressure = \"300 Pa\"\n\
             wind_direction = \"left\"\n\
             [[case]]\nname = \"plain\"\ntemperature = \"10 °C\"\nwind_pressure = \"300 Pa\"\n\
             [[case]]\nname = \"breeze\"\ntemperature = \"10 °C\"\nwind_pressure = \"300 Pa\"\n\
             wind_direction = 0\n",
        )
        .unwrap();
        let states = |sides| {
            let wind = WindSteps {
                sides,
                ..Default::default()
            };
            wind_states(&set.cases, |_| true, &wind)
        };
        let both = states(WindSides::Both);
        let said: Vec<String> = both.iter().map(WindState::describe).collect();
        assert_eq!(
            said,
            [
                "gust, 300 of 300 Pa from 315°",
                "gust, 300 of 300 Pa from 45°",
                "storm, 300 of 300 Pa from the right",
                "storm, 300 of 300 Pa from the left",
                "plain, 300 of 300 Pa from the left",
                "plain, 300 of 300 Pa from the right",
                "breeze, 300 of 300 Pa from 0° (from ahead: blowing back)",
            ]
        );
        assert_eq!(both[6].side, Some(WindSide::Right));
        assert_eq!(both[0].case.oblique(), Some(WindDirection::Angle(315.0)));
        assert_eq!(both[1].case.oblique(), Some(WindDirection::Angle(45.0)));
        assert_eq!(both[2].case.wind_from, WindSide::Right);
        assert_eq!(both[3].case.wind_from, WindSide::Left);
        for one in [WindSides::Left, WindSides::Right] {
            let said: Vec<String> = states(one).iter().map(WindState::describe).collect();
            let plain = format!("plain, 300 of 300 Pa from the {}", one.as_str());
            assert_eq!(
                said,
                [
                    "gust, 300 of 300 Pa from 45°",
                    "storm, 300 of 300 Pa from the left",
                    plain.as_str(),
                    "breeze, 300 of 300 Pa from 0° (from ahead: blowing back)",
                ]
            );
        }
    }
}
