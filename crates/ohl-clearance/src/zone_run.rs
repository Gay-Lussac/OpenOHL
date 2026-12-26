// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A whole zone check, as the **Vertical clearances** and **Radial
//! clearances** windows and `ohl zones` run it ([`run_zone_check`]): the
//! sections of the rules' voltages (in the circuits chosen, by the method
//! chosen) solved in every wind position, then checked against the ground
//! and the points read around the wires.
//!
//! The points come from the caller ([`PointReader`]): this crate does not
//! read point clouds (`ohl_pointcloud::visit_around` reads a project's
//! cloud or a COPC file).

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use ohl_core::budget::Budget;
use ohl_line::Line;
use ohl_terrain::Terrain;
use ohl_terrain::scan::Gaps;

use crate::rules::CheckScope;
use crate::zone::{
    ArcCase, WindState, Zone, ZoneReport, ZoneRule, ZoneTargets, arc_cases, arc_polylines,
    check_zones, jumpers_needed, sections_needed, solve_states,
};
use crate::zone_progress::{Step, ZoneProgress};

/// Reads the points around the wires: `(polylines, reach, classes, budget,
/// visit)` — the wires in plan (x, y), the distance from them within which
/// points count (m), the LiDAR classes wanted; calls `visit(x, y, z,
/// class)` for each point.
pub type PointReader<'a> = dyn Fn(
        &[Vec<[f64; 2]>],
        f64,
        &[u8],
        &Budget,
        &mut dyn FnMut(f64, f64, f64, u8),
    ) -> Result<(), String>
    + 'a;

/// What a zone check found.
#[derive(Debug, Clone)]
pub struct ZoneCheckResult {
    /// The rules checked.
    pub rules: Vec<ZoneRule>,
    /// The wind positions.
    pub states: Vec<WindState>,
    /// The swing arcs' cases (empty: no arc).
    pub arcs: Vec<ArcCase>,
    /// The spans' (and jumpers') swing arcs checked (over every case).
    pub arc_spans: usize,
    /// The swing bands' margins, m: the spans' and the jumpers' (none: no
    /// arc).
    pub band_margin: Option<crate::positions::BandMargins>,
    /// The sections solved (ids).
    pub sections: Vec<String>,
    /// What was found.
    pub zone: ZoneReport,
    /// Sections that failed to solve.
    pub failed: Vec<String>,
    /// Time to solve the wind positions.
    pub solving: Duration,
    /// Time to check them (with the swing arcs made).
    pub checking: Duration,
    /// The cross-sections at the findings (roadmap O24 item 3:
    /// [`crate::zone_cut`]): the first [`crate::zone_cut::MAX_CUTS`]
    /// below their requirement, worst first, then each rule's lowest
    /// clearance.
    pub cuts: Vec<crate::zone_cut::ZoneCut>,
    /// Time to make them.
    pub cutting: Duration,
}

impl ZoneCheckResult {
    /// The findings below their requirement.
    pub fn violations(&self) -> usize {
        self.zone.findings.len()
    }

    /// The check in one line: "2 spans below a rule; 3 spans not all
    /// checked".
    pub fn summary(&self) -> String {
        let n = self.violations();
        let not = self
            .zone
            .not_checked
            .summary()
            .map_or(String::new(), |t| format!("; {t}"));
        format!(
            "{n} span{} below a rule{not}",
            if n == 1 { "" } else { "s" }
        )
    }
}

/// A zone check's report merged over the rules' calculations: the report,
/// the sections not solved, the swing arcs, the arc cases, the times.
type Merged = (
    ZoneReport,
    Vec<String>,
    usize,
    Vec<crate::zone_arc::ArcCase>,
    Duration,
    Duration,
    (Vec<crate::zone_cut::ZoneCut>, Duration),
);

/// Whether jumpers were checked on swing bands with no margin while no
/// wind steps solve them between the blowouts: their bands do not hold
/// them there ([`crate::zone::JUMPER_BAND_NOTE`]).
pub fn jumpers_unsafe(
    arc: Option<crate::positions::BandMargins>,
    states: &[WindState],
    arcs: &[crate::zone_arc::ZoneArc],
) -> bool {
    let stepped = states
        .iter()
        .any(|s| !s.band_only && !s.lifted_only && s.pressure > 0.0 && s.pressure < s.full - 1e-9);
    arc.is_some_and(|m| m.jumper <= 0.0)
        && !stepped
        && arcs.iter().any(|a| a.wire.section.starts_with("jumper:"))
}

/// The note of bands whose solved pressures lie further apart than
/// measured ([`crate::positions::band_levels_note`]): a case's band, its
/// wind not stepped, its still air, levels and full pressure more than
/// 200 Pa apart somewhere (no levels at all: the band of 2026-11-15).
pub fn fewer_band_levels(states: &[WindState], cases: &[ArcCase]) -> Option<String> {
    let banded = cases.iter().filter(|c| !c.stepped);
    // Without any level: the band of still air and the blowouts alone.
    let levels = if banded.clone().all(|c| c.levels.is_empty()) {
        crate::positions::BandLevels::NONE
    } else {
        crate::positions::BandLevels::DEFAULT
    };
    let gap = banded
        .filter_map(|c| {
            let full = states.get(c.still)?.full;
            let mut at: Vec<f64> = c
                .levels
                .iter()
                .filter_map(|&k| states.get(k).map(|s| s.pressure))
                .collect();
            at.sort_by(f64::total_cmp);
            at.dedup();
            Some(crate::positions::largest_gap(full, &at))
        })
        .fold(0.0, f64::max);
    crate::positions::band_levels_note(&levels, gap)
}

