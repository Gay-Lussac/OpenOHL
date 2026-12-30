// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Clearances window's check (wire clearances), on a background thread
//! with a rule file (`.ohlr`): the wires against the ground, LiDAR points
//! of the rules' classes (read from the point cloud as far beside the spans
//! as the rules look from the wires) and the line's own wires — in **every weather case
//! of the rules** (decided 2026-10-28: on the ground windows' design, not
//! only the case shown), at each wind position of the window's wind (the
//! steps from still air to the case's pressure, from the sides chosen;
//! [`ohl_clearance::zone::wind_states`]), and across the cases of the
//! rules' case pairs ([`ohl_clearance::check_case_pairs`]); with the
//! swing arc ticked (decided 2026-10-28), the wires also against each
//! other while the same wind swings them together from still air to each
//! full blowout ([`ohl_clearance::wire_arc`]). The findings
//! are the envelope over the positions: per rule, measure and wire (pair)
//! the lowest clearance, with the position that governs it and how many
//! positions are below the rule.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use ohl_clearance::rules::Target;
use ohl_clearance::stretches::PointRules;
use ohl_clearance::zone::WindState;
use ohl_clearance::{CaseTargets, Outcome, Rule, RuleSet, Skipped, Wire, WireResult};
use ohl_line::Line;
use ohl_line::jumper::JumperShape;
use ohl_line::solve::SectionShape;
use ohl_terrain::Terrain;

use crate::model::Model;
use crate::selection::Selection;

/// One clearance below its requirement: the lowest over the wind
/// positions (and case pairs) of a rule, measure and wire (pair).
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    /// Rule name.
    pub rule: String,
    /// `vertical` or `radial`.
    pub measure: &'static str,
    /// The wire: a span or a jumper.
    pub wire: Selection,
    /// The other wire (wire rules).
    pub other: Option<Selection>,
    /// Clearance found, m.
    pub distance: f64,
    /// Clearance required, m.
    pub required: f64,
    /// Point on the wire; for a vertical clearance the point at the
    /// wire's height straight above (below) the target (drawn vertical).
    pub at: [f64; 3],
    /// Point on the target (ground, LiDAR point, other wire).
    pub target: [f64; 3],
    /// LiDAR class of the target point.
    pub class: Option<u8>,
    /// Points (or wire pieces) below the requirement, at the position
    /// that governs.
    pub count: u64,
    /// A screen rule's band in plan, m (the distance then in plan, see
    /// [`ohl_clearance::zone::screen_text`]).
    pub band: Option<f64>,
    /// Where it was found, in words: the weather case and its wind
    /// ("high wind, 300 of 600 Pa from the left"), or a case pair ("ice ×
    /// everyday").
    pub case: String,
    /// The wind position that governs (index in [`Report::states`]; a
    /// case pair: its first case's).
    pub state: usize,
    /// How many wind positions (and case pairs) are below the rule; in
    /// still air each shape of a jumper that can rest in two is one.
    pub positions: usize,
    /// The wire, the other wire: a jumper in its second stable shape in
    /// still air (2026-12-17, [`Wire::other_shape`]).
    pub other_shape: [bool; 2],
    /// Its cross-section (the printable wire clearance report, O34 part
    /// 3), kept from the wires measured; the worst
    /// [`ohl_clearance::zone_cut::MAX_CUTS`] findings only (none: past
    /// them).
    pub cut: Option<Box<ohl_clearance::wire_cut::WireCut>>,
}

impl Finding {
    /// The wire in words, a jumper's other shape said: "jumper J1, other
    /// shape".
    pub fn wire_words(&self) -> String {
        in_shape(self.wire.describe(), self.other_shape[0])
    }

    /// The other wire so (a wire rule).
    pub fn other_words(&self) -> Option<String> {
        let o = self.other.as_ref()?;
        Some(in_shape(o.describe(), self.other_shape[1]))
    }
}

/// A wire's `name` with the shape a jumper is in.
pub(crate) fn in_shape(name: String, other: bool) -> String {
    if other {
        name + ohl_clearance::checks::OTHER_SHAPE
    } else {
        name
    }
}

/// The result of a check.
#[derive(Debug, Clone, Default)]
pub struct Report {
    /// The weather cases checked (names).
    pub cases: Vec<String>,
    /// The wind positions checked.
    pub states: Vec<WindState>,
    /// Violations, worst (largest shortfall) first.
    pub findings: Vec<Finding>,
    /// Per rule: lowest clearances found, in words.
    pub rules: Vec<(String, String)>,
    /// What was skipped and why.
    pub notes: Vec<String>,
    /// Why it is not complete (each "NOT ALL CHECKED: …"): the verdict
    /// never says every rule met while one is here.
    pub not_all_checked: Vec<String>,
    /// The spans and rules not checked, which [`Self::not_all_checked`]
    /// says in words (2026-12-24).
    pub not_checked: ohl_clearance::NotChecked,
    /// An offline working set's neighbours (2026-11-23): which were
    /// included and read, and that they may be stale (empty: not one).
    pub neighbours: Vec<String>,
    /// How long it took.
    pub took: Duration,
    /// Of which making the findings' cross-sections' surroundings (the
    /// wires crossing their planes, the ground).
    pub cutting: Duration,
}

impl Report {
    /// The cases checked, in words: "case everyday", "3 weather cases (12
    /// wind positions)".
    pub fn cases_words(&self) -> String {
        match (self.cases.as_slice(), self.states.len()) {
            ([one], 1) => format!("case {one}"),
            ([one], n) => format!("case {one} ({n} wind positions)"),
            (all, n) if n == all.len() => format!("{} weather cases", all.len()),
            (all, n) => format!("{} weather cases ({n} wind positions)", all.len()),
        }
    }
}

/// What a check needs (copied: it runs on its own thread).
pub struct Input {
    /// The line (types resolved).
    pub line: Line,
    /// The wire types (the positions are solved on the check's thread).
    pub library: ohl_cables::Library,
    /// The positions of the wires checked: each weather case of the rules
    /// (and of the scope) at each wind position.
    pub states: Vec<WindState>,
    /// The weather cases the rules name that the project does not have.
    pub gone: ohl_clearance::NotChecked,
    /// The positions solved already (one per state: its sections and
    /// jumpers); `None`: solved by the check.
    pub solved: Option<Vec<(Vec<SectionShape>, Vec<JumperShape>)>>,
    /// The sections solved (ids; empty: every one).
    pub sections: Vec<String>,
    /// Rules.
    pub rules: Vec<Rule>,
    /// Class scheme of the points.
    pub scheme: ohl_lidar::ClassScheme,
    /// Point cloud (`FILE.ohl` or `FILE.ohl#name`), if any.
    pub cloud: Option<String>,
    /// The survey file's coded points (O28): its targets checked by the
    /// point rules of their classes, as the LiDAR points.
    pub survey: Option<Arc<crate::model::Survey>>,
    /// Ground surface.
    pub ground: Option<Arc<Terrain>>,
    /// The terrain surfaces the ground rules name, held already, and the
    /// project file and names of those to read
    /// ([`crate::model::Model::held_surfaces`]).
    pub surfaces: crate::model::NamedSurfaces,
    /// Half width of the corridor around the spans for points, m: the least
    /// that is read ([`crate::run_points::RunPoints::read_to`]).
    pub corridor: f64,
    /// The circuits, routes, alignments and cases checked (the rule
    /// file's `[check]`, as the clearance windows keep theirs).
    pub check: ohl_clearance::CheckScope,
    /// How far the reading of the points has got.
    pub progress: Arc<ohl_pointcloud::ReadProgress>,
    /// The positions solved so far.
    pub done: Arc<AtomicUsize>,
    /// Stop.
    pub cancel: ohl_core::budget::CancelToken,
    /// LiDAR points of the rules' classes in the cloud (the time limit,
    /// [`ohl_clearance::zone::time_limit`]).
    pub points: u64,
    /// The swing arc between the wires, with the bands' margins (the
    /// states then hold each windy case's still air and full blowouts).
    pub arc: Option<ohl_clearance::positions::BandMargins>,
    /// An offline working set's neighbours (2026-11-23): the rules to
    /// other lines take their wires ([`crate::offline_neighbours`]); an
    /// error: they could not be read (NOT ALL CHECKED).
    pub neighbours: Option<Arc<Result<crate::offline_neighbours::Neighbours, String>>>,
    /// Working on chosen routes (Versions › Working on…; O17 phase W): the
    /// routes' jumpers checked, and the line's other sections, of which
    /// those within the wire rules' reach are read as targets only
    /// (decision 17); none: every section of `sections` checked, nothing
    /// else read.
    pub worked: Option<Worked>,
}

/// The routes worked on as the wire clearances take them (O17 phase W,
/// decided 2026-12-10, question 17: "checks needing what is near read the
/// routes not chosen within each check's reach, read-only").
#[derive(Debug, Clone, Default)]
pub struct Worked {
    /// The routes worked on, in words ("route A", "routes A, B").
    pub words: String,
    /// The jumpers on them: checked (the sections checked are
    /// [`Input::sections`]).
    pub jumpers: BTreeSet<String>,
    /// The line's sections on no route worked on (in the window's scope),
    /// with their routes: read as targets where their wires can come
    /// within the rules' reach of a wire checked.
    pub others: BTreeMap<String, Vec<String>>,
}

impl Worked {
    /// The routes worked on in `model` with the sections of the window's
    /// scope `in_scope` (none: worked on every route).
    pub fn of(model: &Model, in_scope: &dyn Fn(&ohl_line::Section) -> bool) -> Option<Self> {
        let words = model.work_routes_words()?;
        let scope = model.scope()?;
        let routes = model.routes_of();
        Some(Self {
            words,
            jumpers: scope.jumpers,
            others: model
                .line
                .sections
                .iter()
                .filter(|s| !scope.sections.contains(&s.id) && in_scope(s))
                .map(|s| {
                    let rs = routes.sections.get(&s.id).cloned().unwrap_or_default();
                    (s.id.clone(), rs)
                })
                .collect(),
        })
    }
}

