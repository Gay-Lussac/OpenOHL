// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Spotting along a route of a line: the [`Problem`] from the route's
//! centreline, a terrain surface, the structure types and a cost file
//! ([`route_problem`]); the result as a new line ([`spotted_line`]).

use std::collections::BTreeSet;

use ohl_bom::CostData;
use ohl_line::route::{Alignment, AlignmentView, Route, point_at};
use ohl_line::{Line, Point, Section, SectionPoint, Stringing, Structure};
use ohl_structures::{InsulatorLibrary, StructureLibrary};
use ohl_terrain::Terrain;

use crate::{
    Candidate, CheckCase, Condition, Problem, RequiredPoint, SpotError, Spotting, StringSwing,
};

/// What the user chooses for a spotting run along a route.
#[derive(Debug, Clone, PartialEq)]
pub struct RouteOptions {
    /// Route id.
    pub route: String,
    /// Cable id (wire library).
    pub cable: String,
    /// Horizontal tension of the wire in the design (maximum sag)
    /// condition, N.
    pub horizontal_tension: f64,
    /// Temperature of that condition (still air), °C, [`TEMPERATURE_RANGE`]:
    /// the sections of the spotted line are strung to the tension at it.
    /// Not read when [`RouteOptions::weather`] is given (its temperature
    /// is).
    pub temperature: f64,
    /// The design condition as a weather case: its temperature, ice and
    /// wind (decided 2026-12-06: an iced largest-sag case can be given);
    /// none: the bare wire in still air at `temperature`, as before.
    pub weather: Option<ohl_weather::WeatherCase>,
    /// Further weather cases whose ground clearance is kept too, each at
    /// the tension it gives the spotted spans strung to the design tension
    /// in the design condition (decided 2026-12-06, roadmap O33: several
    /// weather cases in one run). Empty: the design condition only.
    pub cases: Vec<ohl_weather::WeatherCase>,
    /// Whether uplift is checked: no structure with a suspension string
    /// pulled up (a weight span below 0) in the design condition or any
    /// case ([`crate::Problem::uplift`]).
    pub uplift: bool,
    /// Smallest vertical ground clearance, m.
    pub clearance: f64,
    /// Distance between candidate stations, m.
    pub step: f64,
    /// Longest span, m (none: the largest allowable wind span of the
    /// candidates, else 1000 m).
    pub max_span: Option<f64>,
    /// Shortest span, m.
    pub min_span: f64,
    /// Station ranges where no structure may stand: distances from the
    /// route's first point, m.
    pub forbidden: Vec<[f64; 2]>,
    /// Wires per span priced per metre (none: the fewest attachments of a
    /// candidate type).
    pub conductors: Option<u32>,
    /// Structures the user pins (roadmap O33 part 2): each kept at its
    /// station, of its type when given, besides the alignment points; the
    /// rest placed between.
    pub pinned: Vec<Pin>,
}

/// A structure the user pins ([`RouteOptions::pinned`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Pin {
    /// Its station: the distance from the route's first point, m (inside
    /// the route: its ends always carry a dead-end).
    pub station: f64,
    /// Its structure type (any extension priced); none: any candidate that
    /// may stand there.
    pub structure_type: Option<String>,
}

/// The design temperatures accepted, °C (decided 2026-12-06: from −50 to
/// 250 °C; before, 0 °C up).
pub const TEMPERATURE_RANGE: std::ops::RangeInclusive<f64> = -50.0..=250.0;

/// The note every spotted route carries when it keeps the clearance in
/// the design condition only.
pub const ONE_CONDITION_NOTE: &str = "the ground clearance is kept in this one design condition \
     only: check the saved line in all its weather cases (Vertical clearances)";

/// Said whenever uplift is checked: only the conditions chosen are
/// checked, and a colder case left out pulls harder (the safe side
/// needs the line's coldest case among them).
pub const UPLIFT_CONDITIONS_NOTE: &str = "NOT ON THE SAFE SIDE unless the line's coldest \
     weather case is the design condition or a case chosen: uplift is checked in these \
     conditions only; a colder case left out has a higher tension, which pulls a structure in a \
     hollow up harder; choose the coldest case in Also checked in (--check-case), and check the \
     saved line's structure loads in all its weather cases";

/// Said while no rule file's point rules are kept (obstacles in plan):
/// removed by [`crate::targets::add_obstacles`].
pub const NO_OBSTACLES_NOTE: &str = "NOT ON THE SAFE SIDE: obstacles in plan not checked (no \
     clearance rule file chosen): coded survey objects, buildings or vegetation nearer the wire \
     than their rules allow are not seen, only the ground; choose the rule file (Obstacles, \
     --rules), or check the saved line (Vertical and Radial clearances)";

/// Said of every run: the allowable spans and swings in every condition.
pub const SPANS_NOTE: &str = "the structures' allowable wind and weight spans and their strings' \
     swing limits are checked in the design condition and in every case chosen (the weight span: \
     the wire's vertical load at the structure over its vertical load per metre, the wire swung \
     by the wind in its own plane; the wind span the same in every condition); not in any other \
     weather case: check the saved line's structures (Structure checks) in all its load cases";

/// Said when a string's swing is checked: across the line only.
pub const SWING_NOTE: &str = "NOT ON THE SAFE SIDE: the strings' swing is checked across the \
     line only, from one tension in every span and the spotted wire's loads: in the saved line the \
     spans' tensions differ, which swings a string along the line too (its whole swing larger), \
     and the strings of other wires (earth wires) swing by their own loads; check the saved line \
     (String checks) with the strings' swing limits";

/// The most spotting rounds of a run with weather cases besides the
/// design condition ([`spot_route`]).
pub const MAX_ROUNDS: usize = 4;

impl RouteOptions {
    /// The design condition: the weather case given, else still air at
    /// [`RouteOptions::temperature`].
    pub fn condition(&self) -> ohl_weather::WeatherCase {
        self.weather.clone().unwrap_or_else(|| {
            ohl_weather::WeatherCase::still(
                "still air",
                ohl_core::units::Temperature::from_celsius(self.temperature),
            )
        })
    }
}