/// The second solve pass of a zone check (2026-12-14): the wind steps of
/// the spans the swing band does not hold ([`crate::zone_arc::Unheld`]).
pub struct LiftedSteps {
    /// The steps, each [`WindState::lifted_only`].
    pub states: Vec<WindState>,
    /// Per step, the sections solved (those of the spans, `context`'s and
    /// those coupled to them; [`LiftedSteps::trimmed`]: the spans' only,
    /// every other span without points).
    pub shapes: Vec<Vec<ohl_line::solve::SectionShape>>,
    /// Per step, the jumpers solved (with `jumpers`: those of the sections
    /// solved; else none).
    pub jumpers: Vec<Vec<ohl_line::jumper::JumperShape>>,
    /// Per step, the spans checked there (section, span).
    pub spans: Vec<Vec<(String, usize)>>,
    /// Sections that failed.
    pub failed: Vec<String>,
}

impl LiftedSteps {
    /// The spans of each step alone: the other sections left out, the
    /// other spans of their sections without points (not checked).
    #[must_use]
    pub fn trimmed(mut self) -> Self {
        for (shapes, spans) in self.shapes.iter_mut().zip(&self.spans) {
            shapes.retain(|s| spans.iter().any(|(id, _)| *id == s.section));
            for s in shapes.iter_mut() {
                for (k, span) in s.spans.iter_mut().enumerate() {
                    if !spans.contains(&(s.section.clone(), k)) {
                        span.points.clear();
                    }
                }
            }
        }
        self
    }
}

/// The spans of `unheld` checked at their wind steps (2026-12-14): every
/// 10 Pa ([`crate::positions::BAND_LEVEL_ROUNDING`]) between still air and
/// the case's full pressure, from each side its full blowouts were solved
/// from, their sections alone solved ([`solve_states`]) — as the danger
/// trees, safety volumes and `ohl analysis` check them
/// ([`crate::positions::solve_positions`]). With them the sections of
/// `context` solved too, with `jumpers` their jumpers (as targets: the
/// Wire clearances window's rules between the wires, 2026-12-14);
/// [`LiftedSteps::trimmed`] for the spans alone. None without such spans:
/// no solve. Cost: one solve of those sections (and jumpers) per step and
/// side; exit clause: `budget`.
#[allow(clippy::too_many_arguments)]
pub fn lifted_steps(
    line: &Line,
    library: &ohl_cables::Library,
    states: &[WindState],
    cases: &[ArcCase],
    unheld: &[crate::zone_arc::Unheld],
    context: &[String],
    jumpers: bool,
    budget: &Budget,
) -> Result<LiftedSteps, String> {
    let mut out = LiftedSteps {
        states: Vec::new(),
        shapes: Vec::new(),
        jumpers: Vec::new(),
        spans: Vec::new(),
        failed: Vec::new(),
    };
    if unheld.is_empty() {
        return Ok(out);
    }
    let steps = crate::rules::WindSteps {
        stepped: true,
        step: crate::positions::BAND_LEVEL_ROUNDING,
        ..Default::default()
    };
    for (c, case) in cases.iter().enumerate() {
        let spans: Vec<(String, usize)> = unheld
            .iter()
            .filter(|u| u.0 == c)
            .map(|u| (u.1.clone(), u.2))
            .collect();
        if spans.is_empty() {
            continue;
        }
        let full = states[case.still].full;
        for p in steps.pressures(full, crate::zone::MAX_STEPS) {
            if p <= 0.0 || p >= full {
                continue;
            }
            for k in [case.left, case.right].into_iter().flatten() {
                let mut c = states[k].case.clone();
                c.wind_pressure = ohl_core::units::Stress::from_si(p);
                out.states.push(WindState {
                    case: c,
                    pressure: p,
                    band_only: false,
                    other_shapes: false,
                    lifted_only: true,
                    ..states[k].clone()
                });
                out.spans.push(spans.clone());
            }
        }
    }
    let mut sections: Vec<String> = unheld
        .iter()
        .map(|u| u.1.clone())
        .chain(context.iter().cloned())
        .collect();
    sections.sort();
    sections.dedup();
    let done = std::sync::atomic::AtomicUsize::new(0);
    let solved = solve_states(
        line,
        library,
        &out.states,
        &sections,
        jumpers,
        budget,
        &done,
    )?;
    out.failed = solved.failed;
    out.shapes = solved.shapes;
    out.jumpers = solved.jumpers;
    Ok(out)
}

/// The notes of the jumpers with a second stable shape in still air
/// ([`crate::positions::other_still_notes`]): open when found in a windy
/// case whose still air after a wind from a side does not have it.
pub fn other_still_of(states: &[WindState], solved: &crate::zone::Solved) -> Vec<String> {
    other_still_called(states, solved, &str::to_owned)
}

/// The note of the suspension strings the wire lifts in the states solved
/// (2026-12-17, [`ohl_line::solve::LiftedStrings`]): one for the run.
pub fn lifted_of(states: &[WindState], solved: &crate::zone::Solved) -> Vec<String> {
    ohl_line::solve::lifted_notes(
        states
            .iter()
            .zip(&solved.shapes)
            .map(|(s, shapes)| (s.name.as_str(), &shapes[..])),
    )
}