/// The sections of the routes not worked on read as targets (O17 phase W,
/// decision 17): those whose span bounds ([`ohl_scope::bound`]: a wire
/// within its margin of its chord) come within the wire rules' largest
/// reach of a checked span's bound, and those a checked jumper joins (it
/// is solved with them). What was read, and from which routes, said in
/// `report`; with the bounds of the spans checked and read (by section),
/// to be checked on the wires solved. Expected cost: one pass over the
/// spans of the line.
fn worked_context(
    input: &Input,
    line: &Line,
    voltages: &[Option<ohl_line::electrical::Potential>],
    report: &mut Report,
) -> (Vec<String>, BTreeMap<String, Vec<ohl_scope::SpanChord>>) {
    let Some(w) = &input.worked else {
        return Default::default();
    };
    let checked: BTreeSet<&str> = input.sections.iter().map(String::as_str).collect();
    let mut read: BTreeSet<String> = BTreeSet::new();
    // A checked jumper is solved only with every section at its ends.
    let mut holding: std::collections::HashMap<&ohl_line::SectionPoint, Vec<&str>> =
        std::collections::HashMap::new();
    for s in line
        .sections
        .iter()
        .filter(|s| !w.jumpers.is_empty() && w.others.contains_key(&s.id))
    {
        for p in &s.points {
            holding.entry(p).or_default().push(&s.id);
        }
    }
    for j in line.jumpers.iter().filter(|j| w.jumpers.contains(&j.id)) {
        for end in [&j.from, &j.to] {
            match end {
                ohl_line::JumperEnd::Wire(at) => read.extend(
                    holding
                        .get(at)
                        .into_iter()
                        .flatten()
                        .map(|s| (*s).to_owned()),
                ),
                ohl_line::JumperEnd::Tap { tap } => read.extend(
                    line.tap_section(tap, 0)
                        .filter(|s| w.others.contains_key(&s.id))
                        .map(|s| s.id.clone()),
                ),
            }
        }
    }
    let wire_rules: Vec<&Rule> = input
        .rules
        .iter()
        .filter(|r| matches!(r.target, ohl_clearance::Target::SameLine { .. }))
        .filter(|r| report.cases.iter().any(|c| ohl_clearance::applies(r, c)))
        .collect();
    let mut reach = 0.0;
    let mut bounds: BTreeMap<String, Vec<ohl_scope::SpanChord>> = BTreeMap::new();
    if !wire_rules.is_empty() {
        let near = crate::run_on::Near::of(
            line,
            &|s: &ohl_line::Section| checked.contains(s.id.as_str()),
            &|s: &ohl_line::Section| w.others.contains_key(&s.id),
        );
        reach = wire_rules
            .iter()
            .map(|r| r.reach_in_plan(voltages, voltages, near.top))
            .fold(0.0, f64::max);
        let (found, b) = near.within(reach);
        read.extend(found);
        bounds = b;
    }
    let routes: BTreeSet<&str> = read
        .iter()
        .flat_map(|s| w.others.get(s).into_iter().flatten())
        .map(String::as_str)
        .collect();
    report.neighbours.push(if wire_rules.is_empty() {
        format!(
            "Working on {}: {} section(s) and {} jumper(s) checked; no rule between this \
             line's wires applies, so no wire of the other routes is needed{}.",
            w.words,
            checked.len(),
            w.jumpers.len(),
            if read.is_empty() {
                String::new()
            } else {
                format!(
                    " ({} section(s) of other routes solved with the jumpers checked)",
                    read.len()
                )
            }
        )
    } else if read.is_empty() {
        format!(
            "Working on {}: {} section(s) and {} jumper(s) checked; no wire of the other \
             routes within the rules' reach ({reach:.1} m), none read.",
            w.words,
            checked.len(),
            w.jumpers.len()
        )
    } else {
        format!(
            "Working on {}: {} section(s) and {} jumper(s) checked; read as targets, \
             read-only, within the rules' reach ({reach:.1} m): {} section(s) of {} {} — \
             their wires solved in every position checked, their findings with each other \
             not reported.",
            w.words,
            checked.len(),
            w.jumpers.len(),
            read.len(),
            if routes.len() == 1 { "route" } else { "routes" },
            routes.into_iter().collect::<Vec<_>>().join(", ")
        )
    });
    (read.into_iter().collect(), bounds)
}

impl Input {
    /// The input of one weather case already solved (`shapes`, `jumpers`),
    /// without wind steps: the check as it was for the case shown (tests).
    #[cfg(test)]
    pub fn one_case(
        m: &Model,
        case: &ohl_weather::WeatherCase,
        shapes: Vec<SectionShape>,
        jumpers: Vec<JumperShape>,
        rules: Vec<Rule>,
    ) -> Self {
        let full = case.wind_pressure.si();
        Self {
            line: ohl_line::Line::clone(&m.line),
            library: m.library.clone(),
            states: vec![WindState {
                case: case.clone(),
                name: case.name.clone(),
                pressure: full,
                full,
                side: (full > 0.0).then_some(case.wind_from),
                band_only: false,
                other_shapes: false,
                lifted_only: false,
            }],
            gone: {
                let mut gone = crate::check_ui::cases_not_in_project(m, &rules);
                for words in missing_points(m, &rules) {
                    gone.other(words);
                }
                gone
            },
            solved: Some(vec![(shapes, jumpers)]),
            sections: Vec::new(),
            rules,
            scheme: m.scheme.clone(),
            cloud: m.cloud.clone(),
            survey: m.survey.clone(),
            ground: m.ground.clone(),
            surfaces: Default::default(),
            corridor: m.sources.corridor,
            check: Default::default(),
            progress: Default::default(),
            done: Default::default(),
            cancel: Default::default(),
            points: 0,
            arc: None,
            neighbours: None,
            worked: None,
        }
    }
}

/// What the `rules` do not find where files of LiDAR points are gone on
/// without ([`crate::check_ground::missing`]).
pub(crate) fn missing_points(model: &Model, rules: &[Rule]) -> Vec<String> {
    let ground = rules.iter().filter(|r| r.target == Target::Ground);
    let points = |r: &Rule| matches!(r.target, Target::Points { .. });
    crate::check_ground::missing(
        model,
        ground.map(|r| r.surface.as_deref()),
        model.cloud.is_some() && rules.iter().any(points),
    )
}

fn wire_selection(w: &Wire) -> Selection {
    match w.section.strip_prefix("jumper:") {
        Some(id) => Selection::Jumper(id.to_owned()),
        None => Selection::Span {
            section: w.section.clone(),
            span: w.span,
        },
    }
}

/// What the envelope is kept by: the rule, the measure, the wire and the
/// other wire. The rule by its index in the whole rule list: a
/// calculation group's list ([`ohl_clearance::calculation::only`]) keeps
/// every rule in its place, so two groups' rules never share an index
/// and a finding never hides another rule's.
type Key = (usize, &'static str, String, Option<String>);

/// The findings of one result (vertical and radial) at position `case`
/// (`state`), into the envelope `out`: per rule, measure and wire (pair)
/// the lowest, with how many positions are below.
#[allow(clippy::too_many_arguments)]
fn findings(
    k: usize,
    rule: &Rule,
    a: &Wire,
    b: Option<&Wire>,
    r: &WireResult,
    case: &str,
    state: usize,
    out: &mut BTreeMap<Key, Finding>,
) {
    for (measure, hit, required, count) in r.measures() {
        if let (Some(h), Some(req)) = (hit, required)
            && h.distance < req
        {
            // A vertical clearance drawn vertical: its wire end straight
            // above (below) the target (decided 2026-10-22).
            let (at, target) = h.drawn(measure == "vertical");
            let key = (
                k,
                measure,
                wire_selection(a).describe(),
                b.map(|w| wire_selection(w).describe()),
            );
            // Its cross-section, from the wires measured: only when it is
            // kept (the lowest so far of its key).
            let kept = out
                .get(&key)
                .is_none_or(|o| h.distance - req < o.distance - o.required);
            let zone_width =
                (measure == "vertical").then(|| r.required.band.unwrap_or(rule.vertical_band));
            let cut = kept.then(|| {
                Box::new(ohl_clearance::wire_cut::cut(
                    a, b, h.wire, h.target, req, zone_width,
                ))
            });
            let f = Finding {
                rule: rule.name.clone(),
                measure,
                wire: wire_selection(a),
                other: b.map(wire_selection),
                distance: h.distance,
                required: req,
                at,
                target,
                class: h.class,
                count: count.max(1),
                band: if measure == "vertical" {
                    r.required.band
                } else {
                    None
                },
                case: case.to_owned(),
                state,
                positions: 1,
                other_shape: [a.other_shape, b.is_some_and(|b| b.other_shape)],
                cut,
            };
            keep(out, key, f);
        }
    }
}

/// `f` into the envelope `out` at `key`: the lower kept, the positions
/// counted.
fn keep(out: &mut BTreeMap<Key, Finding>, key: Key, f: Finding) {
    match out.get_mut(&key) {
        Some(o) => {
            let positions = o.positions + f.positions;
            if f.distance - f.required < o.distance - o.required {
                *o = f;
            }
            o.positions = positions;
        }
        None => {
            out.insert(key, f);
        }
    }
}

/// `r`'s hits folded into `into` (the lower of each kept).
fn fold(into: &mut Option<WireResult>, r: &WireResult) {
    let Some(i) = into else {
        *into = Some(r.clone());
        return;
    };
    if r.vertical
        .is_some_and(|h| i.vertical.is_none_or(|o| h.distance < o.distance))
    {
        i.vertical = r.vertical;
    }
    if r.radial
        .is_some_and(|h| i.radial.is_none_or(|o| h.distance < o.distance))
    {
        i.radial = r.radial;
    }
}

/// Wire to wire on the swing arc (decided 2026-10-28): every swing of
/// `arcs` ([`ohl_clearance::wire_arc`]) first in coarse steps over all
/// its wires (each thicker by half a coarse step: a pair meeting every
/// rule there meets it on the whole swing), then the pairs that may not
/// — and per rule those near its lowest — swung alone in fine steps, the
/// rules between the line's own wires checked at each sample; per rule,
/// measure and pair the lowest over a swing, counted as one position. The
/// lowest results per rule go to `results`. `words`: what a pair's case says
/// besides (the sets its wires are under).
#[allow(clippy::too_many_arguments)]
fn swing_findings(
    input: &Input,
    rules: &[Rule],
    states: &[WindState],
    arcs: &[ohl_clearance::zone_arc::ZoneArc],
    cases: &[ohl_clearance::zone_arc::ArcCase],
    voltages: &[Option<ohl_line::electrical::Potential>],
    found: &mut BTreeMap<Key, Finding>,
    results: &mut [Vec<WireResult>],
    (offset, suffix): (usize, &str),
    checked: &dyn Fn(&Wire) -> bool,
    words: &dyn Fn(&Wire, &Wire) -> String,
) -> Result<(), String> {
    use ohl_clearance::wire_arc::{WIRE_ARC_COARSE, WIRE_ARC_STEP, swings};
    // The rules between the line's own wires in one case only.
    let own: Vec<usize> = (0..rules.len())
        .filter(|&k| {
            matches!(rules[k].target, ohl_clearance::Target::SameLine { .. })
                && rules[k].case_pairs.is_empty()
        })
        .collect();
    if own.is_empty() {
        return Ok(());
    }
    let subset: Vec<Rule> = own.iter().map(|&k| rules[k].clone()).collect();
    let check = |wires: &[Wire], name: &str| {
        ohl_clearance::check_case(
            &subset,
            name,
            wires,
            CaseTargets {
                voltages,
                other_voltages: &[],
                ground: None,
                surfaces: &[],
                point_classes: &[],
                points: None,
                other_wires: &[],
                min_reach: 0.0,
            },
        )
    };
    let stopped = || {
        if input.cancel.is_cancelled() {
            Err("stopped".to_owned())
        } else {
            Ok(())
        }
    };
    for swing in swings(arcs, cases, WIRE_ARC_COARSE) {
        let state = &states[swing.state];
        // Coarse: per rule and pair (arcs) the lowest; the pairs below a
        // rule.
        let mut lows: BTreeMap<(usize, usize, usize), f64> = BTreeMap::new();
        let mut below: BTreeSet<(usize, usize)> = BTreeSet::new();
        for k in 0..=swing.samples {
            stopped()?;
            let wires = swing.wires(arcs, k);
            for c in &check(&wires, &state.name)? {
                let Outcome::Pairs(pairs) = &c.outcome else {
                    continue;
                };
                for p in pairs {
                    // A pair of the other routes' wires only: not checked.
                    if !(checked(&c.wires[p.a]) || checked(&c.wires[p.b])) {
                        continue;
                    }
                    let (Some(a), Some(b)) = (
                        swing.arc_of(arcs, &c.wires[p.a]),
                        swing.arc_of(arcs, &c.wires[p.b]),
                    ) else {
                        continue;
                    };
                    let pair = (a.min(b), a.max(b));
                    for (_, hit, required, _) in p.result.measures() {
                        let Some(h) = hit else { continue };
                        let low = lows
                            .entry((c.rule, pair.0, pair.1))
                            .or_insert(f64::INFINITY);
                        *low = low.min(h.distance);
                        if required.is_some_and(|r| h.distance < r) {
                            below.insert(pair);
                        }
                    }
                }
            }
        }
        // And per rule the pairs near its lowest (its lowest in words).
        for r in 0..own.len() {
            let least = lows
                .iter()
                .filter(|((k, _, _), _)| *k == r)
                .map(|(_, d)| *d)
                .fold(f64::INFINITY, f64::min);
            below.extend(
                lows.iter()
                    .filter(|((k, _, _), d)| *k == r && **d <= least + 2.0 * swing.half_step)
                    .map(|((_, a, b), _)| (*a, *b)),
            );
        }
        // Fine: each of those pairs swung alone.
        let mut local: BTreeMap<Key, Finding> = BTreeMap::new();
        let mut lowest: Vec<Option<WireResult>> = vec![None; own.len()];
        for (a, b) in below {
            let fine = swing.only(arcs, &[a, b], WIRE_ARC_STEP);
            for k in 0..=fine.samples {
                stopped()?;
                let f = k as f64 / fine.samples as f64;
                let label = format!(
                    "{}, swing arc: {:.0} of {:.0} Pa {}{suffix}",
                    state.name,
                    f * state.full,
                    state.full,
                    // Where the full blowout's wind comes from: "from the
                    // left", a wind at an angle "from 45°" (until
                    // 2026-11-16 always "from the left" or "right").
                    state.from()
                );
                let wires = fine.wires(arcs, k);
                for c in &check(&wires, &state.name)? {
                    let Outcome::Pairs(pairs) = &c.outcome else {
                        continue;
                    };
                    for p in pairs {
                        let (a, b) = (&c.wires[p.a], &c.wires[p.b]);
                        if !(checked(a) || checked(b)) {
                            continue;
                        }
                        findings(
                            own[c.rule],
                            &subset[c.rule],
                            a,
                            Some(b),
                            &p.result,
                            &format!("{label}{}", words(a, b)),
                            swing.state + offset,
                            &mut local,
                        );
                        fold(&mut lowest[c.rule], &p.result);
                    }
                }
            }
        }
        for (key, mut f) in local {
            f.positions = 1;
            if let Some(c) = f.cut.as_deref_mut() {
                c.swing = true;
            }
            keep(found, key, f);
        }
        for (k, r) in lowest.into_iter().enumerate() {
            results[own[k]].extend(r);
        }
    }
    Ok(())
}

/// What the results say when the swing arc is on and a rule goes to the
/// ground or to LiDAR points (2026-11-12, the wire clearances' review:
/// never silent): they are checked here at the positions solved only.
pub const ARC_GROUND_NOTE: &str = "NOT CHECKED here: the ground and LiDAR points on the swing arc \
     between the blowouts — this window checks them at the positions solved (still air, the full \
     blowouts, the wind steps when ticked); the Vertical and Radial clearances windows check them \
     on the swing arc.";

/// What the results say when a rule has case pairs and the wind is
/// swung or stepped (2026-11-12): the pairs are not.
pub const CASE_PAIRS_NOTE: &str = "NOT CHECKED on the swing arc or the wind steps: the case pairs \
     — each of their two cases at its own full wind only.";

/// What the Clearances window's wind leaves not on the safe side or not
/// checked with `rules`: `arc` its band margins when the swing arc is on,
/// `stepped` the wind steps ticked. Said under the wind before Run and in
/// the results.
pub fn safe_side_notes(
    rules: &[Rule],
    arc: Option<ohl_clearance::positions::BandMargins>,
    stepped: bool,
) -> Vec<&'static str> {
    use ohl_clearance::Target;
    let mut notes = Vec::new();
    // Case pairs: each case at its own full wind (not swung, not
    // stepped).
    if (arc.is_some() || stepped) && rules.iter().any(|r| !r.case_pairs.is_empty()) {
        notes.push(CASE_PAIRS_NOTE);
    }
    let Some(margins) = arc else {
        return notes;
    };
    // A jumper swung with the others, without a margin of its own and
    // without the steps between its blowouts (as the ground windows say).
    let jumpers = rules.iter().any(|r| {
        matches!(r.target, Target::SameLine { .. })
            && r.wires != ohl_clearance::rules::Wires::Sections
    });
    if jumpers && margins.jumper <= 0.0 && !stepped {
        notes.push(ohl_clearance::zone::JUMPER_BAND_NOTE);
    }
    if rules
        .iter()
        .any(|r| matches!(r.target, Target::Ground | Target::Points { .. }))
    {
        notes.push(ARC_GROUND_NOTE);
    }
    notes
}