/// The loads per metre of `cable` in `condition` at its temperature: the
/// own weight (conserved as it lengthens, decision 2026-10-21), the ice
/// and the wind (N/m).
fn condition_loads(
    cable: &ohl_cables::Cable,
    condition: &ohl_weather::WeatherCase,
) -> (f64, f64, f64) {
    let weight = cable.weight_at(condition.temperature);
    let load = condition.wire_load(cable.diameter, weight);
    (
        weight.si(),
        load.vertical.si() - weight.si(),
        load.horizontal.si(),
    )
}

/// A spotting problem built from a route.
#[derive(Debug, Clone, PartialEq)]
pub struct RouteProblem {
    /// The problem.
    pub problem: Problem,
    /// The route's centreline (stations are along it).
    pub centreline: Vec<Point>,
    /// The alignment spotted along.
    pub route: AlignmentView,
    /// What was assumed or left out.
    pub notes: Vec<String>,
    /// The conditions of [`Problem::cases`] by name, in order: the design
    /// condition first (when there are cases), then the cases chosen.
    pub condition_names: Vec<String>,
    /// The design condition's name (also without cases).
    pub design_name: String,
    /// The highest wire point a structure can have, m: the route's highest
    /// ground plus the candidates' highest wire point (the height the
    /// obstacle rules' altitude is taken at, never below the wire).
    pub wire_top: f64,
}

impl RouteProblem {
    /// The name of a condition of the run. A stricter round checks the
    /// cases of two rounds, one after the other, so case *k* is
    /// `condition_names[k % len]` ([`spot_route`]).
    pub fn condition_name(&self, c: Condition) -> &str {
        match c {
            Condition::Design => self
                .condition_names
                .first()
                .map_or(self.design_name.as_str(), |n| n),
            Condition::Case(k) if !self.condition_names.is_empty() => {
                &self.condition_names[k % self.condition_names.len()]
            }
            Condition::Case(_) => "?",
        }
    }
}

fn length2(a: Point, b: Point) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The ground under a polyline: (station, elevation), every edge of the
/// surface crossed; holes in the surface are bridged in a straight line
/// and counted (the second value).
pub fn ground_profile(centre: &[Point], terrain: &Terrain) -> (Vec<[f64; 2]>, usize) {
    let mut out: Vec<[f64; 2]> = Vec::new();
    let mut gaps = 0;
    let mut start = 0.0;
    for w in centre.windows(2) {
        let len = length2(w[0], w[1]);
        if len == 0.0 {
            continue;
        }
        for run in terrain.profile([w[0][0], w[0][1]], [w[1][0], w[1][1]]) {
            for (k, g) in run.iter().enumerate() {
                let p = [start + g.t * len, g.point[2]];
                match out.last() {
                    Some(q) if p[0] - q[0] < 1e-6 => {}
                    Some(q) => {
                        if k == 0 && p[0] - q[0] > 1e-3 {
                            gaps += 1;
                        }
                        out.push(p);
                    }
                    None => out.push(p),
                }
            }
        }
        start += len;
    }
    (out, gaps)
}

/// Deflection at the inner points of a polyline, degrees (right turns
/// positive).
fn deflections(centre: &[Point]) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let mut start = 0.0;
    for k in 1..centre.len().saturating_sub(1) {
        start += length2(centre[k - 1], centre[k]);
        let (ax, ay) = (
            centre[k][0] - centre[k - 1][0],
            centre[k][1] - centre[k - 1][1],
        );
        let (bx, by) = (
            centre[k + 1][0] - centre[k][0],
            centre[k + 1][1] - centre[k][1],
        );
        let angle = -(ax * by - ay * bx).atan2(ax * bx + ay * by).to_degrees();
        out.push((start, angle));
    }
    out
}

/// The suspension strings of a type (with an extension) whose swing
/// across the line is checked: each hanging alone at its wire point (not a
/// strain string, a post or a V-string's leg), with a swing limit of its
/// own or of its insulator (the smaller of `max_swing` and
/// `max_swing_across`), its weight and wind area; and how many such
/// strings give no limit (not checked).
pub fn string_swings(
    t: &ohl_structures::StructureType,
    extension: Option<&str>,
    insulators: &InsulatorLibrary,
) -> Result<(Vec<StringSwing>, usize), String> {
    let mut out: Vec<StringSwing> = Vec::new();
    let mut unlimited = 0;
    let mut add = |limits: ohl_structures::InsulatorLimits, weight: f64, area: f64| {
        let max = [limits.max_swing_deg, limits.max_swing_across_deg]
            .into_iter()
            .flatten()
            .filter(|a| *a > 0.0)
            .reduce(f64::min);
        match max {
            Some(m) => {
                let s = StringSwing::new(m, weight, area);
                if !out.contains(&s) {
                    out.push(s);
                }
            }
            None => unlimited += 1,
        }
    };
    for a in t.place([0.0; 3], 0.0, extension, insulators)? {
        let assembly = a.insulator.as_deref().and_then(|i| insulators.get(i));
        let post = assembly.is_some_and(|x| x.kind == ohl_structures::AssemblyKind::Post);
        if a.strain || a.legs.is_some() || post {
            continue;
        }
        add(
            assembly.map(|x| x.limits()).unwrap_or_default(),
            a.insulator_weight,
            assembly.map_or(0.0, |x| x.wind_area.si()),
        );
    }
    let placed = t.place_strings([0.0; 3], 0.0, extension, insulators)?;
    for st in &placed.strings {
        let alone = placed.strings.iter().filter(|x| x.wire == st.wire).count() == 1;
        if st.strain || st.post || !alone {
            continue;
        }
        let assembly = st.insulator.as_deref().and_then(|i| insulators.get(i));
        if assembly.is_some_and(|x| x.kind != ohl_structures::AssemblyKind::Suspension) {
            continue;
        }
        let area = if st.wind_area > 0.0 {
            st.wind_area
        } else {
            assembly.map_or(0.0, |x| x.wind_area.si())
        };
        add(
            st.limits
                .or(assembly.map(|x| x.limits()).unwrap_or_default()),
            st.weight,
            area,
        );
    }
    Ok((out, unlimited))
}