/// [`other_still_of`], each jumper named by `called` (another line's).
pub fn other_still_called(
    states: &[WindState],
    solved: &crate::zone::Solved,
    called: &dyn Fn(&str) -> String,
) -> Vec<String> {
    let mut others: Vec<(String, f64, bool)> = Vec::new();
    for (k, s) in states.iter().enumerate() {
        let Some(list) = solved.other_still.get(k) else {
            continue;
        };
        for (id, other, apart) in list {
            let reached = states.iter().enumerate().any(|(i, t)| {
                t.name == s.name
                    && t.fallen_only()
                    && solved.jumpers.get(i).is_some_and(|js| {
                        js.iter().any(|j| {
                            &j.jumper == id && crate::positions::same_shape(&j.points, other)
                        })
                    })
            });
            let open = s.full > 0.0 && !reached;
            match others.iter_mut().find(|x| &x.0 == id) {
                Some(x) => {
                    x.1 = x.1.max(*apart);
                    x.2 |= open;
                }
                None => others.push((id.clone(), *apart, open)),
            }
        }
    }
    for x in &mut others {
        x.0 = called(&x.0);
    }
    crate::positions::other_still_notes(&others)
}

/// Reads the ground around the wires within a width of the spans' chords, m
/// (none: no ground there).
pub type GroundReader<'a> = dyn Fn(f64) -> Result<Option<Terrain>, String> + 'a;

/// Looks where the point cloud has no points within a width, m, of the
/// chords given (none: no cloud is read).
pub type GapReader<'a> = dyn Fn(&[Vec<[f64; 2]>], f64) -> Result<Option<Gaps>, String> + 'a;

/// The ground a zone check looks at (of the rules naming no surface).
#[derive(Clone, Copy)]
pub enum ZoneGround<'a> {
    /// A surface there is; where the check looks farther than it goes, said
    /// ([`crate::NotChecked::ground_ends`]).
    Given(Option<&'a Terrain>),
    /// Read once the wires are solved, as far as the check looks from any
    /// of them in any position (2026-12-26).
    Read(&'a GroundReader<'a>),
}

/// How far from the chords of `line`'s spans the ground is looked at, m:
/// `reach` from the wires `solved` and the swing `arcs`, in any position
/// ([`crate::reach::Chords`]).
fn ground_width(
    line: &Line,
    solved: &crate::zone::Solved,
    arcs: &[crate::zone_arc::ZoneArc],
    reach: f64,
) -> f64 {
    let chords = crate::reach::Chords::of(line);
    let mut most = 0.0f64;
    for s in solved.shapes.iter().flatten() {
        for (k, span) in s.spans.iter().enumerate() {
            let off = chords.off(&s.section, k);
            most = span.points.iter().map(|p| off(*p)).fold(most, f64::max);
        }
    }
    for j in solved.jumpers.iter().flatten() {
        let id = format!("jumper:{}", j.jumper);
        let off = chords.off(&id, 0);
        most = j.points.iter().map(|p| off(*p)).fold(most, f64::max);
    }
    for a in arcs {
        most = most.max(a.arc.plan_spread(chords.off(&a.wire.section, a.wire.span)) + a.arc.outer);
    }
    reach + most
}

/// The chords in plan of the spans and jumpers solved, each once.
fn chords_solved(solved: &crate::zone::Solved) -> Vec<Vec<[f64; 2]>> {
    let mut known: BTreeSet<(&str, usize)> = BTreeSet::new();
    let mut out = Vec::new();
    let mut add = |id, k, points: &[crate::geometry::P3]| {
        if let (Some(a), Some(b)) = (points.first(), points.last())
            && known.insert((id, k))
        {
            out.push(vec![[a[0], a[1]], [b[0], b[1]]]);
        }
    };
    for s in solved.shapes.iter().flatten() {
        for (k, span) in s.spans.iter().enumerate() {
            add(&s.section, k, &span.points);
        }
    }
    for j in solved.jumpers.iter().flatten() {
        add(&j.jumper, usize::MAX, &j.points);
    }
    out
}

/// Runs a zone check: the sections the rules need ([`sections_needed`];
/// of `check`'s circuits only, every one by `check`'s method, and of
/// `sections_scope` only when given) solved in every state of `states`
/// ([`solve_states`]; `done` counts them), then checked ([`check_zones`])
/// against `ground` and the points `points` reads around the wires (within
/// the zone's search distance, else as far as the rules reach) — with
/// `arc` (the bands' margins, m: the spans' and the jumpers'), each
/// span's swing arc too — and each
/// jumper's a rule checks, since 2026-10-21 — ([`arc_cases`],
/// [`crate::zone_arc::zone_arcs`]; the states must hold each windy case's still air, as
/// [`crate::zone::wind_states`] gives them with the arc on). Stops when
/// `budget` runs out, with an error. `progress` says each step and how
/// far it has got ([`ZoneProgress`]; the point reader counts the points'
/// step). `ground`: a surface there is ([`run_zone_check_reading`] reads
/// it as far as the check looks).
#[allow(clippy::too_many_arguments)]
pub fn run_zone_check(
    line: &Line,
    library: &ohl_cables::Library,
    zone: Zone,
    check: &CheckScope,
    rules: Vec<ZoneRule>,
    states: Vec<WindState>,
    arc: Option<crate::positions::BandMargins>,
    points: Option<&PointReader>,
    ground: Option<&Terrain>,
    surfaces: &[(String, &Terrain)],
    sections_scope: Option<&BTreeSet<String>>,
    budget: &Budget,
    progress: &ZoneProgress,
    filter: &ohl_weather::CaseFilter,
) -> Result<ZoneCheckResult, String> {
    run_zone_check_reading(
        line,
        library,
        zone,
        check,
        rules,
        states,
        arc,
        points,
        ZoneGround::Given(ground),
        None,
        surfaces,
        sections_scope,
        budget,
        progress,
        filter,
    )
}