/// The export's neighbour lines near the wires checked, with their
/// sections near (none: not an offline working set, or no rule to other
/// lines): what was included, read and may be stale said in `report`, and
/// the export's gaps and a reach beyond what it holds as NOT ALL CHECKED.
fn neighbours_near<'a>(
    input: &'a Input,
    line: &Line,
    voltages: &[Option<ohl_line::electrical::Potential>],
    report: &mut Report,
) -> (
    Vec<(&'a ohl_server::offline_checks::NeighbourWires, Vec<String>)>,
    f64,
) {
    let Some(n) = input.neighbours.as_deref() else {
        return (Vec::new(), 0.0);
    };
    let n = match n {
        Ok(n) => n,
        Err(e) => {
            report.not_all_checked.push(format!(
                "NOT ALL CHECKED: the offline working set's neighbours could not be read ({e}): \
                 the rules to other lines checked nothing"
            ));
            return (Vec::new(), 0.0);
        }
    };
    let to_others: Vec<&Rule> = input
        .rules
        .iter()
        .filter(|r| matches!(r.target, ohl_clearance::Target::OtherLines))
        .filter(|r| report.cases.iter().any(|c| ohl_clearance::applies(r, c)))
        .collect();
    if to_others.is_empty() {
        report.neighbours.push(format!(
            "Neighbours from {} read: {} — no rule of this check is to other lines, so none is \
             needed (the rules between this line's wires take the line's own read-only \
             neighbours the file holds).",
            n.export_words(),
            n.read_words()
        ));
        return (Vec::new(), 0.0);
    }
    // The rules' reach for every voltage the neighbours can have, at the
    // highest point (as the network's checks look for candidates).
    let mut all: Vec<Option<ohl_line::electrical::Potential>> = Vec::new();
    for l in &n.lines {
        for p in ohl_clearance::voltages_of(&l.line).unwrap_or_default() {
            if !all.contains(&p) {
                all.push(p);
            }
        }
    }
    let top = line
        .structures
        .iter()
        .chain(n.lines.iter().flat_map(|l| l.line.structures.iter()))
        .flat_map(|s| s.points.iter().map(|p| p.position[2]))
        .fold(0.0, f64::max);
    let reach = to_others
        .iter()
        .map(|r| r.reach_in_plan(voltages, &all, top))
        .fold(0.0, f64::max);
    let Some(checked) = crate::offline_neighbours::sections_bounds(line, &input.sections) else {
        return (Vec::new(), reach);
    };
    let near = n.near(&checked, reach);
    report
        .neighbours
        .push(n.included_words("the targets of the rules to other lines"));
    report.neighbours.push(if near.is_empty() {
        format!("Within the rules' reach ({reach:.1} m): no wire of another line.")
    } else {
        format!(
            "Within the rules' reach ({reach:.1} m), solved in every position checked with \
             their own lines' settings and wires (named LINE:SECTION): {}.",
            near.iter()
                .map(|(l, s)| format!(
                    "line {} ({} of its {} sections)",
                    l.model,
                    s.len(),
                    l.line.sections.len()
                ))
                .collect::<Vec<_>>()
                .join(", ")
        )
    });
    // What their wires' solve leaves out (one parameter set only among it).
    let rules: Vec<Rule> = to_others.iter().map(|r| (*r).clone()).collect();
    let calcs = ohl_clearance::calculation::of_rules(&rules);
    for (l, sections) in &near {
        report
            .notes
            .extend(ohl_clearance::solve_notes::of_other_line(
                &format!("line {}", l.model),
                &l.line,
                &l.library,
                &|s| sections.iter().any(|x| x == s),
                &calcs,
            ));
    }
    report.neighbours.push(n.stale_words());
    report.not_all_checked.extend(n.gaps());
    if reach > n.meta.reach_m || !n.covers(&checked.grown(reach)) {
        report.not_all_checked.push(format!(
            "NOT ALL CHECKED: the rules to other lines reach {reach:.0} m around the wires \
             checked, beyond what the export holds (other lines within {:.0} m of the working \
             set as exported): narrow 2 Scope to the working set's routes, export again with a \
             larger reach, or check on the network",
            n.meta.reach_m
        ));
    }
    (near, reach)
}

/// Of the other lines' wires `others`, those with a piece within `reach`
/// of a piece of `wires` in plan (the targets a pair can be found with:
/// the distance in plan is never more than in space), in their order.
fn targets_near(others: Vec<Wire>, wires: &[Wire], reach: f64) -> Vec<Wire> {
    if others.is_empty() {
        return others;
    }
    let mut grid = ohl_scope::bound::SegmentGrid::new(50.0);
    for w in wires {
        grid.add_polyline(&w.points);
    }
    let within = reach + 1.0;
    others
        .into_iter()
        .filter(|w| {
            w.points.windows(2).any(|s| {
                grid.nearest([s[0][0], s[0][1]], [s[1][0], s[1][1]], within)
                    .is_some()
            }) || (w.points.len() == 1
                && grid
                    .nearest(
                        [w.points[0][0], w.points[0][1]],
                        [w.points[0][0], w.points[0][1]],
                        within,
                    )
                    .is_some())
        })
        .collect()
}

/// The export's neighbour lines `near` in every position of `states`, by
/// calculation `calc` (as the rules' own), each with its own line's
/// settings and wire library: per state, their wires (sections named
/// `LINE:SECTION`, jumpers `jumper:LINE:ID`; one that can rest in two
/// shapes without wind in both, [`ohl_clearance::wires_both_shapes`]).
/// What does not solve is NOT ALL CHECKED in `report`; what such a jumper
/// leaves out is in its notes.
fn other_wires(
    input: &Input,
    near: &[(&ohl_server::offline_checks::NeighbourWires, Vec<String>)],
    calc: ohl_clearance::calculation::Calc,
    states: &[WindState],
    budget: &dyn Fn() -> ohl_core::budget::Budget,
    report: &mut Report,
) -> Result<Vec<Vec<Wire>>, String> {
    let mut per: Vec<Vec<Wire>> = vec![Vec::new(); states.len()];
    for (n, sections) in near {
        let nl = ohl_clearance::calculation::line_for(&n.line, calc);
        let solved = ohl_clearance::zone::solve_states(
            &nl,
            &n.library,
            states,
            sections,
            true,
            &budget(),
            &AtomicUsize::new(0),
        );
        let solved = match solved {
            Ok(s) => s,
            Err(e) if input.cancel.is_cancelled() => return Err(e),
            Err(e) => {
                report.not_all_checked.push(format!(
                    "NOT ALL CHECKED: line {}'s wires near not solved ({e}): not checked against",
                    n.model
                ));
                continue;
            }
        };
        for f in &solved.failed {
            report.not_all_checked.push(format!(
                "NOT ALL CHECKED: line {}: not solved: {f} — not checked against",
                n.model
            ));
        }
        let said = ohl_clearance::zone_run::other_still_called(states, &solved, &|j| {
            format!("line {}: {j}", n.model)
        });
        for note in said {
            if !report.notes.contains(&note) {
                report.notes.push(note);
            }
        }
        for (k, (shapes, jumpers)) in solved.shapes.iter().zip(&solved.jumpers).enumerate() {
            let mut w = ohl_clearance::wires_both_shapes(&nl, shapes, jumpers);
            for wire in &mut w {
                wire.section = match wire.section.strip_prefix("jumper:") {
                    Some(j) => format!("jumper:{}:{j}", n.model),
                    None => format!("{}:{}", n.model, wire.section),
                };
            }
            per[k].extend(w);
        }
    }
    Ok(per)
}

#[cfg(test)]
thread_local! {
    /// Spans taken as not held by their swing band besides those found
    /// (tests: the wind lifts no span of the example lines).
    pub(crate) static UNHELD: std::cell::RefCell<Vec<ohl_clearance::zone_arc::Unheld>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// A position of its own after the states of a check (2026-12-14): a step
/// of the spans the swing band does not hold
/// ([`ohl_clearance::zone_run::lifted_steps`]).
/// Checked for its own wires only (`focus`); the other wires there are
/// targets — their findings are the states'.
struct Extra {
    /// The position.
    state: WindState,
    /// The wires checked there: section (`jumper:ID` for a jumper), span
    /// (None: every one).
    focus: Vec<(String, Option<usize>)>,
}

impl Extra {
    /// Whether `w` is checked in this position.
    fn takes(&self, w: &Wire) -> bool {
        self.focus
            .iter()
            .any(|(s, k)| *s == w.section && k.is_none_or(|k| k == w.span))
    }
}

/// The squares spans' chords are looked up by, m: those within the rules'
/// reach and two wires' margins are looked for, several hundred metres (in
/// squares of 50 m thousands of them for each span of the line,
/// 2026-12-17). What is found is the same whatever the size.
const CHORD_CELL: f64 = 500.0;

/// The sections solved with the spans the swing band does not hold
/// (`unheld`) at their wind steps (2026-12-14), as targets: for the rules
/// between this line's wires of the cases `cases`, every section of those
/// solved (`solved`; empty: every one) whose spans come within the rules'
/// reach of theirs — by the spans' chords and margins, every point of a
/// wire within its margin of its chord's midpoint, as the other routes'
/// sections are read ([`worked_context`]). None without such a rule.
fn step_context(
    line: &Line,
    solved: &[String],
    unheld: &[ohl_clearance::zone_arc::Unheld],
    rules: &[Rule],
    cases: &[String],
) -> Vec<String> {
    let wire_rules: Vec<&Rule> = rules
        .iter()
        .filter(|r| matches!(r.target, ohl_clearance::Target::SameLine { .. }))
        .filter(|r| cases.iter().any(|c| ohl_clearance::applies(r, c)))
        .collect();
    if wire_rules.is_empty() {
        return Vec::new();
    }
    let voltages = ohl_clearance::voltages_of(line).unwrap_or_default();
    let by_id: std::collections::HashMap<&str, &ohl_line::Structure> =
        line.structures.iter().map(|s| (s.id.as_str(), s)).collect();
    let chords =
        |s: &ohl_line::Section| ohl_scope::bound::chords_of(s, |id| by_id.get(id).copied());
    let mut grid = ohl_scope::bound::SegmentGrid::new(CHORD_CELL);
    let (mut margin, mut top): (f64, f64) = (0.0, 0.0);
    for s in &line.sections {
        for c in chords(s) {
            top = top.max(c.top);
            if unheld.iter().any(|u| u.1 == s.id && u.2 == c.span) {
                grid.add(c.a, c.b);
                margin = margin.max(c.margin);
            }
        }
    }
    let reach = wire_rules
        .iter()
        .map(|r| r.reach_in_plan(&voltages, &voltages, top))
        .fold(0.0, f64::max);
    line.sections
        .iter()
        .filter(|s| solved.is_empty() || solved.contains(&s.id))
        .filter(|s| {
            chords(s)
                .iter()
                .any(|c| grid.nearest(c.a, c.b, reach + c.margin + margin).is_some())
        })
        .map(|s| s.id.clone())
        .collect()
}

/// What the run says of the `[check]` keys the window does not show: the
/// method, taken, and those it leaves (2026-12-28; before, nothing).
fn file_asks(check: &ohl_clearance::CheckScope, line: &Line) -> Vec<String> {
    use ohl_clearance::check_scope::Key;
    let method = ohl_clearance::CheckScope {
        method: check.method,
        ..Default::default()
    };
    let mut out = method.taken_notes(line, []);
    let taken = [Key::Circuits, Key::Routes, Key::Cases, Key::Method];
    out.extend(check.not_taken(Some(line), &taken));
    out
}

/// Runs the check. On a line whose routes carry parameters of their own
/// (O17, the one country-wide model's C3): every section is solved under
/// its routes' parameters ([`ohl_line::parameters`]); a section on routes
/// of different parameters is checked again under each of its other sets
/// — against the line's other wires as targets, solved under that set
/// too — and its findings under each are listed, the worst governing
/// (decided 2026-12-09: "it should take the safe side option by
/// default"), said in the notes.
pub fn run(input: &Input) -> Result<Report, String> {
    // The rule file's circuits, each one the line has (an unknown name
    // refused: its wires would be left out unsaid).
    input.check.circuits_known(&input.line)?;
    // Its routes and alignments too (an unknown id chose no wire).
    input.check.routes_known(&input.line)?;
    let mut report = run_one(input)?;
    // The window's own settings (C3's question 14): said.
    let on: Option<BTreeSet<String>> =
        (!input.sections.is_empty()).then(|| input.sections.iter().cloned().collect());
    if let Some(n) = crate::route_parameters::check_defaults(&input.line, on.as_ref()).1 {
        report.notes.insert(0, n);
    }
    // C3's question 16: the routes' library sets' NOT ON THE SAFE SIDE notes.
    report.notes.extend(input.line.route_library_notes());
    report.notes.extend(file_asks(&input.check, &input.line));
    if input.solved.is_some() || !input.line.has_route_parameters() {
        return Ok(report);
    }
    let line = &input.line;
    let routes = line.section_parameter_routes();
    for set in ohl_clearance::parameter_sets::again(line) {
        let again: Vec<String> = set
            .sections
            .iter()
            .filter(|id| input.sections.is_empty() || input.sections.contains(id))
            .cloned()
            .collect();
        if again.is_empty() {
            continue;
        }
        // Their jumpers hang from other ends under this set: checked again
        // too (2026-12-24; before, under the first route's set only).
        let jumpers: BTreeSet<String> = set
            .jumpers
            .into_iter()
            .filter(|j| input.worked.as_ref().is_none_or(|w| w.jumpers.contains(j)))
            .collect();
        let words = set.words;
        let others: BTreeMap<String, Vec<String>> = line
            .sections
            .iter()
            .enumerate()
            .filter(|(_, s)| !again.contains(&s.id))
            .map(|(k, s)| (s.id.clone(), routes[k].clone()))
            .collect();
        let extra = input.under(
            line.with_parameters(&set.parameters),
            again.clone(),
            Worked {
                words: format!("the sections solved again under {words}"),
                jumpers,
                others,
            },
        );
        let r = run_one(&extra)?;
        for mut f in r.findings {
            f.rule = format!("{} (under {words})", f.rule);
            f.state = place(&mut report.states, r.states.get(f.state));
            report.findings.push(f);
        }
        for (rule, lowest) in r.rules {
            report
                .rules
                .push((format!("{rule} (under {words})"), lowest));
        }
        report.not_checked.merge(r.not_checked);
        for n in r.not_all_checked {
            if !report.not_all_checked.contains(&n) {
                report.not_all_checked.push(n);
            }
        }
        report.took += r.took;
        report.cutting += r.cutting;
        report.notes.push(format!(
            "Section(s) {} on routes of different parameters: checked again under {words} — \
             the line's other wires within the rules' reach read as targets, solved under the \
             same parameters; the findings under each set listed, the worst governs (the safe \
             side; Project › Criteria › Parameters per route).",
            again.join(", ")
        ));
    }
    each_under(input, &mut report)?;
    trim_cuts(&mut report.findings);
    Ok(report)
}

/// The place of position `state` of another run among the report's `states`
/// (a finding shows its wind position by it): put there if it is not
/// (2026-12-25; before, its place in its own run, which can be another
/// position here).
fn place(states: &mut Vec<WindState>, state: Option<&WindState>) -> usize {
    let Some(state) = state else {
        return states.len();
    };
    states.iter().position(|s| s == state).unwrap_or_else(|| {
        states.push(state.clone());
        states.len() - 1
    })
}

/// The line, and the sections of it solved, for one set of
/// [`each_under`].
struct UnderSet {
    line: Line,
    /// The set (none: every section as drawn).
    set: Option<ohl_clearance::parameter_sets::Again>,
    /// The sections solved.
    sections: Vec<String>,
}

/// The rules between the line's wires with each wire under a parameter set of
/// its own ([`ohl_clearance::parameter_sets::EachUnder`], 2026-12-25): the
/// sections that take several sets, and those near enough to one for a rule,
/// under every set each takes, at every position of the check — the states,
/// the swing arc, the wind steps of the spans the swing band does not hold —
/// and across the case pairs. The findings go to `report`, their case naming
/// both sets.
///
/// Expected cost: none on a line of one set or without a rule between its
/// wires; else those sections solved once more per set they take, and one
/// more check between them.
fn each_under(input: &Input, report: &mut Report) -> Result<(), String> {
    use ohl_clearance::parameter_sets::{self, EachUnder};
    let whole = by_method(&input.line, input.check.method);
    let read = whole.reading_wires();
    let line = &*read;
    let Some(each) = EachUnder::of(line) else {
        return Ok(());
    };
    let Some(between) = parameter_sets::between(&input.rules) else {
        return Ok(());
    };
    let cases: BTreeSet<&str> = input.states.iter().map(|s| s.name.as_str()).collect();
    let applying: Vec<&Rule> = (between.iter())
        .filter(|r| !r.case_pairs.is_empty() || cases.iter().any(|c| ohl_clearance::applies(r, c)))
        .collect();
    if applying.is_empty() {
        return Ok(());
    }
    let started = Instant::now();
    let voltages = ohl_clearance::voltages_of(line)?;
    let sets = parameter_sets::again(line);
    // The sections checked, and those read as targets with them.
    let is_checked = |id: &str| input.sections.is_empty() || input.sections.iter().any(|s| s == id);
    let known = |id: &str| {
        is_checked(id) || (input.worked.as_ref()).is_some_and(|w| w.others.contains_key(id))
    };
    let several: BTreeSet<&str> = (line.parameter_sets().several().into_iter())
        .map(|k| line.sections[k].id.as_str())
        .filter(|id| known(id))
        .collect();
    if several.is_empty() {
        return Ok(());
    }
    // Those near enough to one of them, by the bounds of their spans.
    let near = crate::run_on::Near::of(line, &|s| several.contains(s.id.as_str()), &|s| {
        !several.contains(s.id.as_str()) && known(&s.id)
    });
    let reach = (applying.iter())
        .map(|r| r.reach_in_plan(&voltages, &voltages, near.top))
        .fold(0.0, f64::max);
    let (found, bounds) = near.within(reach);
    let mut solve: BTreeSet<String> = found;
    solve.extend(several.iter().map(|s| (*s).to_owned()));
    // A jumper is solved only with the sections at both of its ends.
    let index = ohl_line::index::LineIndex::of(line);
    let joined: Vec<String> = (line.jumpers.iter())
        .map(|j| -> Vec<&str> {
            [&j.from, &j.to]
                .into_iter()
                .filter_map(|e| index.end_section(line, e, 0))
                .map(|s| s.id.as_str())
                .collect()
        })
        .filter(|at| at.iter().any(|s| solve.contains(*s)))
        .flatten()
        .map(str::to_owned)
        .collect();
    solve.extend(joined);
    if !solve.iter().any(|s| is_checked(s)) {
        return Ok(());
    }
    let numbered = line.parameter_sets();
    let mut under = vec![UnderSet {
        line: line.clone(),
        set: None,
        sections: solve.iter().cloned().collect(),
    }];
    for set in sets {
        // With the sections solved together with them, so that their jumpers
        // are solved too.
        let sections: Vec<String> = (numbered.sections_of(set.set).into_iter())
            .map(|k| line.sections[k].id.clone())
            .filter(|id| solve.contains(id))
            .collect();
        if !sections.iter().any(|s| set.sections.contains(s)) {
            continue;
        }
        let of = by_method(&input.line, input.check.method).with_parameters(&set.parameters);
        under.push(UnderSet {
            line: of.reading_wires().into_owned(),
            set: Some(set),
            sections,
        });
    }
    let on = input.check.wires_on(line);
    let chosen = |w: &Wire| {
        input.check.takes_circuit(&w.circuit)
            && on.as_ref().is_none_or(|(sections, jumpers)| {
                match w.section.strip_prefix("jumper:") {
                    Some(j) => jumpers.contains(j),
                    None => sections.contains(&w.section),
                }
            })
    };
    // A pair with a wire checked (the others are targets only).
    let checked = |w: &Wire| match (&input.worked, w.section.strip_prefix("jumper:")) {
        (Some(worked), Some(j)) => worked.jumpers.contains(j),
        (None, Some(_)) => true,
        (_, None) => is_checked(&w.section),
    };
    let budget = || {
        ohl_core::budget::Budget::new()
            .time_limit(ohl_clearance::zone::time_limit(input.points))
            .cancel_token(input.cancel.clone())
    };
    // The wires of one position solved on `u`, each with its set.
    let wires = |u: &UnderSet, l: &Line, shapes: &[SectionShape], jumpers: &[JumperShape]| {
        let mut w = ohl_clearance::wires_both_shapes(l, shapes, jumpers);
        w.retain(&chosen);
        match &u.set {
            None => each.drawn(&w),
            Some(set) => EachUnder::under(set, &w),
        }
    };
    let words = |a: &Wire, b: &Wire| format!(", {}", each.pair_words(a.under, b.under));
    let states = &input.states;
    let n = states.len();
    let mut found: BTreeMap<Key, Finding> = BTreeMap::new();
    let mut results: Vec<Vec<WireResult>> = vec![Vec::new(); between.len()];
    let mut not_checked = ohl_clearance::NotChecked::default();
    // The positions of these findings: the states, then the wind steps.
    let mut told: Vec<WindState> = states.clone();
    let mut outside: Option<String> = None;
    for calc in ohl_clearance::calculation::of_rules(&input.rules) {
        let Some(rules) =
            parameter_sets::between(&ohl_clearance::calculation::only(&input.rules, calc))
        else {
            continue;
        };
        let suffix = calc.map_or(String::new(), |c| format!(", {}", c.label()));
        let mut at: Vec<Vec<Vec<Wire>>> = vec![Vec::new(); n];
        let mut arcs: Vec<ohl_clearance::zone_arc::ZoneArc> = Vec::new();
        let arc_cases = ohl_clearance::zone_arc::arc_cases(states);
        let mut unheld: Vec<ohl_clearance::zone_arc::Unheld> = Vec::new();
        for u in &under {
            let l = ohl_clearance::calculation::line_for(&u.line, calc);
            let s = ohl_clearance::zone::solve_states(
                &l,
                &input.library,
                states,
                &u.sections,
                true,
                &budget(),
                &input.done,
            )?;
            if let Some(set) = &u.set {
                for f in &s.failed {
                    not_checked.other(format!("not solved{suffix}, under {}: {f}", set.words));
                }
            }
            for (k, (shapes, jumpers)) in s.shapes.iter().zip(&s.jumpers).enumerate() {
                at[k].push(wires(u, &l, shapes, jumpers));
            }
            if let Some(margins) = input.arc {
                // (What the band leaves out is said by the runs before.)
                let (made, _, lifted) = ohl_clearance::zone_arc::zone_arcs_with(
                    &l,
                    &s.shapes,
                    &s.jumpers,
                    &arc_cases,
                    margins,
                    true,
                    &budget(),
                    &|| {},
                )?;
                for mut a in made {
                    let one = std::slice::from_ref(&a.wire);
                    let own = match &u.set {
                        None => each.drawn(one),
                        Some(set) => EachUnder::under(set, one),
                    };
                    if let Some(w) = own.into_iter().next().filter(|w| chosen(w)) {
                        a.wire = w;
                        arcs.push(a);
                    }
                }
                for x in lifted {
                    if !unheld.contains(&x) {
                        unheld.push(x);
                    }
                }
            }
        }
        #[cfg(test)]
        UNHELD.with(|u| unheld.extend(u.borrow().iter().cloned()));
        // In the line's order, as the wires of a position are.
        arcs.sort_by_key(|a| each.place(&a.wire));
        // The spans a swing band does not hold under some set: their wind
        // steps, every wire there under every set.
        let first_step = told.len();
        if !unheld.is_empty() {
            let mut steps: Vec<Vec<Vec<Wire>>> = Vec::new();
            for u in &under {
                let l = ohl_clearance::calculation::line_for(&u.line, calc);
                let s = ohl_clearance::zone_run::lifted_steps(
                    &l,
                    &input.library,
                    states,
                    &arc_cases,
                    &unheld,
                    &u.sections,
                    true,
                    &budget(),
                )?;
                if steps.is_empty() {
                    steps = vec![Vec::new(); s.states.len()];
                    told.extend(s.states.iter().cloned());
                }
                for f in &s.failed {
                    not_checked.other(format!("not solved{suffix}: {f}"));
                }
                for (k, (shapes, jumpers)) in s.shapes.iter().zip(&s.jumpers).enumerate() {
                    steps[k].push(wires(u, &l, shapes, jumpers));
                }
            }
            at.extend(steps);
        }
        let lists: Vec<Vec<Wire>> = at.into_iter().map(|of| each.together(of)).collect();
        if outside.is_none() {
            outside = crate::run_on::outside_bound(lists.iter().flatten(), &bounds);
        }
        for (k, list) in lists.iter().enumerate() {
            if input.cancel.is_cancelled() {
                return Err("stopped".into());
            }
            let position = if k < n { k } else { first_step + k - n };
            let state = told[position].clone();
            if state.band_only {
                continue;
            }
            let checks = ohl_clearance::check_case(
                &rules,
                &state.name,
                list,
                CaseTargets {
                    voltages: &voltages,
                    other_voltages: &[],
                    ground: None,
                    surfaces: &[],
                    point_classes: &[],
                    points: None,
                    other_wires: &[],
                    min_reach: 0.0,
                },
            )?;
            for c in &checks {
                let Outcome::Pairs(pairs) = &c.outcome else {
                    continue;
                };
                for p in pairs {
                    let (a, b) = (&c.wires[p.a], &c.wires[p.b]);
                    if !(checked(a) || checked(b)) {
                        continue;
                    }
                    let mut position = position;
                    if a.other_shape || b.other_shape {
                        position = place(&mut told, Some(&state.in_other_shapes()));
                    }
                    let label = format!("{}{suffix}{}", told[position].describe(), words(a, b));
                    findings(
                        c.rule,
                        &rules[c.rule],
                        a,
                        Some(b),
                        &p.result,
                        &label,
                        position,
                        &mut found,
                    );
                    results[c.rule].push(p.result.clone());
                }
            }
        }
        if input.arc.is_some() {
            swing_findings(
                input,
                &rules,
                states,
                &arcs,
                &arc_cases,
                &voltages,
                &mut found,
                &mut results,
                (0, &suffix),
                &checked,
                &words,
            )?;
        }
        // The case pairs, each case at its own full wind.
        let full: Vec<usize> = (0..n)
            .filter(|&k| (states[k].pressure - states[k].full).abs() < 1e-9)
            .collect();
        let cases: Vec<(&str, &[Wire])> = (full.iter())
            .map(|&k| (states[k].name.as_str(), lists[k].as_slice()))
            .collect();
        for c in &ohl_clearance::check_case_pairs(&rules, &cases, &voltages) {
            let (first, second) = (full[c.first], full[c.second]);
            for p in &c.pairs {
                let (a, b) = (&c.wires[p.a], &c.others[p.b]);
                if !(checked(a) || checked(b)) {
                    continue;
                }
                let of = |k: usize, w: &Wire| {
                    if w.other_shape {
                        states[k].in_other_shapes()
                    } else {
                        states[k].clone()
                    }
                };
                let (x, y) = (of(first, a), of(second, b));
                let label = format!("{} × {}{suffix}{}", x.describe(), y.describe(), words(a, b));
                let position = place(&mut told, Some(&x));
                findings(
                    c.rule,
                    &rules[c.rule],
                    a,
                    Some(b),
                    &p.result,
                    &label,
                    position,
                    &mut found,
                );
                results[c.rule].push(p.result.clone());
            }
        }
    }
    // Their cross-sections: the two wires and the ground.
    add_surroundings(
        &mut found,
        &input.line,
        0..told.len(),
        &[],
        &between,
        input.ground.as_deref(),
        &[],
    );
    for (k, of) in results.iter().enumerate() {
        if !of.is_empty() {
            report.rules.push((
                format!("{} ({EACH_UNDER})", between[k].name),
                ohl_clearance::lowest(of.iter(), false),
            ));
        }
    }
    for mut f in found.into_values() {
        f.rule = format!("{} ({EACH_UNDER})", f.rule);
        f.state = place(&mut report.states, told.get(f.state));
        report.findings.push(f);
    }
    report
        .findings
        .sort_by(|a, b| (a.distance - a.required).total_cmp(&(b.distance - b.required)));
    report.not_all_checked.extend(not_checked.notes());
    report.not_checked.merge(not_checked);
    report.notes.push(each.note());
    report.notes.extend(each.left_out());
    report.notes.extend(outside);
    report.took += started.elapsed();
    Ok(())
}

/// What a rule's name says of the pairs [`each_under`] finds.
const EACH_UNDER: &str = "each wire under a set of its own";

/// `line` with every section solved by `method` (none: each by its own).
fn by_method(
    line: &Line,
    method: Option<ohl_line::condition::Method>,
) -> std::borrow::Cow<'_, Line> {
    ohl_clearance::check_scope::line_by(line, method)
}

impl Input {
    /// This input on `line` (a set of parameters as its criteria), the
    /// sections `sections` checked, the others `worked` read as targets;
    /// solved again (O17, C3: a section under another set of its routes).
    fn under(&self, line: Line, sections: Vec<String>, worked: Worked) -> Self {
        Self {
            line,
            library: self.library.clone(),
            // (Said once, by the first check.)
            gone: Default::default(),
            states: self.states.clone(),
            solved: None,
            sections,
            rules: self.rules.clone(),
            scheme: self.scheme.clone(),
            cloud: self.cloud.clone(),
            survey: self.survey.clone(),
            ground: self.ground.clone(),
            surfaces: self.surfaces.clone(),
            corridor: self.corridor,
            check: self.check.clone(),
            progress: self.progress.clone(),
            done: self.done.clone(),
            cancel: self.cancel.clone(),
            points: self.points,
            arc: self.arc,
            neighbours: self.neighbours.clone(),
            worked: Some(worked),
        }
    }
}

/// [`run`] for one parameter set: the check itself.
fn run_one(input: &Input) -> Result<Report, String> {
    let named = input.surfaces.read();
    let surfaces: Vec<(String, &Terrain)> =
        named.iter().map(|(n, t)| (n.clone(), t.as_ref())).collect();
    let started = Instant::now();
    let rules = &input.rules;
    let states = &input.states;
    let mut report = Report {
        states: states.clone(),
        ..Report::default()
    };
    for s in states {
        if !report.cases.contains(&s.name) {
            report.cases.push(s.name.clone());
        }
    }
    if states.is_empty() {
        return Err("no weather case of the rules is in the model (or in the scope)".into());
    }
    // Every section by the method chosen (for the rules without a
    // calculation of their own).
    let base = by_method(&input.line, input.check.method);
    // C3's question 24: each section's and jumper's wire as its route's
    // library set reads it ([`ohl_line::Line::reading_wires`]).
    let read = base.reading_wires();
    let line = &*read;
    // Voltages of the sections: every rule must cover them.
    let voltages = ohl_clearance::voltages_of(line)?;
    // An offline working set's neighbours near the checked wires: the
    // rules to other lines take their wires (2026-11-23).
    let (near, reach) = neighbours_near(input, line, &voltages, &mut report);
    // Working on chosen routes (decision 17): the other routes' sections
    // within the wire rules' reach solved too, as targets only.
    let (context, bounds) = worked_context(input, line, &voltages, &mut report);
    let mut bound_said = false;
    let solved_sections: Vec<String> = if context.is_empty() {
        input.sections.clone()
    } else {
        line.sections
            .iter()
            .filter(|s| input.sections.contains(&s.id) || context.contains(&s.id))
            .map(|s| s.id.clone())
            .collect()
    };
    // The jumpers' clamps of the sections checked and read.
    let looked_at: BTreeSet<&str> = solved_sections.iter().map(String::as_str).collect();
    let on = |id: &str, _: &str| looked_at.is_empty() || looked_at.contains(id);
    let of = ohl_loads::jumper_notes::Computed::Distance;
    report
        .notes
        .extend(ohl_loads::jumper_notes::wire_note(line, of, &on));
    let checked = |w: &Wire| match &input.worked {
        None => true,
        Some(worked) => match w.section.strip_prefix("jumper:") {
            Some(j) => worked.jumpers.contains(j),
            None => input.sections.contains(&w.section),
        },
    };
    let mut other_voltages: Vec<Option<ohl_line::electrical::Potential>> = Vec::new();
    for (n, _) in &near {
        for p in
            ohl_clearance::voltages_of(&n.line).map_err(|e| format!("line {}: {e}", n.model))?
        {
            if !other_voltages.contains(&p) {
                other_voltages.push(p);
            }
        }
    }
    for rule in rules
        .iter()
        .filter(|r| report.cases.iter().any(|c| ohl_clearance::applies(r, c)))
    {
        rule.check_voltages(&voltages, &other_voltages)
            .map_err(|e| match near.is_empty() {
                true => e,
                false => format!("{e} (a voltage of the export's neighbour lines)"),
            })?;
    }
    let limit = ohl_clearance::zone::time_limit(input.points);
    let budget = || {
        ohl_core::budget::Budget::new()
            .time_limit(limit)
            .cancel_token(input.cancel.clone())
    };
    let point_classes: Vec<Vec<u8>> = rules
        .iter()
        .map(|r| r.point_classes(|role| input.scheme.codes_with_role(role)))
        .collect();
    // "Down to the ground" by the terrain's classes (decided 2026-11-11):
    // the rules that do not give it take it for this run when all their
    // classes are classes the terrain surface is built from; said.
    let mut resolved = rules.clone();
    let by_default = ohl_clearance::rules::default_to_ground(
        &mut resolved,
        &point_classes,
        &input.scheme.codes_with_role("ground"),
    );
    let rules = &resolved;
    // The points of the rules that apply (in a weather case checked, to a
    // wire checked): the survey file's coded ones, and the point cloud's,
    // read once the wires are solved, as far as the rules look from them
    // (2026-12-26; every position checked against them).
    let sections: BTreeSet<String> = input.sections.iter().cloned().collect();
    let of_check = ohl_clearance::WiresChecked::of(
        line,
        &input.check,
        Some(&sections).filter(|s| !s.is_empty()),
    );
    let run_cases = report.cases.clone();
    let applies = crate::run_points::applies(&run_cases, &of_check);
    let wanted = crate::run_points::classes(rules, &point_classes, &applies);
    let mut points = crate::run_points::of_run(
        input.cloud.as_deref(),
        input.survey.as_deref(),
        &wanted,
        input.corridor,
        &input.scheme,
    );
    let withheld = match input.cloud.as_deref().filter(|_| !wanted.is_empty()) {
        Some(spec) => crate::lidar_edit::withheld_of(spec)?,
        None => Vec::new(),
    };
    report.notes.extend(crate::run_points::notes(
        &withheld,
        input.survey.as_deref(),
        &wanted,
        crate::run_points::ground(rules, &applies),
    ));
    // A rule that takes none of the wires: said.
    let in_a_case = |r: &&Rule| run_cases.iter().any(|c| ohl_clearance::applies(r, c));
    report.notes.extend(
        (rules.iter().filter(in_a_case))
            .filter(|r| !of_check.takes(r))
            .map(|r| ohl_clearance::no_wire(&r.name, r.wires, &r.voltages)),
    );
    let mut found: BTreeMap<Key, Finding> = BTreeMap::new();
    let mut results: Vec<Vec<WireResult>> = vec![Vec::new(); rules.len()];
    let mut skipped: BTreeSet<(usize, String)> = BTreeSet::new();
    let mut not_checked = ohl_clearance::cases_not_run(
        rules,
        states
            .iter()
            .filter(|s| !s.band_only)
            .map(|s| s.name.as_str()),
    );
    not_checked.merge(input.gone.clone());
    // The rules by calculation (decided 2026-11-01): each group checked on
    // the wires solved by its calculation (none: the sections' own, or the
    // method chosen), the others set aside; a case pair's two cases both
    // by its rule's.
    let groups = ohl_clearance::calculation::of_rules(rules);
    let all_rules = rules;
    for (g, calc) in groups.iter().copied().enumerate() {
        let grouped;
        let rules: &[Rule] = if groups.len() == 1 {
            all_rules
        } else {
            grouped = ohl_clearance::calculation::only(all_rules, calc);
            &grouped
        };
        let own_line;
        let line: &Line = match calc {
            None => line,
            Some(_) => {
                own_line = ohl_clearance::calculation::line_for(&input.line, calc).into_owned();
                &own_line
            }
        };
        // Its findings' positions: the states again, after the others'.
        // (After the states of the groups before and their own
        // positions after the states, [`Extra`].)
        let offset = if g == 0 { 0 } else { report.states.len() };
        if g > 0 {
            report.states.extend(states.iter().cloned());
        }
        let suffix = calc.map_or(String::new(), |c| format!(", {}", c.label()));
        // Every position solved (here, unless given); the notes of the
        // jumpers with a second stable shape in still air (2026-12-14).
        let other_notes: Vec<String>;
        let solved: Vec<(Vec<SectionShape>, Vec<JumperShape>)> = match (&input.solved, calc) {
            (Some(s), None) => {
                let mut still = ohl_clearance::positions::StillShapes::default();
                for j in s.iter().flat_map(|(_, jumpers)| jumpers) {
                    still.add(&j.jumper, j);
                }
                let mut notes = still.notes();
                notes.extend(ohl_clearance::solve_notes::of_states(
                    states
                        .iter()
                        .zip(s)
                        .map(|(state, (shapes, _))| (state.name.as_str(), &shapes[..])),
                ));
                other_notes = notes;
                s.clone()
            }
            _ => {
                let s = ohl_clearance::zone::solve_states(
                    line,
                    &input.library,
                    states,
                    &solved_sections,
                    true,
                    &budget(),
                    &input.done,
                )?;
                for f in &s.failed {
                    not_checked.other(format!("not solved{suffix}: {f}"));
                }
                let mut notes = ohl_clearance::zone_run::other_still_of(states, &s);
                notes.extend(ohl_clearance::solve_notes::of_states(
                    states
                        .iter()
                        .zip(&s.shapes)
                        .map(|(state, shapes)| (state.name.as_str(), &shapes[..])),
                ));
                other_notes = notes;
                s.shapes.into_iter().zip(s.jumpers).collect()
            }
        };
        // The export's neighbours in every position (2026-11-23).
        let others = other_wires(input, &near, calc, states, &budget, &mut report)?;
        // The circuits, routes and alignments chosen only (decided 2026-10-27).
        let on = input.check.wires_on(line);
        let chosen = |w: &Wire| {
            input.check.takes_circuit(&w.circuit)
                && on.as_ref().is_none_or(|(sections, jumpers)| {
                    match w.section.strip_prefix("jumper:") {
                        Some(j) => jumpers.contains(j),
                        None => sections.contains(&w.section),
                    }
                })
        };
        // A jumper that can rest in two shapes without wind in both, a
        // wire for each (2026-12-17; before, its second shape was a
        // position of its own, checked against the others' first).
        let mut wires: Vec<Vec<Wire>> = solved
            .iter()
            .map(|(shapes, jumpers)| {
                let mut wires = ohl_clearance::wires_both_shapes(line, shapes, jumpers);
                wires.retain(chosen);
                wires
            })
            .collect();
        // The bounds the other routes' sections were picked by, checked on
        // what was solved (said once).
        if !bound_said
            && let Some(note) = crate::run_on::outside_bound(wires.iter().flatten(), &bounds)
        {
            report.not_all_checked.push(note);
            bound_said = true;
        }
        if wires.iter().all(Vec::is_empty) && (!input.check.circuits.is_empty() || on.is_some()) {
            return Err("no wire of the circuits, routes and alignments chosen".into());
        }
        // The neighbours' wires a checked wire can come within the rules'
        // reach of (as the network's checks take them).
        let mut others: Vec<Vec<Wire>> = others
            .into_iter()
            .zip(&wires)
            .map(|(o, w)| targets_near(o, w, reach))
            .collect();
        // The swing bands (before the positions: the spans they do not
        // hold are checked at their steps).
        let arc_made = match input.arc {
            Some(margins) => {
                let cases = ohl_clearance::zone_arc::arc_cases(states);
                let (shapes, jumpers): (Vec<Vec<SectionShape>>, Vec<Vec<JumperShape>>) =
                    solved.iter().cloned().unzip();
                let made = ohl_clearance::zone_arc::zone_arcs_with(
                    line,
                    &shapes,
                    &jumpers,
                    &cases,
                    margins,
                    true,
                    &ohl_core::budget::Budget::new(),
                    &|| {},
                )?;
                Some((cases, made))
            }
            None => None,
        };
        #[cfg(test)]
        let arc_made = arc_made.map(|(cases, (arcs, notes, mut unheld))| {
            UNHELD.with(|u| unheld.extend(u.borrow().iter().cloned()));
            (cases, (arcs, notes, unheld))
        });
        // Positions of their own after the states (2026-12-14): the spans
        // the band does not hold at their wind steps — each checked for
        // those wires ([`Extra`]), the others there as targets.
        let mut extra: Vec<Extra> = Vec::new();
        if let Some((cases, (_, _, unheld))) = &arc_made
            && !unheld.is_empty()
        {
            let context = step_context(line, &solved_sections, unheld, rules, &report.cases);
            // Their jumpers too where a rule between the wires takes
            // jumpers (the spans checked against them there).
            let jumpers = !context.is_empty()
                && rules.iter().any(|r| {
                    matches!(r.target, ohl_clearance::Target::SameLine { .. })
                        && r.wires != ohl_clearance::Wires::Sections
                });
            let steps = ohl_clearance::zone_run::lifted_steps(
                line,
                &input.library,
                states,
                cases,
                unheld,
                &context,
                jumpers,
                &budget(),
            )?;
            for f in &steps.failed {
                not_checked.other(format!("not solved{suffix}: {f}"));
            }
            let near_steps = other_wires(input, &near, calc, &steps.states, &budget, &mut report)?;
            for ((((state, shapes), jumpers), spans), o) in steps
                .states
                .into_iter()
                .zip(&steps.shapes)
                .zip(&steps.jumpers)
                .zip(steps.spans)
                .zip(near_steps)
            {
                let mut w = ohl_clearance::wires_of(line, shapes, jumpers);
                w.retain(chosen);
                others.push(targets_near(o, &w, reach));
                wires.push(w);
                extra.push(Extra {
                    state,
                    focus: spans.into_iter().map(|(s, k)| (s, Some(k))).collect(),
                });
            }
        }
        // Still air with a jumper in its other shape: a position to name
        // those findings by and to show, its wires those of the still air.
        let n = states.len();
        let mut shaped: Vec<(usize, usize)> = Vec::new();
        for k in 0..n {
            if wires[k].iter().chain(&others[k]).any(|w| w.other_shape) {
                shaped.push((k, offset + n + shaped.len()));
                report.states.push(states[k].in_other_shapes());
            }
        }
        let after = n + shaped.len();
        report.states.extend(extra.iter().map(|e| e.state.clone()));
        // The position (its index among the group's) a finding of `a` and
        // `b` in state `k` is told at.
        let told = |k: usize, a: &Wire, b: Option<&Wire>| -> usize {
            if !(a.other_shape || b.is_some_and(|b| b.other_shape)) {
                return k + offset;
            }
            shaped
                .iter()
                .find(|(s, _)| *s == k)
                .map_or(k + offset, |(_, i)| *i)
        };
        // What the positions are checked against besides the points.
        let place = |k: usize| match k.checked_sub(n) {
            None => &states[k],
            Some(j) => &extra[j].state,
        };
        let targets = |k: usize| CaseTargets {
            voltages: &voltages,
            other_voltages: &other_voltages,
            ground: input.ground.as_deref(),
            surfaces: &surfaces,
            point_classes: &point_classes,
            points: None,
            other_wires: &others[k],
            min_reach: 0.0,
        };
        // The points, read once, as far as the rules look from the wires
        // checked in any position: a stretch at a time, each checked in
        // every position (2026-12-27; before, all of them were held).
        let mut pointed: Vec<Option<PointRules>> = (0..n + extra.len())
            .map(|k| {
                // (The swing band's levels: for the band only.)
                (points.any() && !place(k).band_only)
                    .then(|| PointRules::of(rules, &place(k).name, &wires[k], &targets(k)))
            })
            .collect();
        if points.any() {
            let positions = (states.iter().enumerate())
                .filter(|(_, s)| !s.band_only)
                .map(|(k, s)| (k, &s.name))
                .chain(
                    extra
                        .iter()
                        .enumerate()
                        .map(|(j, e)| (n + j, &e.state.name)),
                );
            let mut width: f64 = 0.0;
            for (k, name) in positions {
                let applying = rules.iter().filter(|r| ohl_clearance::applies(r, name));
                let of = wires[k].iter().filter(|w| checked(w));
                width = width.max(ohl_clearance::reach::read_width(line, applying, of));
            }
            points.by_stretches(
                width,
                |width| ohl_lidar::Corridor::along_spans(line, width),
                &crate::run_points::ReadLimit {
                    count: input.points,
                    most: None,
                    positions: pointed.iter().flatten().count() as u32,
                    cancel: &input.cancel,
                    progress: Some(&input.progress),
                },
                &mut |stretch| {
                    for (rules_of, wires) in pointed.iter_mut().zip(&wires) {
                        if input.cancel.is_cancelled() {
                            return Err("stopped".into());
                        }
                        if let Some(p) = rules_of {
                            p.check(rules, wires, stretch)?;
                        }
                    }
                    Ok(())
                },
            )?;
        }
        for k in 0..n + extra.len() {
            if input.cancel.is_cancelled() {
                return Err("stopped".into());
            }
            let (state, focus) = match k.checked_sub(n) {
                None => (&states[k], None),
                Some(j) => (&extra[j].state, Some(&extra[j])),
            };
            let takes = |w: &Wire| focus.is_none_or(|e| e.takes(w));
            // The swing band's levels (2026-11-16): for the band only.
            if state.band_only {
                continue;
            }
            // Its place among the positions, in words: still air with a
            // jumper in its other shape is told apart.
            let label = format!("{}{suffix}", state.describe());
            let shaped_label = shaped
                .iter()
                .find(|(s, _)| *s == k)
                .map(|(_, i)| format!("{}{suffix}", report.states[*i].describe()));
            let at = |a: &Wire, b: Option<&Wire>| match k.checked_sub(n) {
                None => {
                    let i = told(k, a, b);
                    let words = (i != k + offset).then_some(shaped_label.as_ref());
                    (words.flatten().unwrap_or(&label).as_str(), i)
                }
                Some(j) => (label.as_str(), offset + after + j),
            };
            let checks = ohl_clearance::case::check_case_with(
                rules,
                &state.name,
                &wires[k],
                targets(k),
                pointed[k].take(),
            )?;
            if focus.is_none() {
                let looked = checks.iter().filter(|c| {
                    // (Neighbours at hand and none near: nothing to check.)
                    !(matches!(c.outcome, Outcome::Skipped(Skipped::NoOtherLines))
                        && input.neighbours.is_some())
                });
                not_checked.merge(ohl_clearance::case::not_checked(
                    rules,
                    looked,
                    &checked,
                    input.ground.as_deref(),
                    &surfaces,
                    points.gaps(),
                    &budget(),
                )?);
            }
            for c in &checks {
                let rule = &rules[c.rule];
                match &c.outcome {
                    // Said by the states themselves.
                    Outcome::Skipped(_) if focus.is_some() => {}
                    Outcome::Skipped(why) => {
                        let text = match why {
                            // Said as not checked.
                            Skipped::NoGround | Skipped::NoClasses | Skipped::NoPoints => continue,
                            Skipped::NoOtherLines if input.neighbours.is_some() => format!(
                                "{}: no wire of the export's neighbour lines within its reach \
                                 ({}): nothing of other lines to check against here",
                                rule.name, state.name
                            ),
                            Skipped::NoOtherLines => format!(
                                "{}: other lines are checked by `ohl line --other-line` (or \
                                 with an offline working set's neighbours)",
                                rule.name
                            ),
                            // Below: across the cases.
                            Skipped::AcrossCases => continue,
                        };
                        skipped.insert((c.rule, text));
                    }
                    Outcome::Wires(list) => {
                        for (w, r) in list.iter().enumerate() {
                            // The other routes' wires are targets only.
                            if !checked(&c.wires[w]) || !takes(&c.wires[w]) {
                                continue;
                            }
                            let (label, position) = at(&c.wires[w], None);
                            findings(
                                c.rule,
                                rule,
                                &c.wires[w],
                                None,
                                r,
                                label,
                                position,
                                &mut found,
                            );
                        }
                        results[c.rule].extend(
                            list.iter()
                                .enumerate()
                                .filter(|(w, _)| checked(&c.wires[*w]) && takes(&c.wires[*w]))
                                .map(|(_, r)| r.clone()),
                        );
                    }
                    // Wires of this line, or of the export's neighbour
                    // lines for the rules to other lines.
                    Outcome::Pairs(pairs) => {
                        let targets: &[Wire] =
                            if matches!(rule.target, ohl_clearance::Target::OtherLines) {
                                &others[k]
                            } else {
                                &c.wires
                            };
                        // A pair with a wire checked (the other routes'
                        // wires are targets only).
                        let same = !matches!(rule.target, ohl_clearance::Target::OtherLines);
                        let kept = |p: &&ohl_clearance::PairResult| {
                            (checked(&c.wires[p.a]) || (same && checked(&targets[p.b])))
                                && (takes(&c.wires[p.a]) || (same && takes(&targets[p.b])))
                        };
                        for p in pairs.iter().filter(kept) {
                            let (label, position) = at(&c.wires[p.a], Some(&targets[p.b]));
                            findings(
                                c.rule,
                                rule,
                                &c.wires[p.a],
                                Some(&targets[p.b]),
                                &p.result,
                                label,
                                position,
                                &mut found,
                            );
                        }
                        results[c.rule].extend(pairs.iter().filter(kept).map(|p| p.result.clone()));
                    }
                }
            }
        }
        // The swing arc between the wires: all swung together by one wind.
        if let Some((cases, (mut arcs, notes, _))) = arc_made {
            arcs.retain(|a| chosen(&a.wire));
            report.notes.extend(notes);
            swing_findings(
                input,
                rules,
                states,
                &arcs,
                &cases,
                &voltages,
                &mut found,
                &mut results,
                (offset, &suffix),
                &checked,
                &|_, _| String::new(),
            )?;
        }
        // Jumpers with a second stable shape in still air: both checked
        // (2026-12-14), said.
        for n in other_notes {
            if !report.notes.contains(&n) {
                report.notes.push(n);
            }
        }
        // The case pairs: each case as it is (its own wind, from each side
        // checked; not the steps) against the other.
        let full: Vec<usize> = (0..states.len())
            .filter(|&k| (states[k].pressure - states[k].full).abs() < 1e-9)
            .collect();
        let cases: Vec<(&str, &[Wire])> = full
            .iter()
            .map(|&k| (states[k].name.as_str(), wires[k].as_slice()))
            .collect();
        let pairs = ohl_clearance::check_case_pairs(rules, &cases, &voltages);
        for c in &pairs {
            let rule = &rules[c.rule];
            let (a, b) = (full[c.first], full[c.second]);
            let kept =
                |p: &&ohl_clearance::PairResult| checked(&c.wires[p.a]) || checked(&c.others[p.b]);
            for p in c.pairs.iter().filter(kept) {
                let first = told(a, &c.wires[p.a], None);
                let label = format!(
                    "{} × {}{suffix}",
                    report.states[first].describe(),
                    report.states[told(b, &c.others[p.b], None)].describe()
                );
                findings(
                    c.rule,
                    rule,
                    &c.wires[p.a],
                    Some(&c.others[p.b]),
                    &p.result,
                    &label,
                    first,
                    &mut found,
                );
            }
            results[c.rule].extend(c.pairs.iter().filter(kept).map(|p| p.result.clone()));
        }
        // The cross-sections' surroundings (O34 part 3) while the wires are
        // at hand: this group's worst findings only.
        let t = Instant::now();
        // The wires of every position told: the states', those of the still
        // airs told with a jumper in its other shape, the steps'.
        let drawn: Vec<&[Wire]> = wires[..n]
            .iter()
            .chain(shaped.iter().map(|(k, _)| &wires[*k]))
            .chain(&wires[n..])
            .map(Vec::as_slice)
            .collect();
        add_surroundings(
            &mut found,
            &input.line,
            offset..offset + drawn.len(),
            &drawn,
            rules,
            input.ground.as_deref(),
            &surfaces,
        );
        report.cutting += t.elapsed();
    }
    report.notes.extend(points.said());
    for (k, rule) in rules.iter().enumerate() {
        if rule.case_pairs.is_empty() {
            continue;
        }
        if !matches!(rule.target, ohl_clearance::Target::SameLine { .. }) {
            let text = format!(
                "{}: other lines across weather cases are checked by `ohl line --weather \
                 --other-line`",
                rule.name
            );
            // With the export's neighbours at hand: not checked here, so
            // never passing on that account.
            if !near.is_empty() {
                report.not_all_checked.push(format!(
                    "NOT ALL CHECKED: {text} — not in this window, even with the export's \
                     neighbours"
                ));
            }
            skipped.insert((k, text));
        }
        // (A pair of cases not among those checked: said as not checked.)
    }
    for (k, rule) in rules.iter().enumerate() {
        if !results[k].is_empty() {
            report.rules.push((
                rule.name.clone(),
                ohl_clearance::lowest(results[k].iter(), false),
            ));
        }
    }
    report.notes.extend(skipped.into_iter().map(|(_, t)| t));
    // Not on the safe side, or not checked: said (2026-11-12).
    let stepped = states
        .iter()
        .any(|s| s.pressure > 0.0 && s.pressure < s.full);
    report.notes.extend(
        safe_side_notes(rules, input.arc, stepped)
            .into_iter()
            .map(str::to_owned),
    );
    if input.cloud.is_some()
        && rules
            .iter()
            .any(|r| r.radial.is_some() && matches!(r.target, ohl_clearance::Target::Points { .. }))
    {
        report
            .notes
            .push(ohl_clearance::zone::RADIAL_POINTS_NOTE.to_owned());
    }
    report.notes.extend(by_default);
    // Vertical point rules that cannot see a wire beside a tall object
    // (2026-11-11), once per rule.
    let point_rules: Vec<(&Rule, Vec<u8>)> = rules.iter().zip(point_classes).collect();
    report
        .notes
        .extend(ohl_clearance::rules::beside_notes(&point_rules));
    report.not_all_checked.extend(not_checked.notes());
    report.not_checked = not_checked;
    report.findings = found.into_values().collect();
    report
        .findings
        .sort_by(|a, b| (a.distance - a.required).total_cmp(&(b.distance - b.required)));
    trim_cuts(&mut report.findings);
    report.took = started.elapsed();
    Ok(report)
}

/// The cross-sections of the findings of positions `states` (one
/// calculation group's): the [`MAX_CUTS`] worst keep theirs, given the
/// wires crossing their planes in their wind position (`wires`, by
/// position less the group's offset) and the ground their rule checks
/// (its surface, else `ground`); the others' are dropped. Wires of `line`
/// that are not among `wires` are said to be left out.
///
/// [`MAX_CUTS`]: ohl_clearance::zone_cut::MAX_CUTS
fn add_surroundings(
    found: &mut BTreeMap<Key, Finding>,
    line: &Line,
    states: std::ops::Range<usize>,
    wires: &[&[Wire]],
    rules: &[Rule],
    ground: Option<&Terrain>,
    surfaces: &[(String, &Terrain)],
) {
    // With its rule's index (the key's), not its name: names need not be
    // unique (a Vertical clearances row writes a point rule and a ground
    // rule of one name, the ground rule alone with a surface).
    let mut mine: Vec<(usize, &mut Finding)> = found
        .iter_mut()
        .filter(|(_, f)| states.contains(&f.state) && f.cut.is_some())
        .map(|(key, f)| (key.0, f))
        .collect();
    mine.sort_by(|(_, a), (_, b)| (a.distance - a.required).total_cmp(&(b.distance - b.required)));
    let mut index: BTreeMap<usize, ohl_clearance::wire_cut::WireIndex<'_>> = BTreeMap::new();
    for (n, (rule, f)) in mine.into_iter().enumerate() {
        if n >= ohl_clearance::zone_cut::MAX_CUTS {
            f.cut = None;
            continue;
        }
        let Some(cut) = f.cut.as_deref_mut() else {
            continue;
        };
        let k = f.state - states.start;
        if !cut.swing
            && let Some(w) = wires.get(k)
        {
            index
                .entry(k)
                .or_insert_with(|| ohl_clearance::wire_cut::WireIndex::new(*w).of_line(line))
                .add_wires(cut);
        }
        let surface = rules
            .get(rule)
            .and_then(|r| r.surface.as_deref())
            .and_then(|name| surfaces.iter().find(|(n, _)| n == name).map(|(_, t)| *t));
        if let Some(t) = surface.or(ground) {
            ohl_clearance::wire_cut::add_ground(cut, t);
        }
    }
}

/// Only the [`MAX_CUTS`] worst `findings` keep their cross-section.
///
/// [`MAX_CUTS`]: ohl_clearance::zone_cut::MAX_CUTS
fn trim_cuts(findings: &mut [Finding]) {
    let mut order: Vec<usize> = (0..findings.len())
        .filter(|&k| findings[k].cut.is_some())
        .collect();
    order.sort_by(|&a, &b| {
        let m = |f: &Finding| f.distance - f.required;
        m(&findings[a]).total_cmp(&m(&findings[b]))
    });
    for &k in order.iter().skip(ohl_clearance::zone_cut::MAX_CUTS) {
        findings[k].cut = None;
    }
}

/// Rule files to choose from: the one given, then the project's clearance
/// rules (`*.ohlr`; next to a line file) — but those holding only tension
/// rules (the wire tension check's, 2026-10-22: nothing to check here) or
/// only ice shedding rules (2026-11-02).
/// Rules come from the design code used: none are shipped.
pub fn rule_files(model: &Model, given: Option<&Path>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = given.map(Path::to_path_buf).into_iter().collect();
    let tension_only = |p: &Path| {
        RuleSet::load(p).is_ok_and(|s| {
            s.rules.is_empty() && (!s.tension_rules.is_empty() || !s.ice_shedding_rules.is_empty())
        })
    };
    for p in model.project_files("rules") {
        if tension_only(&p) {
            continue;
        }
        // The project's copy of the file given: listed once.
        if !out.iter().any(|q| q.file_name() == p.file_name()) {
            out.push(p);
        }
    }
    out
}

/// A running check's progress: the share of the points read (when
/// known), the points checked, the wind positions solved and how many,
/// the seconds since Run.
pub type CheckProgress = (Option<f64>, u64, (usize, usize), f64);

/// A running check's progress, start and Stop.
struct Running {
    read: Arc<ohl_pointcloud::ReadProgress>,
    done: Arc<AtomicUsize>,
    total: usize,
    since: Instant,
    cancel: ohl_core::budget::CancelToken,
}

/// The Clearances window's state: the rule file, the last report, the
/// check running.
#[derive(Default)]
pub struct Clearances {
    /// On a network's working set (phase 10): what its wire rules did not
    /// pull in, said with every report run here.
    pub replica_note: Option<String>,
    /// The window is open (Checks › Wire clearances › Show results, View ›
    /// Clearances; a page until 2026-10-27).
    pub open: bool,
    /// Rule files found.
    pub files: Vec<PathBuf>,
    /// The chosen one (index in `files`).
    pub chosen: Option<usize>,
    /// Its rules, or why they could not be read.
    pub rules: Option<Result<Vec<Rule>, String>>,
    /// The last report, or why the check failed.
    pub report: Option<Result<Report, String>>,
    /// Check again after every edit.
    pub auto: bool,
    /// Asked for before the ground of the LiDAR points was there: run once
    /// it is ([`crate::model::Model::ground_waits`]).
    pub wanted_with_ground: bool,
    /// The model changed since the last check started.
    pub stale: bool,
    /// What the rules take where they give none (the project's default
    /// values).
    pub defaults: ohl_clearance::rules::RuleDefaults,
    /// The circuits, routes, alignments and weather cases checked: the
    /// chosen rule file's `[check]` (decided 2026-10-27: as the clearance
    /// windows; the cases 2026-10-28).
    pub check: ohl_clearance::CheckScope,
    /// The wind: each case's own, or the steps from still air to it, from
    /// the sides chosen (the rule file's `[wind]`, as the ground windows';
    /// decided 2026-10-28).
    pub wind: ohl_clearance::rules::WindSteps,
    /// Counts the reports taken (a new one opens the Results tab).
    pub generation: u64,
    /// The results table's rows, by the reports taken and the report's
    /// findings ([`crate::check_ui::CachedRows`]).
    pub rows: crate::check_ui::CachedRows<(u64, usize)>,
    /// The ground of the next run's ground rules in words
    /// ([`crate::check_ground::notes`]): put first in its report's notes.
    pub ground_notes: Vec<String>,
    running: Option<Receiver<Result<Report, String>>>,
    /// The running check's progress (the points read, the positions
    /// solved of how many), start and Stop.
    progress: Option<Running>,
}

impl Clearances {
    /// Rule files for a model; one is chosen when it was given or is the
    /// only one.
    pub fn new(model: &Model, given: Option<&Path>) -> Self {
        let files = rule_files(model, given);
        let chosen = (given.is_some() || files.len() == 1).then_some(0);
        let mut c = Self {
            files,
            ..Self::default()
        };
        if let Some(k) = chosen {
            c.choose(k);
        }
        c
    }

    /// The rule files listed again (another project line has its own):
    /// the one chosen kept by name and read again, else the only one.
    pub fn refresh(&mut self, model: &Model, given: Option<&Path>) {
        let name = self
            .chosen
            .and_then(|k| self.files.get(k))
            .and_then(|p| p.file_name())
            .map(ToOwned::to_owned);
        self.files = rule_files(model, given);
        let k = name
            .and_then(|n| self.files.iter().position(|p| p.file_name() == Some(&n)))
            .or((self.files.len() == 1).then_some(0));
        match k {
            Some(k) => self.choose(k),
            None => {
                (self.chosen, self.rules, self.report) = (None, None, None);
                self.stale = true;
            }
        }
    }

    /// Chooses rule file `k` (reads it).
    pub fn choose(&mut self, k: usize) {
        self.chosen = Some(k);
        let set = self
            .files
            .get(k)
            .map(|p| RuleSet::load_with(p, &self.defaults));
        self.check = match &set {
            Some(Ok(s)) => s.check.clone().unwrap_or_default(),
            _ => Default::default(),
        };
        self.wind = match &set {
            Some(Ok(s)) => s.wind.unwrap_or_default(),
            _ => Default::default(),
        };
        self.rules = set.map(|r| r.map(|r| r.rules));
        self.report = None;
        self.stale = true;
    }

    /// The project's default values: the rules read again when they
    /// changed.
    pub fn set_defaults(&mut self, d: &ohl_line::Defaults) {
        let d = ohl_clearance::rules::RuleDefaults::from(d);
        if d != self.defaults {
            self.defaults = d;
            if let Some(k) = self.chosen {
                self.choose(k);
            }
        }
    }

    /// Whether a check is running.
    pub fn running(&self) -> bool {
        self.running.is_some()
    }

    /// The running check's progress: the share of the points read (when
    /// known), the points checked, the wind positions solved and how many,
    /// the seconds since Run.
    pub fn progress(&self) -> Option<CheckProgress> {
        let p = self.progress.as_ref()?;
        Some((
            p.read.share(),
            p.read.visited.load(std::sync::atomic::Ordering::Relaxed),
            (p.done.load(std::sync::atomic::Ordering::Relaxed), p.total),
            p.since.elapsed().as_secs_f64(),
        ))
    }

    /// Stops the running check (its report says so).
    pub fn stop(&self) {
        if let Some(p) = &self.progress {
            p.cancel.cancel();
        }
    }

    /// Keeps the circuits, routes, alignments and weather cases chosen in
    /// the rule file's `[check]`, the wind in its `[wind]` (read again,
    /// written back; a project's working copy then goes into the project
    /// as the windows' do).
    pub fn save_check(&mut self) -> Result<(), String> {
        let Some(path) = self.chosen.and_then(|k| self.files.get(k)) else {
            return Ok(());
        };
        let mut set = RuleSet::load(path)?;
        let mut check = set.check.clone().unwrap_or_default();
        check.circuits = self.check.circuits.clone();
        check.routes = self.check.routes.clone();
        check.alignments = self.check.alignments.clone();
        check.cases = self.check.cases.clone();
        set.check = Some(check).filter(|c| !c.is_empty());
        // The wind: written once it is not each case's own.
        if set.wind.is_some() || self.wind != Default::default() {
            set.wind = Some(self.wind);
        }
        set.save(path)?;
        self.stale = true;
        Ok(())
    }

    /// Takes a finished check's report; true when one arrived.
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.running else {
            return false;
        };
        match rx.try_recv() {
            Ok(r) => {
                match &r {
                    Ok(rep) => log::info!(
                        "clearances ({}): {} violations in {:.1?}",
                        rep.cases_words(),
                        rep.findings.len(),
                        rep.took
                    ),
                    Err(e) => log::warn!("clearances: {e}"),
                }
                let mut r = r;
                if let (Ok(rep), Some(n)) = (&mut r, &self.replica_note) {
                    rep.not_all_checked.insert(0, n.clone());
                }
                self.report = Some(r);
                self.running = None;
                self.progress = None;
                self.generation += 1;
                true
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.report = Some(Err("the check stopped".into()));
                self.running = None;
                self.progress = None;
                true
            }
        }
    }

    /// Starts a check (unless one runs: then it runs again after).
    pub fn start(&mut self, ctx: &eframe::egui::Context, input: impl FnOnce(Vec<Rule>) -> Input) {
        if self.running.is_some() {
            self.stale = true;
            return;
        }
        let Some(Ok(rules)) = &self.rules else {
            return;
        };
        self.stale = false;
        let input = input(rules.clone());
        self.progress = Some(Running {
            read: input.progress.clone(),
            done: input.done.clone(),
            // Each calculation the rules ask solves every position.
            total: input.states.len() * ohl_clearance::calculation::of_rules(&input.rules).len(),
            since: Instant::now(),
            cancel: input.cancel.clone(),
        });
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let ground = std::mem::take(&mut self.ground_notes);
        std::thread::spawn(move || {
            let _ = tx.send(crate::job::on_ground(|| run(&input)).map(|mut rep| {
                rep.notes.splice(0..0, ground);
                rep
            }));
            ctx.request_repaint();
        });
        self.running = Some(rx);
    }

    /// The violations to draw.
    pub fn findings(&self) -> &[Finding] {
        match &self.report {
            Some(Ok(r)) => &r.findings,
            _ => &[],
        }
    }
}