/// The candidates: every type of `types` with a price in `cost`, as it is
/// and with each priced extension; with each its number of wire points and
/// their extent (the farthest from the structure's axis in plan and the
/// highest above the ground, m).
pub fn candidates(
    types: &StructureLibrary,
    insulators: &InsulatorLibrary,
    cost: &CostData,
    notes: &mut Vec<String>,
) -> Vec<(Candidate, usize, [f64; 2])> {
    let mut out = Vec::new();
    // (A version of a type that a route's library set holds is no type of its
    // own: on that route the type itself is read as it.)
    let version = |id: &str| {
        let entry = ohl_line::route_libraries::entry_of(id);
        entry != id && types.get(entry).is_some()
    };
    for t in types.iter().filter(|t| !version(&t.id)) {
        let extensions =
            std::iter::once(None).chain(t.extensions.iter().map(|e| Some(e.name.as_str())));
        for ext in extensions {
            let Some(price) = cost.structure_total(&t.id, ext) else {
                continue;
            };
            let placed = match t.wire_ends([0.0; 3], 0.0, ext, insulators) {
                Ok(p) if !p.is_empty() => p,
                Ok(_) => {
                    notes.push(format!("{}: no attachments, not used", t.id));
                    continue;
                }
                Err(e) => {
                    notes.push(format!("{e}; not used"));
                    continue;
                }
            };
            let height = placed
                .iter()
                .map(|(_, wire, _)| wire[2])
                .fold(f64::INFINITY, f64::min);
            let extent = placed.iter().fold([0.0_f64, 0.0_f64], |e, (_, w, _)| {
                [e[0].max(w[0].hypot(w[1])), e[1].max(w[2])]
            });
            let (swings, unlimited) = match string_swings(t, ext, insulators) {
                Ok(x) => x,
                Err(e) => {
                    notes.push(format!("{e}; not used"));
                    continue;
                }
            };
            if unlimited > 0 && ext.is_none() {
                notes.push(format!(
                    "{}: {unlimited} suspension string(s) without a swing limit (max_swing, \
                     max_swing_across): their swing is not checked",
                    t.id
                ));
            }
            out.push((
                Candidate {
                    structure_type: t.id.clone(),
                    extension: ext.map(str::to_owned),
                    height,
                    cost: price,
                    dead_end: placed.iter().all(|(_, _, strain)| *strain),
                    capacity: t.capacity.clone(),
                    swings,
                },
                placed.len(),
                extent,
            ));
        }
    }
    out
}