/// [`run_zone_check`] with the ground given or read as far as the check
/// looks ([`ZoneGround`]), and what the points do not cover there said
/// (`gaps`; none: not known, nothing said).
#[allow(clippy::too_many_arguments)]
pub fn run_zone_check_reading(
    line: &Line,
    library: &ohl_cables::Library,
    zone: Zone,
    check: &CheckScope,
    rules: Vec<ZoneRule>,
    states: Vec<WindState>,
    arc: Option<crate::positions::BandMargins>,
    points: Option<&PointReader>,
    ground: ZoneGround,
    gaps: Option<&GapReader>,
    surfaces: &[(String, &Terrain)],
    sections_scope: Option<&BTreeSet<String>>,
    budget: &Budget,
    progress: &ZoneProgress,
    filter: &ohl_weather::CaseFilter,
) -> Result<ZoneCheckResult, String> {
    // Radial distances to LiDAR points: only to what the scan holds.
    let radial_to_points = zone.measure == crate::zone::Measure::Radial
        && points.is_some()
        && rules.iter().any(|r| !r.classes.is_empty());
    let mut sections = sections_needed(line, &rules);
    // The circuits chosen only, each one the line has (an unknown name
    // refused: its wires would be left out unsaid).
    check.circuits_known(line)?;
    if !check.circuits.is_empty() {
        sections.retain(|id| {
            line.sections
                .iter()
                .find(|s| &s.id == id)
                .is_some_and(|s| check.takes_circuit(&s.circuit_name))
        });
        if sections.is_empty() {
            return Err("no section of the rules' voltages in the circuits chosen".into());
        }
    }
    // The routes and alignments chosen only (decided 2026-10-27): their
    // sections (and the jumpers between them) solved and checked; each
    // one the line has (an unknown id refused: it chose no wire, so the
    // wires meant were left out unsaid, 2026-12-15).
    check.routes_known(line)?;
    if let Some((on, _)) = check.wires_on(line) {
        sections.retain(|id| on.contains(id));
        if sections.is_empty() {
            return Err(
                "no section of the rules' voltages on the routes and alignments chosen".into(),
            );
        }
    }
    // Every section by the method chosen.
    let own;
    let line = match check.method {
        None => line,
        Some(m) => {
            let mut l = line.clone();
            for s in &mut l.sections {
                s.calculation = ohl_line::condition::Calculation::of(s.calculation.condition(), m);
            }
            own = l;
            &own
        }
    };
    if let Some(on) = sections_scope {
        sections.retain(|s| on.contains(s));
        if sections.is_empty() {
            return Err("no section of the rules' voltages on the route worked on".into());
        }
    }
    // The rules by calculation (decided 2026-11-01): each group checked on
    // the wires solved by its calculation (none: the sections' own, or the
    // method chosen), the others set aside; the reports merged.
    let groups = crate::calculation::of_zone_rules(&rules);
    // The steps of each calculation, said as they come.
    let mut steps = vec![Step::Solving];
    if arc.is_some() {
        steps.push(Step::Arcs);
    }
    steps.push(Step::Indexing);
    if points.is_some() && rules.iter().any(|r| !r.classes.is_empty()) {
        steps.push(Step::Points);
    }
    if rules.iter().any(|r| r.ground) {
        steps.push(Step::Ground);
    }
    progress.plan(&steps, groups.len());
    let base_line = line;
    // The states of every calculation: those given, then each one's second
    // pass (2026-12-14).
    let base = states.len();
    let mut all_states = states.clone();
    let mut merged: Option<Merged> = None;
    // The ground read, with its width.
    let mut held: Option<(f64, Option<Terrain>)> = None;
    // The places without points, with the width looked at.
    let mut held_gaps: Option<(f64, Option<Gaps>)> = None;
    for (k, calc) in groups.iter().copied().enumerate() {
        progress.calculation(k);
        let grouped;
        let rules: &[ZoneRule] = if groups.len() == 1 {
            &rules
        } else {
            grouped = crate::calculation::only_zone(&rules, calc);
            &grouped
        };
        let own_line;
        let line: &Line = match calc {
            None => base_line,
            Some(_) => {
                own_line = crate::calculation::line_for(base_line, calc).into_owned();
                &own_line
            }
        };
        let one = (|| -> Result<_, String> {
            let started = Instant::now();
            progress.begin(Step::Solving, states.len() as u64);
            let solved = solve_states(
                line,
                library,
                &states,
                &sections,
                jumpers_needed(rules),
                budget,
                &progress.solved,
            )?;
            let solving = started.elapsed();
            let started = Instant::now();
            let cases = if arc.is_some() {
                arc_cases(&states)
            } else {
                Vec::new()
            };
            let margins = arc.unwrap_or_default();
            if let Some(e) = margins.problem() {
                return Err(e);
            }
            if !cases.is_empty() {
                progress.begin(Step::Arcs, cases.len() as u64);
            }
            let (arcs, arc_notes, unheld) = crate::zone_arc::zone_arcs_with(
                line,
                &solved.shapes,
                &solved.jumpers,
                &cases,
                margins,
                true,
                budget,
                &|| progress.add(1),
            )?;
            // The spans the band does not hold: their wind steps, a second
            // solve pass of their sections alone (2026-12-14).
            let mut solved = solved;
            let extra = lifted_steps(line, library, &states, &cases, &unheld, &[], false, budget)?
                .trimmed();
            // Both still-air shapes of a jumper checked as positions
            // (2026-12-14): the other ones in states of their own.
            let other = crate::zone::other_shape_states(&states, &solved);
            let mut states = states.clone();
            for (state, jumpers) in other {
                states.push(state);
                solved.shapes.push(Vec::new());
                solved.jumpers.push(jumpers);
                solved.fell.push(Vec::new());
                solved.other_still.push(Vec::new());
                solved.jumps.push(Vec::new());
            }
            for (state, shapes) in extra.states.into_iter().zip(extra.shapes) {
                states.push(state);
                solved.shapes.push(shapes);
                solved.jumpers.push(Vec::new());
                solved.fell.push(Vec::new());
                solved.other_still.push(Vec::new());
                solved.jumps.push(Vec::new());
            }
            for f in extra.failed {
                if !solved.failed.contains(&f) {
                    solved.failed.push(f);
                }
            }
            // Points around the wires at every wind position, within reach.
            let looks = rules
                .iter()
                .map(|r| r.distance.largest(&line_voltages(line)))
                .fold(0.0, f64::max)
                + line.defaults.clearance_search_margin
                + rules
                    .iter()
                    .filter_map(|r| r.width)
                    .fold(zone.width, f64::max)
                + 1.0
                // The arcs' polylines are up to 1 m apart.
                + if arcs.is_empty() { 0.0 } else { 0.5 };
            let reach = zone.search.unwrap_or(looks);
            // The ground, read as far as the wires of this calculation need
            // it (again where they need more than those before).
            if let ZoneGround::Read(read) = ground
                && rules.iter().any(|r| r.ground && r.surface.is_none())
            {
                let width = ground_width(line, &solved, &arcs, looks);
                if held.as_ref().is_none_or(|(there, _)| width > *there) {
                    held = Some((width, read(width)?));
                }
            }
            // The places without points, as far.
            if let Some(look) = gaps
                && rules.iter().any(|r| !r.classes.is_empty())
            {
                let width = ground_width(line, &solved, &arcs, looks);
                if held_gaps.as_ref().is_none_or(|(there, _)| width > *there) {
                    held_gaps = Some((width, look(&chords_solved(&solved), width)?));
                }
            }
            let ground = match (ground, &held) {
                (ZoneGround::Given(t), _) => t,
                (_, Some((_, t))) => t.as_ref(),
                (_, None) => None,
            };
            let polylines: Vec<Vec<[f64; 2]>> = solved
                .shapes
                .iter()
                .flatten()
                .flat_map(|s| &s.spans)
                // (The second pass's other spans: none.)
                .filter(|s| !s.points.is_empty())
                .map(|s| s.points.iter().map(|p| [p[0], p[1]]).collect())
                .chain(
                    solved
                        .jumpers
                        .iter()
                        .flatten()
                        .map(|j| j.points.iter().map(|p| [p[0], p[1]]).collect()),
                )
                .chain(arc_polylines(&arcs))
                .collect();
            let mut feed = |classes: &[u8], visit: &mut dyn FnMut(f64, f64, f64, u8)| match points {
                Some(read) => read(&polylines, reach, classes, budget, visit),
                None => Ok(()),
            };
            let report = check_zones(
                line,
                &zone,
                rules,
                &states,
                &solved.shapes,
                &solved.jumpers,
                &arcs,
                ZoneTargets {
                    ground,
                    surfaces,
                    points: points.is_some().then_some(&mut feed as _),
                    gaps: held_gaps.as_ref().and_then(|(_, g)| g.as_ref()),
                    filter,
                    progress: Some(progress),
                },
                budget,
            )?;
            let mut report = report;
            report.notes.extend(arc_notes);
            // Jumpers on their bands without a margin and no steps between
            // the blowouts: said (decided 2026-11-12: never silent).
            if jumpers_unsafe(arc, &states, &arcs) {
                report.notes.push(crate::zone::JUMPER_BAND_NOTE.to_owned());
            }
            // A band without levels and no steps
            // (2026-11-16): said.
            if !arcs.is_empty()
                && let Some(n) = fewer_band_levels(&states, &cases)
            {
                report.notes.push(n);
            }
            // Jumpers that snapped over as the wind rose (2026-11-16):
            // said, per case.
            let mut names: Vec<&str> = Vec::new();
            for s in &states {
                if !names.contains(&s.name.as_str()) {
                    names.push(&s.name);
                }
            }
            for name in names {
                let mut snaps: Vec<(String, f64)> = Vec::new();
                for (s, jumpers) in states.iter().zip(&solved.jumpers) {
                    if s.name != name {
                        continue;
                    }
                    for j in jumpers {
                        let Some(p) = j.snap else { continue };
                        match snaps.iter_mut().find(|(k, _)| *k == j.jumper) {
                            Some(x) => x.1 = x.1.min(p),
                            None => snaps.push((j.jumper.clone(), p)),
                        }
                    }
                }
                // Held where every state below the snap solved their
                // falling wind (2026-11-17).
                let below: Vec<(f64, &Vec<String>, bool)> = states
                    .iter()
                    .zip(&solved.fell)
                    .filter(|(s, _)| s.name == name && s.top().is_some() && !s.lifted_only)
                    .map(|(s, f)| (s.pressure, f, s.fallen_only()))
                    .collect();
                let (held, open) = crate::positions::falling_covers(&snaps, &below);
                if let Some(n) = crate::positions::jumper_snap_note(name, &open) {
                    report.notes.push(n);
                }
                if let Some(n) = crate::positions::jumper_snap_held_note(name, &held) {
                    report.notes.push(n);
                }
            }
            // Jumpers with a second stable shape in still air (2026-11-17).
            report.notes.extend(other_still_of(&states, &solved));
            report.notes.extend(lifted_of(&states, &solved));
            report.notes.extend(solved.notes.iter().cloned());
            // Radial to the points scanned only (decided 2026-11-12: "yes
            // add the line to the results").
            if radial_to_points {
                report
                    .notes
                    .push(crate::zone::RADIAL_POINTS_NOTE.to_owned());
            }
            // What the wires' solve leaves out (2026-12-24: one function for
            // every check).
            crate::solve_notes::add(
                &mut report.notes,
                crate::solve_notes::of(
                    line,
                    Some(library),
                    solved.shapes.iter().flatten(),
                    crate::solve_notes::Check::below(&[None]),
                ),
            );
            let checking = started.elapsed();
            // The cross-sections at the findings, while the wires are
            // solved (roadmap O24 item 3): read only, no finding changed.
            let started = Instant::now();
            let cuts = crate::zone_cut::cuts(
                &zone,
                rules,
                &solved.shapes,
                &solved.jumpers,
                &arcs,
                ground,
                surfaces,
                &crate::zone_cut::wanted(&report),
            );
            Ok((
                report,
                solved,
                arcs.len(),
                cases,
                solving,
                checking,
                (cuts, started.elapsed()),
                states[base..].to_vec(),
            ))
        })()?;
        let (mut report, solved, arc_spans, cases, solving, checking, mut cut, extra) = one;
        // The second pass's states after those of the calculations before
        // (each calculation's own; their findings renumbered).
        let shift = all_states.len() - base;
        if shift > 0 {
            let renumber = |f: &mut crate::zone::ZoneFinding| {
                if f.state >= base {
                    f.state += shift;
                }
            };
            report.findings.iter_mut().for_each(renumber);
            report.lowest.iter_mut().flatten().for_each(renumber);
            cut.0.iter_mut().for_each(|c| renumber(&mut c.finding));
        }
        all_states.extend(extra);
        let failed = solved.failed;
        merged = Some(match merged {
            None => (report, failed, arc_spans, cases, solving, checking, cut),
            Some((mut r, mut f, a, c, s0, c0, (mut cuts, t0))) => {
                r.findings.extend(report.findings);
                r.findings.sort_by(|a, b| {
                    (a.distance - a.required).total_cmp(&(b.distance - b.required))
                });
                for (k, low) in report.lowest.into_iter().enumerate() {
                    if low.is_some() {
                        r.lowest[k] = low;
                    }
                }
                r.points += report.points;
                for n in report.notes {
                    if !r.notes.contains(&n) {
                        r.notes.push(n);
                    }
                }
                r.not_checked.merge(report.not_checked);
                r.timing.preparing += report.timing.preparing;
                r.timing.reading += report.timing.reading;
                r.timing.checking += report.timing.checking;
                r.timing.looking += report.timing.looking;
                r.timing.parts.extend(report.timing.parts);
                f.extend(failed);
                cuts.extend(cut.0);
                (
                    r,
                    f,
                    a + arc_spans,
                    c,
                    s0 + solving,
                    c0 + checking,
                    (cuts, t0 + cut.1),
                )
            }
        });
    }
    let (mut report, failed, arc_spans, cases, solving, checking, (cuts, cutting)) =
        merged.ok_or("no rule to check")?;
    for text in not_solved(&failed) {
        report.not_checked.other(text);
    }
    // The cuts of the findings kept after merging the calculations, in
    // the findings' order (worst first), then the rules' lowest.
    let cuts = crate::zone_cut::wanted(&report)
        .into_iter()
        .filter_map(|(f, _)| cuts.iter().find(|c| c.finding == f).cloned())
        .collect();
    Ok(ZoneCheckResult {
        rules,
        states: all_states,
        arc_spans,
        band_margin: arc,
        arcs: cases,
        sections,
        zone: report,
        failed,
        solving,
        checking,
        cuts,
        cutting,
    })
}

/// The sections (jumpers) of `failed` ("S1 (its state): why") in words for
/// [`crate::NotChecked`], each once with its first reason.
pub fn not_solved(failed: &[String]) -> Vec<String> {
    let mut found: Vec<(&str, usize, &str)> = Vec::new();
    for f in failed {
        let id = f.split(" (").next().unwrap_or(f);
        match found.iter_mut().find(|x| x.0 == id) {
            Some(x) => x.1 += 1,
            None => found.push((id, 1, f)),
        }
    }
    found
        .into_iter()
        .map(|(_, n, first)| {
            let more = match n {
                1 => String::new(),
                n => format!(" (and in {} more position(s))", n - 1),
            };
            format!(
                "not solved: {first}{more}; its wires can be nearer there than required: \
                 correct what stops the solve and run the check again"
            )
        })
        .collect()
}

/// The time limit of a run for small lines, s: it stops a run that hangs,
/// not a large healthy one ([`time_limit`]).
pub const BASE_TIME_LIMIT: f64 = 900.0;
/// What the time limit grows by per million LiDAR points of the rules'
/// classes in the point cloud, s (decided 2026-10-27: the limit scales
/// with the work). Measured 2026-10-27 (10 cores): about 2 s per million
/// such points on a real project (71 M points, 21 M of them around the
/// wires, a design code's every vertical or radial rule, 31 or 53 wind
/// positions); ten times that leaves room for a slower computer and
/// finer wind steps.
pub const SECONDS_PER_MILLION_POINTS: f64 = 20.0;