/// The spotting problem along a route of `line`.
pub fn route_problem(
    line: &Line,
    terrain: &Terrain,
    types: &StructureLibrary,
    insulators: &InsulatorLibrary,
    cables: &ohl_cables::Library,
    cost: &CostData,
    options: &RouteOptions,
) -> Result<RouteProblem, String> {
    let route = line
        .alignment_views()
        .into_iter()
        .find(|r| r.id == options.route)
        .ok_or_else(|| format!("no route \"{}\" in the line", options.route))?;
    let centreline = route.centreline(line);
    if centreline.len() < 2 {
        return Err(format!("route {}: needs two points or more", route.id));
    }
    let total: f64 = centreline.windows(2).map(|w| length2(w[0], w[1])).sum();
    // What spotting leaves out, not on the safe side (2026-11-08).
    let mut notes = vec![
        "NOT ON THE SAFE SIDE: one catenary of the given tension for every span, in the \
         vertical plane over the centreline — real spans differ in tension, the outer phases \
         hang beside it and the wind swings them aside: check the placement as a line"
            .to_owned(),
    ];
    let (ground, gaps) = ground_profile(&centreline, terrain);
    if gaps > 0 {
        notes.push(format!(
            "NOT ON THE SAFE SIDE: {gaps} hole(s) in the terrain along the route bridged in a \
             straight line (a hump in a hole is missed, so the ground clearance can be smaller \
             than shown; fill the terrain there)"
        ));
    }
    let covered = |s: f64| {
        ground.first().is_some_and(|g| g[0] <= s + 1e-3)
            && ground.last().is_some_and(|g| g[0] >= s - 1e-3)
    };
    if !(covered(0.0) && covered(total)) {
        return Err(format!(
            "route {}: the terrain does not cover it from end to end ({total:.0} m)",
            route.id
        ));
    }
    let cable = cables
        .get(&options.cable)
        .ok_or_else(|| format!("wire type {} not in the wire library", options.cable))?;
    let condition = options.condition();
    let t = condition.temperature.celsius();
    if !TEMPERATURE_RANGE.contains(&t) {
        return Err(format!(
            "design temperature {t} °C: give {} to {} °C",
            TEMPERATURE_RANGE.start(),
            TEMPERATURE_RANGE.end()
        ));
    }
    let (own, ice, wind) = condition_loads(cable, &condition);
    // The catenary's load per metre: the own weight and the ice, and with
    // wind their resultant with it (Conservative: the whole sag of the
    // swung wire taken as vertical; its vertical part is smaller by the
    // cosine of the swing angle).
    let weight = (own + ice).hypot(wind);
    notes.push(match &options.weather {
        None => format!("design condition: still air at {t} °C, the bare wire"),
        Some(c) => format!(
            "design condition: weather case {} ({})",
            c.name,
            c.summary()
        ),
    });
    if wind > 0.0 {
        notes.push(format!(
            "Conservative: with the wind of the design condition the wire's whole sag is taken \
             as vertical (its load {weight:.2} N/m, the weight and ice with the wind); a swung \
             wire's vertical sag is smaller by the cosine of its swing angle (here {:.1}°)",
            wind.atan2(own + ice).to_degrees()
        ));
    }
    for c in &options.cases {
        if !TEMPERATURE_RANGE.contains(&c.temperature.celsius()) {
            return Err(format!(
                "weather case {}: {} °C: give {} to {} °C",
                c.name,
                c.temperature.celsius(),
                TEMPERATURE_RANGE.start(),
                TEMPERATURE_RANGE.end()
            ));
        }
    }
    let design_name = match &options.weather {
        None => format!("still air at {t} °C"),
        Some(c) => c.name.clone(),
    };
    let condition_names: Vec<String> = if options.cases.is_empty() && !options.uplift {
        Vec::new()
    } else {
        std::iter::once(design_name.clone())
            .chain(options.cases.iter().map(|c| c.name.clone()))
            .collect()
    };
    if options.cases.is_empty() {
        notes.push(ONE_CONDITION_NOTE.to_owned());
    } else {
        notes.push(format!(
            "the ground clearance is kept in the design condition and in {}, each at the \
             tension the spotted spans give it (one tension section strung to the design \
             tension in the design condition); not in any other weather case: check the saved \
             line in all its weather cases (Vertical clearances)",
            options
                .cases
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if options.uplift {
        notes.push(
            "uplift checked: no structure with a suspension string has a weight span below 0 in \
             the design condition or a case chosen; dead-ends are not checked (their strings pull \
             along the line)"
                .to_owned(),
        );
        notes.push(UPLIFT_CONDITIONS_NOTE.to_owned());
    } else {
        notes.push(
            "uplift not checked: a structure can be pulled up in a cold case (tick Uplift, or \
             check the saved line's structure loads)"
                .to_owned(),
        );
    }
    notes.push(NO_OBSTACLES_NOTE.to_owned());
    let found = candidates(types, insulators, cost, &mut notes);
    if found.is_empty() {
        return Err("no structure type has a price in the cost file".into());
    }
    notes.push(SPANS_NOTE.to_owned());
    if found.iter().any(|(c, _, _)| !c.swings.is_empty()) {
        notes.push(SWING_NOTE.to_owned());
    }
    let conductors = options
        .conductors
        .unwrap_or_else(|| found.iter().map(|(_, n, _)| *n as u32).min().unwrap_or(1));
    let cable_price = cost.cable(&options.cable).map_or_else(
        || {
            notes.push(format!(
                "wire type {}: no price, wire not costed",
                options.cable
            ));
            0.0
        },
        |p| p.price_per_m + p.stringing_per_m.unwrap_or(0.0),
    );
    let max_span = options.max_span.unwrap_or_else(|| {
        let widest = found
            .iter()
            .filter_map(|(c, _, _)| c.capacity.as_ref()?.spans.first().map(|s| s.wind_span.si()))
            .fold(0.0, f64::max);
        if widest > 0.0 { 2.0 * widest } else { 1000.0 }
    });
    let mut required: Vec<RequiredPoint> = deflections(&centreline)
        .into_iter()
        .filter(|(_, a)| a.abs() > 1e-3)
        .map(|(station, angle_deg)| RequiredPoint {
            station,
            angle_deg,
            only: Vec::new(),
            pinned: false,
        })
        .collect();
    pin(
        &mut required,
        &options.pinned,
        &found,
        total,
        &route,
        &mut notes,
    )?;
    // The cases' first estimate: one level span of half the longest span
    // (refined by the spans found, [`spot_route`]).
    let cases = if condition_names.is_empty() {
        Vec::new()
    } else {
        let estimate = [ohl_sagtension::SpanGeometry::level(
            ohl_core::units::Length::from_si(max_span / 2.0),
        )];
        case_parameters(cable, options, &condition_names, &estimate)?
    };
    let half_width = found.iter().map(|(_, _, e)| e[0]).fold(0.0, f64::max);
    let wire_top = ground
        .iter()
        .map(|g| g[1])
        .fold(f64::NEG_INFINITY, f64::max)
        + found.iter().map(|(_, _, e)| e[1]).fold(0.0, f64::max);
    Ok(RouteProblem {
        problem: Problem {
            ground,
            required,
            forbidden: options.forbidden.clone(),
            candidates: found.into_iter().map(|(c, _, _)| c).collect(),
            step: options.step,
            max_span,
            min_span: options.min_span,
            clearance: options.clearance,
            horizontal_tension: options.horizontal_tension,
            // Per metre of the cable at the condition's temperature, as
            // the spotted sections are strung (decision 2026-10-21), with
            // the condition's ice and wind.
            weight,
            design_cos: (own + ice) / weight,
            wind_pressure: condition.wind_pressure.si(),
            cases,
            uplift: options.uplift,
            obstacles: crate::Obstacles {
                half_width,
                ..Default::default()
            },
            span_cost: cost.labour.per_span.unwrap_or(0.0),
            wire_cost_per_m: cable_price * f64::from(conductors),
        },
        centreline,
        route,
        notes,
        condition_names,
        design_name,
        wire_top,
    })
}

/// The structures the user pins added to the alignment points
/// `required` (one at an alignment point takes its angle), each limited to
/// the candidates of its type when it gives one; said in `notes`.
fn pin(
    required: &mut Vec<RequiredPoint>,
    pins: &[Pin],
    found: &[(Candidate, usize, [f64; 2])],
    total: f64,
    route: &AlignmentView,
    notes: &mut Vec<String>,
) -> Result<(), String> {
    if pins.is_empty() {
        return Ok(());
    }
    let shown = |s: f64| route.stationing.shown(s);
    let mut said = Vec::new();
    for p in pins {
        if !(p.station > 1e-3 && p.station < total - 1e-3) {
            return Err(format!(
                "pinned structure at {:.1} m: pin inside the route only (its ends always carry a \
                 dead-end)",
                shown(p.station)
            ));
        }
        let only: Vec<usize> = match &p.structure_type {
            None => Vec::new(),
            Some(t) => {
                let only: Vec<usize> = found
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.0.structure_type == *t)
                    .map(|(k, _)| k)
                    .collect();
                if only.is_empty() {
                    return Err(format!(
                        "pinned structure at {:.1} m: type {t} is no candidate (not in the \
                         structure library, or no price in the cost file)",
                        shown(p.station)
                    ));
                }
                only
            }
        };
        match required
            .iter_mut()
            .find(|r| (r.station - p.station).abs() < 1e-3)
        {
            Some(r) if r.pinned => {
                return Err(format!(
                    "two structures pinned at {:.1} m: give one",
                    shown(p.station)
                ));
            }
            Some(r) => {
                r.only = only;
                r.pinned = true;
            }
            None => required.push(RequiredPoint {
                station: p.station,
                angle_deg: 0.0,
                only,
                pinned: true,
            }),
        }
        said.push(match &p.structure_type {
            Some(t) => format!("{:.1} m ({t})", shown(p.station)),
            None => format!("{:.1} m", shown(p.station)),
        });
    }
    required.sort_by(|a, b| a.station.total_cmp(&b.station));
    notes.push(format!(
        "structures pinned and kept: at {}; the rest placed between (a pinned structure ends \
         the spans beside it there, which can cost more than the free optimum)",
        said.join(", ")
    ));
    Ok(())
}

/// The catenary parameters of the design condition and of every case of
/// `options` (in that order, named by `names`) over `spans`, strung as one
/// tension section to the design tension in the design condition (linear
/// elastic, equal horizontal tension; [`ohl_sagtension::TensionSection`]):
/// each case's parameter the smallest over the spans (its clearance), its
/// vertical parameter the largest (the vertical load only), its vertical
/// load and wind pressure.
fn case_parameters(
    cable: &ohl_cables::Cable,
    options: &RouteOptions,
    names: &[String],
    spans: &[ohl_sagtension::SpanGeometry],
) -> Result<Vec<CheckCase>, String> {
    use ohl_core::units::{Force, ForcePerLength};
    use ohl_sagtension::{ElasticCable, LoadState, TensionSection};
    let design = options.condition();
    let (own, ice, wind) = condition_loads(cable, &design);
    let h = options.horizontal_tension;
    let at = ForcePerLength::from_si;
    let mut out = vec![CheckCase {
        name: names[0].clone(),
        parameter: h / (own + ice).hypot(wind),
        vertical_parameter: h / (own + ice),
        vertical_load: own + ice,
        wind_pressure: design.wind_pressure.si(),
    }];
    if options.cases.is_empty() {
        return Ok(out);
    }
    let elastic = ElasticCable {
        axial_stiffness: cable.axial_stiffness(),
        thermal_expansion: cable.thermal_expansion(),
    };
    let t = design.temperature;
    let section = TensionSection::from_known_state(
        spans.to_vec(),
        elastic,
        LoadState::loaded(at(own), at(ice), at(wind), t),
        Force::from_si(h),
    )
    .map_err(|e| format!("the weather cases from the design condition: {e}"))?;
    for (case, name) in options.cases.iter().zip(&names[1..]) {
        // The own weight per metre at the design temperature (that of the
        // known state, conserved as it lengthens); the case's ice and wind.
        let (_, ice_k, wind_k) = condition_loads(cable, case);
        let solved = section
            .solve(
                LoadState::loaded(at(own), at(ice_k), at(wind_k), case.temperature),
                &ohl_sagtension::catenary::default_solver_budget(),
            )
            .map_err(|e| format!("weather case {}: {e}", case.name))?;
        let (mut sag, mut up) = (f64::INFINITY, 0.0_f64);
        for s in &solved.spans {
            let (hk, w) = (s.catenary.horizontal_tension.si(), s.catenary.weight.si());
            sag = sag.min(hk / w);
            up = up.max(hk / (w * w - wind_k * wind_k).max(1e-12).sqrt());
        }
        out.push(CheckCase {
            name: name.clone(),
            parameter: sag,
            vertical_parameter: up,
            vertical_load: own + ice_k,
            wind_pressure: case.wind_pressure.si(),
        });
    }
    Ok(out)
}

/// The spans of a result between the lowest wire points of its
/// structures.
fn result_spans(rp: &RouteProblem, result: &Spotting) -> Vec<ohl_sagtension::SpanGeometry> {
    use ohl_core::units::Length;
    let wire = |p: &crate::Placed| p.ground + rp.problem.candidates[p.candidate].height;
    result
        .structures
        .windows(2)
        .map(|w| {
            ohl_sagtension::SpanGeometry::inclined(
                Length::from_si(w[1].station - w[0].station),
                Length::from_si(wire(&w[1]) - wire(&w[0])),
            )
        })
        .collect()
}

/// How a run with several conditions went ([`spot_route`]).
#[derive(Debug, Clone, PartialEq)]
pub struct RouteRun {
    /// The proposal.
    pub result: Spotting,
    /// Spotting rounds taken.
    pub rounds: usize,
    /// Whether the proposal keeps every limit in every condition at the
    /// tensions its own spans give ([`Problem::evaluate`] with them);
    /// false: what it breaks is in the notes (NOT KEPT).
    pub kept: bool,
}

/// Spots the route ([`crate::spot`]) and, with weather cases besides the
/// design condition, refines the cases' tensions by the spans found.
///
/// Each case's tension depends on the spans (one tension section strung
/// in the design condition), so a round spots with the cases' parameters
/// of the spans of the round before (the first: one level span of half the
/// longest span), and the placement found is then checked with the
/// parameters its own spans give ([`Problem::evaluate`]). A placement that
/// keeps every limit with them is kept (the cheapest of the rounds); the
/// rounds stop when the parameters no longer change, after
/// [`MAX_ROUNDS`], or when one finds nothing. A round whose placement
/// breaks a limit makes the next one stricter: each case's smaller
/// parameter of the two (more sag) and larger uplift parameter. When no
/// round's placement keeps every limit, the last is given with what it
/// breaks said (NOT KEPT) — never claimed.
///
/// `limit` is the time of the whole run; `token` cancels it. On return
/// `rp.problem.cases` are those of the proposal's own spans and its notes
/// say the rounds.
pub fn spot_route(
    rp: &mut RouteProblem,
    cables: &ohl_cables::Library,
    options: &RouteOptions,
    limit: std::time::Duration,
    token: Option<&ohl_core::budget::CancelToken>,
) -> Result<RouteRun, String> {
    spot_route_with(rp, cables, options, limit, token, None)
}

/// [`spot_route`], saying how far it is in `progress`: the round under way
/// ([`MAX_ROUNDS`] at most; 1 without weather cases) and its states done
/// ([`crate::spot_with`]).
pub fn spot_route_with(
    rp: &mut RouteProblem,
    cables: &ohl_cables::Library,
    options: &RouteOptions,
    limit: std::time::Duration,
    token: Option<&ohl_core::budget::CancelToken>,
    progress: Option<&crate::Progress>,
) -> Result<RouteRun, String> {
    use std::sync::atomic::Ordering::Relaxed;
    let started = std::time::Instant::now();
    let budget = || {
        let left = limit.saturating_sub(started.elapsed());
        let b = crate::default_budget().time_limit(left);
        match token {
            Some(t) => b.cancel_token(t.clone()),
            None => b,
        }
    };
    if options.cases.is_empty() {
        if let Some(p) = progress {
            p.round.store(1, Relaxed);
        }
        let result =
            crate::spot_with(&rp.problem, &budget(), progress).map_err(|e| e.to_string())?;
        rp.notes
            .extend(crate::targets::obstacle_lines(rp, &result).1);
        return Ok(RouteRun {
            result,
            rounds: 1,
            kept: true,
        });
    }
    let cable = cables
        .get(&options.cable)
        .ok_or_else(|| format!("wire type {} not in the wire library", options.cable))?;
    let names = rp.condition_names.clone();
    let rule_conditions: Vec<Vec<Condition>> = rp
        .problem
        .obstacles
        .rules
        .iter()
        .map(|r| r.conditions.clone())
        .collect();
    let mut best: Option<(Spotting, Vec<CheckCase>)> = None;
    let mut last: Option<(Spotting, Vec<CheckCase>, String)> = None;
    let mut rounds = 0;
    let (mut states, mut elapsed) = (0, std::time::Duration::ZERO);
    while rounds < MAX_ROUNDS {
        rounds += 1;
        if let Some(p) = progress {
            p.round.store(rounds, Relaxed);
        }
        let result = match crate::spot_with(&rp.problem, &budget(), progress) {
            Ok(r) => r,
            // A stricter round that finds nothing: the rounds before stand.
            Err(SpotError::Infeasible(_)) if best.is_some() || last.is_some() => break,
            Err(e) => return Err(e.to_string()),
        };
        states += result.states;
        elapsed += result.elapsed;
        let exact = case_parameters(cable, options, &names, &result_spans(rp, &result))?;
        let placement: Vec<(f64, usize)> = result
            .structures
            .iter()
            .map(|p| (p.station, p.candidate))
            .collect();
        // Against the cases of the round before (the last of a stricter
        // round's two).
        let before = &rp.problem.cases[rp.problem.cases.len() - exact.len()..];
        let same = exact.iter().zip(before).all(|(a, b)| {
            (a.parameter - b.parameter).abs() <= 1e-9 * b.parameter
                && (a.vertical_parameter - b.vertical_parameter).abs()
                    <= 1e-9 * b.vertical_parameter
        });
        // Checked with its own spans' cases (swapped in: the problem, its
        // obstacles too, not copied).
        let spotted_with = std::mem::replace(&mut rp.problem.cases, exact.clone());
        let checked = rp.problem.evaluate(&placement);
        rp.problem.cases = spotted_with;
        match checked {
            Ok(mut kept) => {
                kept.stations = result.stations;
                if best
                    .as_ref()
                    .is_none_or(|(b, _)| kept.total < b.total - 1e-9)
                {
                    best = Some((kept, exact.clone()));
                }
                if same {
                    break;
                }
                // Spot again with the tensions of these spans.
                rp.problem.cases = exact;
            }
            Err(broken) => {
                // Stricter: the cases of both rounds checked (the smaller
                // parameter's clearance, the weight spans and swings of
                // both tensions), the cases of a round one after the other
                // ([`RouteProblem::condition_name`]).
                let mut stricter = std::mem::take(&mut rp.problem.cases);
                let offset = stricter.len();
                stricter.extend(exact.iter().cloned());
                // The obstacle rules in the added cases as in theirs.
                for (r, own) in rp.problem.obstacles.rules.iter_mut().zip(&rule_conditions) {
                    r.conditions.extend(own.iter().filter_map(|c| match c {
                        Condition::Case(k) => Some(Condition::Case(k + offset)),
                        Condition::Design => None,
                    }));
                }
                last = Some((result, exact, broken));
                rp.problem.cases = stricter;
            }
        }
    }
    let (mut result, cases, kept) = match (best, last) {
        (Some((r, c)), _) => (r, c, true),
        (None, Some((r, c, broken))) => {
            rp.notes.push(format!(
                "NOT KEPT: with the tensions its own spans give in the weather cases, the \
                 proposal breaks a limit ({broken}) after {rounds} round(s): the clearance or \
                 uplift shown is not met — give a smaller step, more types or the case of the \
                 largest sag as the design condition"
            ));
            (r, c, false)
        }
        (None, None) => return Err("spotting found no placement".into()),
    };
    rp.problem.cases = cases;
    for (r, own) in rp.problem.obstacles.rules.iter_mut().zip(rule_conditions) {
        r.conditions = own;
    }
    result.states = states;
    result.elapsed = elapsed;
    rp.notes.push(format!(
        "the weather cases' tensions refined by the spans found: {rounds} spotting round(s) \
         (at most {MAX_ROUNDS}), {:.2?} in all",
        started.elapsed()
    ));
    rp.notes
        .extend(crate::targets::obstacle_lines(rp, &result).1);
    Ok(RouteRun {
        result,
        rounds,
        kept,
    })
}

/// Direction of the centreline at a station (bisector at its points),
/// degrees counter-clockwise from east.
fn heading(centre: &[Point], station: f64) -> f64 {
    let mut start = 0.0;
    let mut dirs = Vec::new();
    for w in centre.windows(2) {
        let len = length2(w[0], w[1]);
        if len == 0.0 {
            continue;
        }
        let d = [(w[1][0] - w[0][0]) / len, (w[1][1] - w[0][1]) / len];
        if station >= start - 1e-6 && station <= start + len + 1e-6 {
            dirs.push(d);
        }
        start += len;
    }
    let (x, y) = dirs
        .iter()
        .fold((0.0, 0.0), |(x, y), d| (x + d[0], y + d[1]));
    y.atan2(x).to_degrees()
}

/// The horizontal tension (N) the spotted sections are strung to in still
/// air at the design condition's temperature, and how it was found (none:
/// the design condition is still air, the design tension itself).
///
/// With ice or wind in the design condition, the tension that gives the
/// design tension in it: the spans between the lowest wire points of the
/// spotted structures taken as one tension section in the blocks (equal
/// horizontal tension in every span), linear elastic
/// ([`TensionSection`](ohl_sagtension::TensionSection)), from the design
/// condition back to the bare wire at the same temperature.
pub fn stringing_tension(
    rp: &RouteProblem,
    result: &Spotting,
    cables: &ohl_cables::Library,
    options: &RouteOptions,
) -> Result<(f64, Option<String>), String> {
    use ohl_core::units::{Force, ForcePerLength, Length};
    use ohl_sagtension::{ElasticCable, LoadState, SpanGeometry, TensionSection};
    let condition = options.condition();
    let cable = cables
        .get(&options.cable)
        .ok_or_else(|| format!("wire type {} not in the wire library", options.cable))?;
    let (own, ice, wind) = condition_loads(cable, &condition);
    let h = options.horizontal_tension;
    if ice == 0.0 && wind == 0.0 {
        return Ok((h, None));
    }
    let wire = |p: &crate::Placed| p.ground + rp.problem.candidates[p.candidate].height;
    let spans: Vec<SpanGeometry> = result
        .structures
        .windows(2)
        .map(|w| {
            SpanGeometry::inclined(
                Length::from_si(w[1].station - w[0].station),
                Length::from_si(wire(&w[1]) - wire(&w[0])),
            )
        })
        .collect();
    let elastic = ElasticCable {
        axial_stiffness: cable.axial_stiffness(),
        thermal_expansion: cable.thermal_expansion(),
    };
    let t = condition.temperature;
    let at = |f: f64| ForcePerLength::from_si(f);
    let section = TensionSection::from_known_state(
        spans,
        elastic,
        LoadState::loaded(at(own), at(ice), at(wind), t),
        Force::from_si(h),
    )
    .map_err(|e| format!("the stringing from the design condition: {e}"))?;
    let bare = section
        .solve(
            LoadState::bare(at(own), t),
            &ohl_sagtension::catenary::default_solver_budget(),
        )
        .map_err(|e| format!("the stringing from the design condition: {e}"))?
        .horizontal_tension
        .si();
    Ok((
        bare,
        Some(format!(
            "NOT ON THE SAFE SIDE: strung to {:.2} kN at {:.1} °C in still air, the tension \
             giving the design tension {:.2} kN in {} over the spotted spans as one tension \
             section (linear elastic) — the saved line's own solve (stress-strain curves and \
             creep, the strings' swing, each span's tension) can give a smaller tension and a \
             larger sag in that case: check the saved line in all its weather cases (Vertical \
             clearances)",
            bare / 1000.0,
            t.celsius(),
            h / 1000.0,
            condition.name
        )),
    ))
}

/// A new line with the spotted structures along the route (`T1`, `T2`, …,
/// typed, local x to the right of the line) and one section per
/// attachment (set, phase) every structure has, strung in still air at the
/// design condition's temperature to the design tension — or, with ice or
/// wind in the design condition, to the tension giving the design tension
/// in it ([`stringing_tension`]; its note added to `rp`'s notes). The rest
/// of `line` (other routes, its structures, sections and electrical
/// systems) is not carried over; its name and coordinate system are.
pub fn spotted_line(
    line: &Line,
    rp: &mut RouteProblem,
    result: &Spotting,
    types: &StructureLibrary,
    cables: &ohl_cables::Library,
    options: &RouteOptions,
) -> Result<Line, String> {
    let (tension, note) = stringing_tension(rp, result, cables, options)?;
    rp.notes.extend(note);
    let temperature = options.condition().temperature.celsius();
    let mut out = line.clone();
    out.name = format!("{} (spotted)", line.name);
    out.structures = result
        .structures
        .iter()
        .enumerate()
        .map(|(k, p)| {
            let c = &rp.problem.candidates[p.candidate];
            let xy = point_at(&rp.centreline, p.station, 0.0);
            Structure {
                orientation_deg: heading(&rp.centreline, p.station) - 90.0,
                structure_type: Some(c.structure_type.clone()),
                extension: c.extension.clone(),
                ..Structure::new(format!("T{}", k + 1), [xy[0], xy[1], p.ground])
            }
        })
        .collect();
    // Wire points every chosen type has, by set.
    let mut common: Option<BTreeSet<u32>> = None;
    for s in &out.structures {
        let set: BTreeSet<u32> = s
            .structure_type
            .as_deref()
            .and_then(|t| types.get(t))
            .map(|t| t.sets().into_iter().collect())
            .unwrap_or_default();
        common = Some(match common {
            None => set,
            Some(c) => c.intersection(&set).copied().collect(),
        });
    }
    out.sections = common
        .unwrap_or_default()
        .into_iter()
        .map(|set| Section {
            description: Default::default(),
            id: format!("W{set}"),
            cable: options.cable.clone(),
            circuit_name: String::new(),
            phase_label: String::new(),
            system: None,
            bundle: 1,
            bundle_spacing: None,
            bundle_rotation_deg: None,
            points: out
                .structures
                .iter()
                .map(|s| SectionPoint::new(s.id.clone(), set))
                .collect(),
            stringing: Stringing::Tension {
                condition: ohl_line::StrungAt::Initial,
                horizontal_tension: tension,
                temperature,
            },
            color: None,
            calculation: Default::default(),
            weather_groups: Vec::new(),
            wind_factors: Vec::new(),
            ice_factors: Vec::new(),
            fields: Default::default(),
            display_cases: Vec::new(),
            display_temperature_c: None,
            case_spans: Vec::new(),
            spreads: Default::default(),
            span_points: Default::default(),
        })
        .collect();
    out.jumpers.clear();
    out.systems.clear();
    out.alignment.clear();
    // The alignment spotted along, on its route; the structures stand on
    // it.
    let route = if rp.route.route.is_empty() {
        rp.route.id.clone()
    } else {
        rp.route.route.clone()
    };
    out.routes = vec![
        line.routes
            .iter()
            .find(|x| x.id == route)
            .cloned()
            .unwrap_or_else(|| Route::new(&route, &rp.route.name)),
    ];
    out.alignment_points.clear();
    let mut a = Alignment::new(&rp.route.id, &route, Vec::new());
    a.name = rp.route.name.clone();
    out.alignments = vec![a];
    out.set_alignment_points(&rp.route.id, rp.centreline.iter().map(|p| (*p, None)));
    Ok(out)
}

/// The result as a table: one row per structure and the costs.
pub fn report(rp: &RouteProblem, result: &Spotting, currency: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let governed = crate::governed::governed(&rp.problem, result);
    let _ = writeln!(
        out,
        "  {:>4}  {:>9}  {:<12} {:<5} {:>7}  {:>8}  {:>9}  {:>11}  {:<30}  span governed by",
        "#",
        "station m",
        "type",
        "ext",
        "angle°",
        "span m",
        "clear. m",
        "cost",
        "structure governed by",
    );
    for (k, p) in result.structures.iter().enumerate() {
        let c = &rp.problem.candidates[p.candidate];
        let span = result.spans.get(k);
        let row = format!(
            "  {:>4}  {:>9.1}  {:<12} {:<5} {:>7.1}  {:>8}  {:>9}  {:>11.2}  {:<30}  {}",
            k + 1,
            // As shown along the route (its start station and equations).
            rp.route.stationing.shown(p.station),
            c.structure_type,
            c.extension.as_deref().unwrap_or(""),
            p.angle_deg,
            span.map_or(String::new(), |s| format!("{:.1}", s.length)),
            span.map_or(String::new(), |s| format!("{:.2}", s.clearance)),
            c.cost,
            crate::governed::short(rp, &governed.structures[k]),
            governed
                .spans
                .get(k)
                .map_or(String::new(), |u| crate::governed::short(rp, u)),
        );
        let _ = writeln!(out, "{}", row.trim_end());
    }
    let _ = writeln!(
        out,
        "Structures {:.2} + spans {:.2} + wire {:.2} = {:.2} {currency}",
        result.structure_cost, result.span_cost, result.wire_cost, result.total
    );
    let _ = writeln!(
        out,
        "{} structures, {} candidate stations, {} states, {:.2?}",
        result.structures.len(),
        result.stations,
        result.states,
        result.elapsed
    );
    for line in conditions_summary(rp, result) {
        let _ = writeln!(out, "{line}");
    }
    for n in &rp.notes {
        let _ = writeln!(out, "note: {n}");
    }
    out
}

/// What governed, in words, when the run had weather cases or checked
/// uplift: the condition of the largest sag (every span's clearance), the
/// obstacles, the smallest weight span of a structure with a suspension
/// string and its condition, and the largest swing of a string for its
/// limit.
pub fn conditions_summary(rp: &RouteProblem, result: &Spotting) -> Vec<String> {
    let mut out = Vec::new();
    if rp.condition_names.len() > 1 {
        out.push(format!(
            "clearance governed by {} (the largest sag of the {} conditions)",
            rp.condition_name(result.clearance_condition),
            rp.condition_names.len()
        ));
    }
    out.extend(crate::targets::obstacle_lines(rp, result).0);
    if result.uplift {
        let least = result
            .structures
            .iter()
            .enumerate()
            .filter(|(_, p)| !rp.problem.candidates[p.candidate].dead_end)
            .min_by(|a, b| a.1.weight_smallest.0.total_cmp(&b.1.weight_smallest.0));
        out.push(match least {
            Some((k, p)) => format!(
                "uplift checked in every condition: smallest weight span {:.1} m at #{} in {}",
                p.weight_smallest.0,
                k + 1,
                rp.condition_name(p.weight_smallest.1)
            ),
            None => "uplift checked in every condition: no structure with a suspension string"
                .to_owned(),
        });
    }
    let swung = result
        .structures
        .iter()
        .enumerate()
        .filter_map(|(k, p)| Some((k, p.swing?)))
        .max_by(|a, b| (a.1.angle_deg / a.1.max_deg).total_cmp(&(b.1.angle_deg / b.1.max_deg)));
    if let Some((k, s)) = swung {
        out.push(format!(
            "string swing across the line checked in every condition: largest {:.1}° of its \
             {:.1}° at #{} in {}",
            s.angle_deg,
            s.max_deg,
            k + 1,
            rp.condition_name(s.condition)
        ));
    }
    out
}