/// The time limit of a run reading `points` LiDAR points of the rules'
/// classes: [`BASE_TIME_LIMIT`] + [`SECONDS_PER_MILLION_POINTS`] per
/// million — 900 s without points, 2320 s for 71 million.
pub fn time_limit(points: u64) -> Duration {
    Duration::from_secs_f64(BASE_TIME_LIMIT + SECONDS_PER_MILLION_POINTS * points as f64 / 1e6)
}

/// The time limit in words, before Run and when it is reached: "39 min
/// (900 s + 20 s per million of 71.0 M LiDAR points)".
pub fn time_limit_text(points: u64) -> String {
    let t = time_limit(points).as_secs_f64();
    let shown = if t >= 120.0 {
        format!("{:.0} min", t / 60.0)
    } else {
        format!("{t:.0} s")
    };
    if points == 0 {
        format!("{shown} (no LiDAR points to read)")
    } else {
        format!(
            "{shown} ({BASE_TIME_LIMIT:.0} s + {SECONDS_PER_MILLION_POINTS:.0} s per million of {} \
             LiDAR points of the rules' classes)",
            millions(points)
        )
    }
}

/// Where a run's time went, in a few plain lines (decided 2026-10-27:
/// which parameters make a run slow, measured, not guessed): the solves,
/// reading the points, checking them (every rule in one pass), the rules
/// that took longest with their wires and their reach in plan, and hints
/// from the numbers measured.
pub fn breakdown(r: &ZoneCheckResult) -> Vec<String> {
    let t = &r.zone.timing;
    let secs = |d: Duration| d.as_secs_f64();
    let mut out = vec![format!(
        "solving: {:.1} s — {} section(s) in {} wind position(s)",
        secs(r.solving),
        r.sections.len(),
        r.states.len()
    )];
    out.push(format!("indexing the wires: {:.1} s", secs(t.preparing)));
    if r.zone.points > 0 || t.reading > Duration::ZERO {
        out.push(format!(
            "reading the points: {:.1} s — {} point(s) of the rules' classes around the wires",
            secs(t.reading),
            millions(r.zone.points)
        ));
        out.push(format!(
            "checking them: {:.1} s — every rule in one pass",
            secs(t.checking)
        ));
    }
    if t.looking > Duration::ZERO {
        out.push(format!(
            "looking for wires without ground under them: {:.1} s",
            secs(t.looking)
        ));
    }
    // The slowest rules first.
    let mut parts: Vec<&crate::zone::PartTiming> = t.parts.iter().collect();
    parts.sort_by_key(|p| std::cmp::Reverse(p.took));
    for p in parts.iter().take(5) {
        let name = r.rules.get(p.rule).map_or("?", |r| r.name.as_str());
        out.push(if p.ground {
            format!(
                "  \"{name}\" to the ground: {:.1} s, {} wire(s){}",
                secs(p.took),
                p.wires,
                arcs_text(p.arcs)
            )
        } else {
            format!(
                "  \"{name}\" to the points: {:.1} s (all cores), {} wire(s){}, points within \
                 {:.1} m in plan",
                secs(p.took),
                p.wires,
                arcs_text(p.arcs),
                p.plan
            )
        });
    }
    out.extend(hints(r));
    out
}

/// The hints of a run's numbers: what would make it faster.
fn hints(r: &ZoneCheckResult) -> Vec<String> {
    let mut out = Vec::new();
    let mut cases: Vec<&str> = r.states.iter().map(|s| s.name.as_str()).collect();
    cases.sort_unstable();
    cases.dedup();
    let windy = r.states.iter().filter(|s| s.side.is_some()).count();
    if !cases.is_empty() && windy > 2 * cases.len() {
        out.push(format!(
            "hint: {} wind positions for {} weather case(s): every wire is solved and checked \
             in each — a larger wind step (or the swing arc alone) is faster",
            r.states.len(),
            cases.len()
        ));
    }
    let t = &r.zone.timing;
    if let Some(p) = t
        .parts
        .iter()
        .filter(|p| !p.ground)
        .max_by(|a, b| a.plan.total_cmp(&b.plan))
        && p.plan > 15.0
    {
        let name = r.rules.get(p.rule).map_or("?", |r| r.name.as_str());
        out.push(format!(
            "hint: \"{name}\" takes points up to {:.1} m from the wires in plan: each is \
             checked against every wire piece that near",
            p.plan
        ));
    }
    if t.reading > t.checking.max(r.solving) && r.zone.points > 0 {
        out.push(
            "hint: reading the point cloud took longest — a smaller search distance reads \
             fewer points"
                .into(),
        );
    }
    out
}

fn arcs_text(n: usize) -> String {
    if n == 0 {
        String::new()
    } else {
        format!(" and {n} swing arc(s)")
    }
}

/// "71.3 M", "9 412".
pub fn millions(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1} M", n as f64 / 1e6)
    } else {
        n.to_string()
    }
}

/// The nominal voltages of the line's sections, kV (0: earthed), lowest
/// first — those [`crate::zone::from_rule_set`] makes rows of.
pub fn line_voltages(line: &Line) -> Vec<f64> {
    let mut v: Vec<f64> = crate::voltages_of(line)
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.map_or(0.0, |p| p.nominal_kv))
        .collect();
    v.sort_by(f64::total_cmp);
    v.dedup();
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::WindSteps;
    use crate::zone::wind_states;

    /// The second solve pass (2026-12-14): a span the band does not hold is
    /// solved every 10 Pa from both sides, its section alone, the other
    /// spans without points — each step's wire bit for bit that of a run
    /// stepped by 10 Pa; nothing without such a span.
    #[test]
    fn the_spans_the_band_does_not_hold_are_solved_at_their_steps() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let line =
            Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let cases = ohl_weather::WeatherCases::load(
            &root.join("examples/synthetic-line/weather-cases.ohlwc"),
        )
        .unwrap()
        .select(&["high wind".into()], &[])
        .unwrap();
        let arc = WindSteps {
            arc: true,
            ..Default::default()
        };
        let states = wind_states(&cases, |_| true, &arc);
        let banded = arc_cases(&states);
        let none = lifted_steps(
            &line,
            &library,
            &states,
            &banded,
            &[],
            &[],
            false,
            &Budget::new(),
        )
        .unwrap();
        assert!(none.states.is_empty() && none.shapes.is_empty());
        let unheld = vec![(0, "S2".to_owned(), 1)];
        let extra = lifted_steps(
            &line,
            &library,
            &states,
            &banded,
            &unheld,
            &[],
            false,
            &Budget::new(),
        )
        .unwrap()
        .trimmed();
        // 10 … 590 Pa from both sides.
        assert_eq!(extra.states.len(), 2 * 59);
        assert!(extra.failed.is_empty(), "{:?}", extra.failed);
        let stepped = WindSteps {
            stepped: true,
            step: 10.0,
            ..Default::default()
        };
        let steps = wind_states(&cases, |_| true, &stepped);
        let done = std::sync::atomic::AtomicUsize::new(0);
        let all = solve_states(&line, &library, &steps, &[], false, &Budget::new(), &done).unwrap();
        for (s, shapes) in extra.states.iter().zip(&extra.shapes) {
            assert!(s.lifted_only && !s.band_only && s.side.is_some());
            assert!(s.pressure > 0.0 && s.pressure < s.full);
            assert_eq!(shapes.len(), 1);
            assert_eq!(shapes[0].section, "S2");
            for (k, span) in shapes[0].spans.iter().enumerate() {
                assert_eq!(span.points.is_empty(), k != 1);
            }
            let twin = steps
                .iter()
                .position(|t| t.side == s.side && t.pressure == s.pressure)
                .expect("a step");
            let whole = all.shapes[twin].iter().find(|x| x.section == "S2").unwrap();
            assert!(whole.spans[1].points == shapes[0].spans[1].points);
        }
    }

    /// A jumper's second stable shape in still air (2026-12-14): a state of
    /// its own after the still air of its case, holding that shape alone
    /// (no sections), named in the findings; none without such a jumper.
    #[test]
    fn a_jumper_s_other_still_shape_is_a_state_of_its_own() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let line =
            Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let cases = ohl_weather::WeatherCases::load(
            &root.join("examples/synthetic-line/weather-cases.ohlwc"),
        )
        .unwrap()
        .select(&["high wind".into(), "everyday".into()], &[])
        .unwrap();
        let arc = WindSteps {
            arc: true,
            ..Default::default()
        };
        let states = wind_states(&cases, |_| true, &arc);
        let done = std::sync::atomic::AtomicUsize::new(0);
        let mut solved =
            solve_states(&line, &library, &states, &[], true, &Budget::new(), &done).unwrap();
        assert!(crate::zone::other_shape_states(&states, &solved).is_empty());
        // The everyday case's still air: its jumper given another shape.
        let k = states
            .iter()
            .position(|s| s.name == "everyday" && s.side.is_none())
            .unwrap();
        let j = &mut solved.jumpers[k][0];
        let other: Vec<[f64; 3]> = j.points.iter().map(|p| [p[0], p[1] + 2.0, p[2]]).collect();
        j.other_still = Some(other.clone());
        let added = crate::zone::other_shape_states(&states, &solved);
        assert_eq!(added.len(), 1);
        let (s, jumpers) = &added[0];
        assert!(s.other_shapes && s.side.is_none() && s.pressure == 0.0);
        assert_eq!(s.describe(), "everyday, the jumpers' other stable shape");
        assert_eq!(jumpers.len(), 1);
        assert_eq!(jumpers[0].points, other);
        assert_eq!(jumpers[0].other_still, None);
        // Not a still air of the swing arc's.
        let mut all = states.clone();
        all.push(s.clone());
        assert_eq!(arc_cases(&all), arc_cases(&states));
    }
}
