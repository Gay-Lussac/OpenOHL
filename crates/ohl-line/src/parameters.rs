// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A route's own parameters (roadmap O17, the one country-wide model's C3;
//! decided 2026-12-09: "in terms of parameters i would say they should be
//! given per route"; the engine change decided 2026-12-10).
//!
//! A line's **criteria** — the calculation options (`solver`), the
//! creep-stretch weather cases (`creep_stretch`), the bimetallic conductor
//! model (`bimetallic`), the electrical settings (`electrical`) and the
//! default values (`defaults`) — are the line's own ([`Line::parameters`]).
//! A route may carry **its own set** ([`crate::route::Route::parameters`],
//! line file version 28): the sections on it are then solved and checked
//! under the route's set. A route without one takes the line's, so a file
//! of before reads, solves and writes as it did.
//!
//! **Which set a section takes**: those of the routes all its structures
//! share (a structure on no route left out); where they share none (a
//! section from one route into another), those of every route its
//! structures are on; a section on no route takes the line's
//! ([`Line::section_parameter_routes`]). A section whose routes carry
//! **different sets** is solved under **each**, and every check keeps the
//! worst (decided 2026-12-09: "it should take the safe side option by
//! default"): the first of its own routes' sets
//! ([`ParameterSets::governing`]) is the one it is drawn with.
//!
//! **How a section is solved under its set**: the whole line with that
//! set as its criteria ([`Line::with_parameters`]), so the solve is the
//! line's own, call for call — a line whose routes all carry the line's
//! set, or none, is solved exactly as before (bit for bit). The sections
//! solved together with a section (a shared assembly, a spacer, a jumper's
//! pull; at calculation levels 3 and 4 the structures they share) are
//! solved under the same set in that solve; where such a neighbour is on
//! a route of another set, both sections are solved under both sets
//! ([`ParameterSets::of`]), the worst kept — the envelope of solves each
//! admissible for one of the routes. The exact mixed solve (each section
//! under its own set within one coupled solve) is not made: see the theory
//! page *Parameters per route*.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{Defaults, Line, SolverOptions, condition, electrical};

/// The criteria a route may carry of its own (Project › Criteria): what the
/// line carries at its top level, the same fields.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parameters {
    /// Criteria › Creep-Stretch ([`Line::creep_stretch`]).
    #[serde(default, skip_serializing_if = "condition::CreepStretch::is_empty")]
    pub creep_stretch: condition::CreepStretch,
    /// Criteria › Bimetallic conductor model ([`Line::bimetallic`]).
    #[serde(
        default,
        skip_serializing_if = "ohl_cables::BimetallicModel::is_default"
    )]
    pub bimetallic: ohl_cables::BimetallicModel,
    /// Criteria › Calculation options ([`Line::solver`]).
    #[serde(default, skip_serializing_if = "SolverOptions::is_default")]
    pub solver: SolverOptions,
    /// Criteria › Default values ([`Line::defaults`]).
    #[serde(default, skip_serializing_if = "Defaults::is_default")]
    pub defaults: Defaults,
    /// Criteria › Electrical settings ([`Line::electrical`]).
    #[serde(
        default,
        skip_serializing_if = "electrical::ElectricalSettings::is_default"
    )]
    pub electrical: electrical::ElectricalSettings,
    /// The library set (C3's question 16; [`crate::route_libraries`]): 0
    /// the model's library, `k` the line's
    /// `route_libraries.sets[k - 1]`. Never stored (a route's pins are the
    /// network's): set from the line's [`Line::route_libraries`] when the
    /// sets are found, so that routes of different library sets are
    /// different sets.
    #[serde(skip)]
    pub library: usize,
}

/// The names of the parameters, as the server's locks and the words name
/// them (`ohl network parameters lock NAME`).
pub const PARAMETER_NAMES: [&str; 5] = [
    "creep_stretch",
    "bimetallic",
    "solver",
    "defaults",
    "electrical",
];

impl Parameters {
    /// Whether the criteria differ from `other`'s (the library set left
    /// out: a stored set carries none).
    pub fn differs_from(&self, other: &Self) -> bool {
        !self.differing(other).is_empty()
    }

    /// The names of the parameters that differ between `self` and `other`
    /// ([`PARAMETER_NAMES`]).
    pub fn differing(&self, other: &Self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.creep_stretch != other.creep_stretch {
            out.push("creep_stretch");
        }
        if self.bimetallic != other.bimetallic {
            out.push("bimetallic");
        }
        if self.solver != other.solver {
            out.push("solver");
        }
        if self.defaults != other.defaults {
            out.push("defaults");
        }
        if self.electrical != other.electrical {
            out.push("electrical");
        }
        out
    }

    /// The criteria menu's name of parameter `name` ([`PARAMETER_NAMES`]).
    pub fn words(name: &str) -> &'static str {
        match name {
            "creep_stretch" => "Creep-Stretch",
            "bimetallic" => "Bimetallic conductor model",
            "solver" => "Calculation options",
            "defaults" => "Default values",
            "electrical" => "Electrical settings",
            _ => "(unknown parameter)",
        }
    }
}

/// The parameter sets of a line and which sections take which
/// ([`ParameterSets::of`]).
#[derive(Debug, Clone, PartialEq)]
pub struct ParameterSets {
    /// The distinct sets, the line's own first, then the routes' in the
    /// order of their first route (by the line's routes); each with the
    /// routes taking it (the line's: the routes without a set of their
    /// own, and none for sections on no route).
    pub sets: Vec<(Parameters, Vec<String>)>,
    /// For each section of the line, in order: the sets it is solved
    /// under (indices into `sets`, ascending; never empty).
    pub of_section: Vec<Vec<usize>>,
    /// For each section, in order: its governing set, the first of its
    /// own routes' sets (before the sets of the sections solved together
    /// with it are added): what it is drawn with.
    pub governing_set: Vec<usize>,
    /// For each section, in order: the sets of its own routes (indices,
    /// ascending; never empty) — those it may be under, before the sets of
    /// the sections solved together with it are added.
    pub own: Vec<Vec<usize>>,
}

impl ParameterSets {
    /// One set for every section: the line is solved as before.
    pub fn is_trivial(&self) -> bool {
        self.sets.len() <= 1
    }

    /// The set section `k` is drawn with: the first of its own routes'
    /// sets ([`Self::governing_set`]).
    pub fn governing(&self, k: usize) -> usize {
        self.governing_set.get(k).copied().unwrap_or(0)
    }

    /// The sections (indices) solved under several sets.
    pub fn several(&self) -> Vec<usize> {
        (0..self.of_section.len())
            .filter(|&k| self.of_section[k].len() > 1)
            .collect()
    }

    /// The sections (indices) solved under set `i`.
    pub fn sections_of(&self, i: usize) -> Vec<usize> {
        (0..self.of_section.len())
            .filter(|&k| self.of_section[k].contains(&i))
            .collect()
    }

    /// Set `i` in words: "the line's parameters" or "route A's parameters"
    /// ("routes A, B's").
    pub fn words(&self, i: usize) -> String {
        let what = match (self.sets.get(i), self.sets.first()) {
            (Some((p, _)), Some((line, _))) if i > 0 && p.library != line.library => {
                if p.differs_from(line) {
                    "parameters and library set"
                } else {
                    "library set"
                }
            }
            _ => "parameters",
        };
        match self.sets.get(i) {
            None => String::new(),
            Some(_) if i == 0 => "the line's parameters".to_owned(),
            Some((_, routes)) if routes.len() == 1 => format!("route {}'s {what}", routes[0]),
            Some((_, routes)) => format!("routes {}'s {what}", routes.join(", ")),
        }
    }

    /// The sets of `line` and of each of its sections. Trivial (one set,
    /// every section on it) when no route carries a set differing from the
    /// line's.
    ///
    /// Expected cost: none when no route carries a set; else the line's
    /// structure routes once ([`Line::structure_routes`]) and one pass over
    /// the sections, their jumpers and spacers.
    pub fn of(line: &Line) -> Self {
        let NumberedSets { sets, of_route } = NumberedSets::of(line);
        if sets.len() == 1 {
            return Self {
                sets,
                of_section: vec![vec![0]; line.sections.len()],
                governing_set: vec![0; line.sections.len()],
                own: vec![vec![0]; line.sections.len()],
            };
        }
        let routes = line.section_parameter_routes();
        let mut of_section: Vec<BTreeSet<usize>> =
            routes.iter().map(|rs| own_sets_of(rs, &of_route)).collect();
        // The sections solved together with each other: a neighbour of
        // another set solved under both sets (one step, not chained).
        let own_sets = of_section.clone();
        let flexible = sets.iter().any(|(p, _)| {
            p.solver.structures.level() != crate::solve::flexible::CalculationLevel::Rigid
        });
        for (a, b) in solved_together(line, flexible) {
            if own_sets[a] != own_sets[b] {
                let (sa, sb) = (own_sets[a].clone(), own_sets[b].clone());
                of_section[a].extend(sb);
                of_section[b].extend(sa);
            }
        }
        Self {
            sets,
            governing_set: own_sets
                .iter()
                .map(|s| s.first().copied().unwrap_or(0))
                .collect(),
            own: own_sets
                .iter()
                .map(|s| s.iter().copied().collect())
                .collect(),
            of_section: of_section
                .into_iter()
                .map(|s| s.into_iter().collect())
                .collect(),
        }
    }
}

/// The distinct sets of a line, numbered ([`ParameterSets::sets`]).
#[derive(Debug)]
pub(crate) struct NumberedSets {
    sets: Vec<(Parameters, Vec<String>)>,
    /// Each route's set.
    of_route: BTreeMap<String, usize>,
}

impl NumberedSets {
    fn of(line: &Line) -> Self {
        let own = line.parameters();
        let mut sets: Vec<(Parameters, Vec<String>)> = vec![(own.clone(), Vec::new())];
        let mut of_route = BTreeMap::new();
        for r in &line.routes {
            let mut p = r.parameters.clone().unwrap_or_else(|| own.clone());
            p.library = line.route_libraries.of_route(&r.id);
            let i = match sets.iter().position(|(q, _)| *q == p) {
                Some(i) => i,
                None => {
                    sets.push((p, Vec::new()));
                    sets.len() - 1
                }
            };
            sets[i].1.push(r.id.clone());
            of_route.insert(r.id.clone(), i);
        }
        Self { sets, of_route }
    }
}

/// The sets of a section's own routes `routes` (never empty: the line's).
fn own_sets_of(routes: &[String], of_route: &BTreeMap<String, usize>) -> BTreeSet<usize> {
    let s: BTreeSet<usize> = (routes.iter())
        .filter_map(|r| of_route.get(r).copied())
        .collect();
    if s.is_empty() { BTreeSet::from([0]) } else { s }
}

/// What finding a section's own set, and the line under it, reads of a line
/// whose routes carry parameters: made once per scope of lookups
/// ([`crate::lookups::indexed`]).
#[derive(Debug)]
pub(crate) struct AloneSets {
    numbered: NumberedSets,
    routes: BTreeMap<String, Vec<String>>,
    index: crate::index::LineIndex,
    /// The last section asked for (its id and points) and its line: a
    /// search solves one section again and again.
    last: std::sync::Mutex<Option<LastAlone>>,
}

/// A section's id and points, and the line it is solved on.
type LastAlone = (String, Vec<crate::SectionPoint>, std::sync::Arc<Line>);

impl AloneSets {
    pub(crate) fn of(line: &Line) -> Self {
        Self {
            numbered: NumberedSets::of(line),
            routes: line.structure_routes(),
            index: crate::index::LineIndex::of(line),
            last: std::sync::Mutex::default(),
        }
    }

    /// The line under `section`'s governing set (as
    /// [`ParameterSets::governing`]): the part of it that solving the
    /// section reads ([`crate::part::part_of`]), the whole of it where the
    /// part would not be exact (points the line's section does not have, no
    /// alignment of the part holding a span). None: the line as it is.
    pub(crate) fn line_for(
        &self,
        line: &Line,
        section: &crate::Section,
    ) -> Option<std::sync::Arc<Line>> {
        let routes = parameter_routes_of(section, &self.routes);
        let i = (own_sets_of(&routes, &self.numbered.of_route).first()).map_or(0, |&i| i);
        if i == 0 {
            return None;
        }
        let mut last = (self.last.lock()).unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((id, points, under)) = &*last
            && *id == section.id
            && *points == section.points
        {
            return Some(under.clone());
        }
        let p = &self.numbered.sets[i].0;
        let part = (self.index.section(line, &section.id))
            .filter(|s| s.points == section.points)
            .and_then(|s| {
                let ids = std::slice::from_ref(&s.id);
                let near = crate::part::SOLVE_NEAR;
                let part = crate::part::part_of(line, &self.index, &[], ids, &[], near);
                measured_in(line, &part, std::slice::from_ref(s)).then_some(part)
            });
        let under = std::sync::Arc::new(match part {
            Some(part) => part.with_parameters(p),
            None => line.with_parameters(p),
        });
        *last = Some((section.id.clone(), section.points.clone(), under.clone()));
        Some(under)
    }
}

/// Every section of `sections` with a span is measured on an alignment of
/// `part`, a part of `line` (else its direction would be the nearest of
/// every alignment, which the part may not hold).
fn measured_in(line: &Line, part: &Line, sections: &[crate::Section]) -> bool {
    if line.alignments.is_empty() {
        return true;
    }
    let views = part.views();
    let holding = crate::solve::holding_of(&views);
    let spans = |s: &crate::Section| {
        s.points
            .windows(2)
            .any(|w| w[0].structure != w[1].structure)
    };
    sections
        .iter()
        .all(|s| !spans(s) || crate::solve::measured_on(s, &holding).is_some())
}

/// The routes whose parameters `section` takes
/// ([`Line::section_parameter_routes`]), its structures' routes being `of`.
fn parameter_routes_of(
    section: &crate::Section,
    of: &BTreeMap<String, Vec<String>>,
) -> Vec<String> {
    let on: Vec<&Vec<String>> = section
        .points
        .iter()
        .filter_map(|p| of.get(&p.structure))
        .filter(|rs| !rs.is_empty())
        .collect();
    let Some(first) = on.first() else {
        return Vec::new();
    };
    let shared: Vec<String> = first
        .iter()
        .filter(|r| on.iter().all(|rs| rs.contains(r)))
        .cloned()
        .collect();
    if !shared.is_empty() {
        return shared;
    }
    let mut all: Vec<String> = on.into_iter().flatten().cloned().collect();
    all.sort();
    all.dedup();
    all
}

/// The pairs of sections (indices, `a < b`) solved together: sharing an
/// assembly, joined by a spacer or a jumper, and where a set solves at
/// calculation level 3 or 4 (`flexible`: the structures flexible) holding
/// the same structure.
fn solved_together(line: &Line, flexible: bool) -> BTreeSet<(usize, usize)> {
    let mut out = BTreeSet::new();
    let mut add = |a: usize, b: usize| {
        if a != b {
            out.insert((a.min(b), a.max(b)));
        }
    };
    for group in crate::solve::coupled_groups(line)
        .into_iter()
        .chain(crate::solve::spacer_groups(line))
    {
        for &a in &group {
            for &b in &group {
                add(a, b);
            }
        }
    }
    let index: BTreeMap<&str, usize> = line
        .sections
        .iter()
        .enumerate()
        .map(|(k, s)| (s.id.as_str(), k))
        .collect();
    // A jumper's ends: the sections holding them.
    let mut holding: std::collections::HashMap<&crate::SectionPoint, Vec<usize>> =
        std::collections::HashMap::new();
    for (k, s) in line.sections.iter().enumerate() {
        for p in &s.points {
            holding.entry(p).or_default().push(k);
        }
    }
    let at_point =
        |p: &crate::SectionPoint| -> Vec<usize> { holding.get(p).cloned().unwrap_or_default() };
    for j in &line.jumpers {
        let mut ends = Vec::new();
        for end in [&j.from, &j.to] {
            match end {
                crate::JumperEnd::Wire(at) => ends.extend(at_point(at)),
                crate::JumperEnd::Tap { tap } => ends.extend(
                    line.tap_section(tap, 0)
                        .and_then(|s| index.get(s.id.as_str()).copied()),
                ),
            }
        }
        for &a in &ends {
            for &b in &ends {
                add(a, b);
            }
        }
    }
    if flexible {
        let mut on: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (k, s) in line.sections.iter().enumerate() {
            for p in &s.points {
                on.entry(p.structure.as_str()).or_default().push(k);
            }
        }
        for ks in on.values() {
            for &a in ks {
                for &b in ks {
                    add(a, b);
                }
            }
        }
    }
    out
}

impl Line {
    /// The line's own parameters (its criteria; [`Parameters`]), with the
    /// library set its sections on no route of a set of its own take.
    pub fn parameters(&self) -> Parameters {
        Parameters {
            creep_stretch: self.creep_stretch.clone(),
            bimetallic: self.bimetallic,
            solver: self.solver,
            defaults: self.defaults,
            electrical: self.electrical,
            library: self.route_libraries.own,
        }
    }

    /// The parameters of route `id`: its own, else the line's — with the
    /// library set it takes ([`crate::route_libraries`]).
    pub fn route_parameters(&self, id: &str) -> Parameters {
        let mut p = self
            .routes
            .iter()
            .find(|r| r.id == id)
            .and_then(|r| r.parameters.clone())
            .unwrap_or_else(|| self.parameters());
        p.library = self.route_libraries.of_route(id);
        p
    }

    /// Some route carries parameters differing from the line's, or takes
    /// a library set of its own: its sections are solved under them
    /// ([`ParameterSets`]).
    pub fn has_route_parameters(&self) -> bool {
        let own = self.parameters();
        let libs = &self.route_libraries;
        self.routes.iter().any(|r| {
            r.parameters.as_ref().is_some_and(|p| p.differs_from(&own))
                || libs.of_route(&r.id) != own.library
        })
    }

    /// Some route carries a set of its own (equal to the line's or not):
    /// written as line file version 28.
    pub fn routes_carry_parameters(&self) -> bool {
        self.routes.iter().any(|r| r.parameters.is_some())
    }

    /// This line with `p` as its criteria and no route carrying a set of
    /// its own: what a section taking `p` is solved and checked on.
    ///
    /// C3's question 16: under a library set of a route (`p.library`), its
    /// sections and jumpers read their wires under the set's qualified ids
    /// ([`crate::route_libraries`]) and every route takes the set.
    pub fn with_parameters(&self, p: &Parameters) -> Line {
        let mut line = self.clone();
        line.set_parameters(p);
        for r in &mut line.routes {
            r.parameters = None;
        }
        if !self.route_libraries.is_empty() {
            let cables = self
                .route_libraries
                .set(p.library)
                .and_then(|s| s.entries.get("cables"))
                .cloned()
                .unwrap_or_default();
            // A set's qualified id (a line as its readers read it,
            // [`Line::reading_wires`], C3's question 24) read back first.
            let libs = &self.route_libraries;
            for s in &mut line.sections {
                let id = libs.model_wire(&s.cable);
                let to =
                    (cables.get(id).cloned()).or_else(|| (id != s.cable).then(|| id.to_owned()));
                if let Some(to) = to {
                    s.cable = to;
                }
            }
            for j in &mut line.jumpers {
                let id = libs.model_wire(&j.cable);
                let to =
                    (cables.get(id).cloned()).or_else(|| (id != j.cable).then(|| id.to_owned()));
                if let Some(to) = to {
                    j.cable = to;
                }
            }
            // Every route takes the set (the sets kept, their routes
            // emptied: the set's structure types and insulators still
            // read by a resolve on this line).
            line.route_libraries = std::sync::Arc::new(crate::route_libraries::RouteLibraries {
                sets: self
                    .route_libraries
                    .sets
                    .iter()
                    .map(|s| crate::route_libraries::RouteLibrary {
                        routes: Vec::new(),
                        entries: s.entries.clone(),
                        words: s.words.clone(),
                    })
                    .collect(),
                own: p.library,
                model_routes: Vec::new(),
                resolved: BTreeMap::new(),
            });
            // C3's question 26: the structures on routes of several
            // versions as this set resolves them.
            if let Some(own) = self.route_libraries.resolved.get(&p.library) {
                for s in &mut line.structures {
                    if let Some(v) = own.get(&s.id) {
                        *s = v.clone();
                    }
                }
            }
        }
        line
    }

    /// This line with set `i` of `sets` (its [`ParameterSets`]) preferred
    /// (C3's question 10, the envelope): every section whose own routes
    /// carry set `i` taken under it, every other section under its
    /// governing set as before. The line's criteria become set `i` and
    /// each route without a set of its own carries the line's, so that set
    /// `i` comes first ([`ParameterSets::of`]); nothing else changes.
    pub fn preferring(&self, sets: &ParameterSets, i: usize) -> Line {
        let own = self.parameters();
        let mut line = self.clone();
        if let Some((p, _)) = sets.sets.get(i) {
            // The routes keep the library sets they take (C3's question
            // 16): those taking the line's own name it.
            if !self.route_libraries.is_empty() {
                let libs = std::sync::Arc::make_mut(&mut line.route_libraries);
                for r in &self.routes {
                    let k = self.route_libraries.of_route(&r.id);
                    let named = libs.model_routes.contains(&r.id)
                        || libs.sets.iter().any(|s| s.routes.contains(&r.id));
                    if named {
                        continue;
                    }
                    match k.checked_sub(1).and_then(|x| libs.sets.get_mut(x)) {
                        Some(s) => s.routes.push(r.id.clone()),
                        None => libs.model_routes.push(r.id.clone()),
                    }
                }
                // C3's question 26: the structures on routes of several
                // versions drawn and loaded as set `i` resolves them (each
                // set's solve still takes its own, [`Line::with_parameters`]).
                if let Some(own) = self.route_libraries.resolved.get(&p.library) {
                    for s in &mut line.structures {
                        if let Some(v) = own.get(&s.id) {
                            *s = v.clone();
                        }
                    }
                }
            }
            line.set_parameters(p);
            for r in &mut line.routes {
                if r.parameters.is_none() {
                    r.parameters = Some(own.clone());
                }
            }
        }
        line
    }

    /// Sets the line's criteria to `p` (the routes' own sets kept), with the
    /// weather of the creep and load cases it names, from those
    /// [`Line::set_weather_cases`] gave the line for itself and its routes.
    pub fn set_parameters(&mut self, p: &Parameters) {
        if self.creep_stretch != p.creep_stretch {
            self.condition_cases.change_to(&p.creep_stretch);
            self.creep_stretch = p.creep_stretch.clone();
        }
        self.bimetallic = p.bimetallic;
        self.solver = p.solver;
        self.defaults = p.defaults;
        self.electrical = p.electrical;
        if self.route_libraries.own != p.library {
            std::sync::Arc::make_mut(&mut self.route_libraries).own = p.library;
        }
    }

    /// For each section, in order, the routes whose parameters it takes:
    /// those all its structures share (a structure on no route left out),
    /// else those of every structure (a section from one route into
    /// another); none for a section on no route.
    pub fn section_parameter_routes(&self) -> Vec<Vec<String>> {
        let of = self.structure_routes();
        self.sections
            .iter()
            .map(|s| parameter_routes_of(s, &of))
            .collect()
    }

    /// The line a section solved **by itself** is solved on: this line under
    /// the set of the section's own routes ([`ParameterSets::governing`]:
    /// what it is drawn with), or none where that is the line's own set.
    /// `section` need not be the line's (one being edited): its structures
    /// say its routes. Every single-section solve asks it first (since
    /// 2026-12-23; before, a stringing chart, a sagging to limits, a thermal
    /// limit or a clipping in of a route's section took the line's
    /// parameters).
    ///
    /// Expected cost: none when no route carries parameters; else a pass over
    /// the line (its index and its structures' routes), once within
    /// [`crate::lookups::indexed`], and the part of the line the section
    /// reads.
    pub fn for_section_alone(&self, section: &crate::Section) -> Option<std::sync::Arc<Line>> {
        if (!self.routes_carry_parameters() && self.route_libraries.is_empty())
            || !self.has_route_parameters()
        {
            return None;
        }
        crate::lookups::with(self, |l| l.alone(self).line_for(self, section))
            .unwrap_or_else(|| AloneSets::of(self).line_for(self, section))
    }

    /// The parameter sets of the line ([`ParameterSets::of`]).
    pub fn parameter_sets(&self) -> ParameterSets {
        ParameterSets::of(self)
    }
}

/// `per_set(line, f)` runs `f` once per parameter set the line's sections
/// take and gives each section the result of its governing set
/// ([`ParameterSets::governing`]): `f(line, identity)` itself when the sets
/// are trivial (bit for bit as before). `f` is given a line and, for each
/// of its sections in order, that section's index in `line`; it gives one
/// result per section of the line it is given, in order.
///
/// Each set is solved only on **its part of the line** ([`SetPart`], C3's
/// question 11, decided 2026-12-10): the sections it governs, those
/// solved together with them, and what solving those reads
/// ([`crate::part::part_of`]) — each governed section's result the one the
/// whole line under that set gives, bit for bit (tested); where the part
/// would not be exact ([`SetPart::of`]) or is the whole line, the whole
/// line under the set.
///
/// Expected cost: per set governing a section, the solve of its part (a
/// line of many sets costs about one whole solve, plus the sections at the
/// sets' borders once per set), and once the line's index and sets (a pass
/// over the line).
pub fn per_set<T>(line: &Line, f: impl Fn(&Line, &[usize]) -> Vec<T>) -> Vec<T> {
    let whole: Vec<usize> = (0..line.sections.len()).collect();
    if !line.has_route_parameters() {
        return f(line, &whole);
    }
    let sets = line.parameter_sets();
    if sets.is_trivial() {
        return f(line, &whole);
    }
    let parts = SetParts::new(line, &sets);
    let mut out: Vec<Option<T>> = (0..line.sections.len()).map(|_| None).collect();
    for (i, (p, _)) in sets.sets.iter().enumerate() {
        if !(0..line.sections.len()).any(|k| sets.governing(k) == i) {
            continue;
        }
        let (results, at) = match parts.part(i) {
            Some(part) => (
                f(&part.line.with_parameters(p), &part.to_whole),
                part.to_whole,
            ),
            None => (f(&line.with_parameters(p), &whole), whole.clone()),
        };
        for (r, &k) in results.into_iter().zip(&at) {
            if k < out.len() && sets.governing(k) == i {
                out[k] = Some(r);
            }
        }
    }
    out.into_iter()
        .map(|r| r.expect("every section has a governing set"))
        .collect()
}

/// The part of a line a parameter set is solved on (C3's question 11):
/// the line's part ([`crate::part::part_of`]) holding what the set's
/// **exact** sections ([`SetPart::exact`]) read when solved.
#[derive(Debug, Clone)]
pub struct SetPart {
    /// The part (its own parameters still the line's: solved with
    /// [`Line::with_parameters`]).
    pub line: Line,
    /// For each of the part's sections, in order, its index in the line.
    pub to_whole: Vec<usize>,
    /// The sections (indices in the line) whose result in the part is the
    /// whole line's under the set: those the set governs, the sections at
    /// the ends of the jumpers it gives (a jumper takes the set of the
    /// section at its first end), and every section solved together with
    /// them — a shared assembly, a spacer, a jumper pulling on its clamps.
    pub exact: BTreeSet<usize>,
}

/// The parts of a line's sets, made from one index of the line.
pub struct SetParts<'a> {
    line: &'a Line,
    sets: &'a ParameterSets,
    index: crate::index::LineIndex,
    /// Sections sharing an assembly or joined by spacers (indices).
    groups: Vec<Vec<usize>>,
    /// Per jumper, the sections at its ends.
    ends: Vec<Vec<usize>>,
    /// Per jumper, the section its result is taken from (that at its
    /// first end, as the live solve takes it).
    first: Vec<Option<usize>>,
}

impl<'a> SetParts<'a> {
    /// The parts of `line`'s sets `sets` (its index and groups made once).
    pub fn new(line: &'a Line, sets: &'a ParameterSets) -> Self {
        let groups: Vec<Vec<usize>> = crate::solve::coupled_groups(line)
            .into_iter()
            .chain(crate::solve::spacer_groups(line))
            .collect();
        let mut holding: std::collections::HashMap<&crate::SectionPoint, Vec<usize>> =
            std::collections::HashMap::new();
        for (k, s) in line.sections.iter().enumerate() {
            for p in &s.points {
                let at = holding.entry(p).or_default();
                if at.last() != Some(&k) {
                    at.push(k);
                }
            }
        }
        let index = crate::index::LineIndex::of(line);
        let tap = |t: &crate::Tap| -> Option<usize> {
            index
                .tap_section(line, t, 0)
                .and_then(|s| index.position(crate::index::Of::Section, &s.id))
        };
        let mut ends = Vec::with_capacity(line.jumpers.len());
        let mut first = Vec::with_capacity(line.jumpers.len());
        for j in &line.jumpers {
            let mut at = Vec::new();
            for end in [&j.from, &j.to] {
                match end {
                    crate::JumperEnd::Wire(p) => {
                        at.extend(holding.get(p).into_iter().flatten().copied())
                    }
                    crate::JumperEnd::Tap { tap: t } => at.extend(tap(t)),
                }
            }
            first.push(match &j.from {
                crate::JumperEnd::Wire(p) => holding.get(p).and_then(|v| v.first().copied()),
                crate::JumperEnd::Tap { tap: t } => tap(t),
            });
            ends.push(at);
        }
        Self {
            line,
            sets,
            index,
            groups,
            ends,
            first,
        }
    }

    /// Set `i`'s part ([`SetPart::of`]); none: the whole line.
    pub fn part(&self, i: usize) -> Option<SetPart> {
        SetPart::of(self, i)
    }
}

impl SetPart {
    /// The part set `i` of `parts` is solved on; none where it must be the
    /// whole line: its exact sections are every section, or a section of
    /// the part has no alignment of the part holding a span of it (its
    /// direction would then be the nearest of every alignment, which the
    /// part may not hold).
    ///
    /// The exact sections are closed under what couples sections in a
    /// solve under set `i`'s calculation options: a shared assembly, a
    /// spacer, a jumper whose own pull is put on its clamps (the jumper
    /// pull option; a tapped jumper with the full loop; a jumper with a cut
    /// length, which may be taut); and where a jumper may be taut anywhere
    /// in the line, every section the jumpers' passes may move once they
    /// touch one (their passes and their relaxation are the line's, not
    /// each jumper's).
    pub fn of(parts: &SetParts<'_>, i: usize) -> Option<Self> {
        let exact = Self::exact_of(parts, i)?;
        Self::from_exact(parts.line, &parts.index, exact)
    }

    /// The exact sections of set `i` of `parts` ([`SetPart::of`]); none:
    /// every section (or no such set).
    pub fn exact_of(parts: &SetParts<'_>, i: usize) -> Option<BTreeSet<usize>> {
        let line = parts.line;
        let sets = parts.sets;
        let n = line.sections.len();
        let p = &sets.sets.get(i)?.0;
        // Which jumpers pull on their clamps under this set.
        let taut = |j: &crate::Jumper| j.length.is_some() && !j.rigid;
        let pulls = |j: &crate::Jumper| {
            p.solver.jumper_loads == crate::JumperLoads::Pull
                || (p.solver.taps == crate::TapLoads::Loop && j.on_tap())
                || taut(j)
        };
        // Sections solved together: a union-find over them.
        let mut parent: Vec<usize> = (0..n).collect();
        fn find(parent: &mut [usize], mut k: usize) -> usize {
            while parent[k] != k {
                parent[k] = parent[parent[k]];
                k = parent[k];
            }
            k
        }
        fn join(parent: &mut [usize], a: usize, b: usize) {
            let (ra, rb) = (find(parent, a), find(parent, b));
            if ra != rb {
                parent[ra.max(rb)] = ra.min(rb);
            }
        }
        for g in &parts.groups {
            for w in g.windows(2) {
                join(&mut parent, w[0], w[1]);
            }
        }
        let mut pulling: Vec<usize> = Vec::new();
        for (j, at) in line.jumpers.iter().zip(&parts.ends) {
            if pulls(j) {
                for w in at.windows(2) {
                    join(&mut parent, w[0], w[1]);
                }
                pulling.extend(at.iter().copied());
            }
        }
        // The start: the governed sections, and the ends of the jumpers
        // taken from this set.
        let mut start: Vec<usize> = (0..n).filter(|&k| sets.governing(k) == i).collect();
        for (at, first) in parts.ends.iter().zip(&parts.first) {
            if first.is_some_and(|k| sets.governing(k) == i) {
                start.extend(at.iter().copied());
            }
        }
        let mut roots: BTreeSet<usize> = start.iter().map(|&k| find(&mut parent, k)).collect();
        // A jumper that may be taut anywhere: the passes are the line's.
        if line.jumpers.iter().any(taut) {
            let pulled: BTreeSet<usize> = pulling.iter().map(|&k| find(&mut parent, k)).collect();
            if roots.iter().any(|r| pulled.contains(r)) {
                roots.extend(pulled);
            }
        }
        let exact: BTreeSet<usize> = (0..n)
            .filter(|&k| roots.contains(&find(&mut parent, k)))
            .collect();
        if exact.len() == n {
            return None;
        }
        Some(exact)
    }

    /// The part of `line` (indexed by `index`) holding what the sections
    /// `exact` read when solved ([`SetPart::of`]); none: the whole line.
    pub fn from_exact(
        line: &Line,
        index: &crate::index::LineIndex,
        exact: BTreeSet<usize>,
    ) -> Option<Self> {
        let n = line.sections.len();
        if exact.len() == n {
            return None;
        }
        let ids: Vec<String> = exact
            .iter()
            .filter_map(|&k| line.sections.get(k).map(|s| s.id.clone()))
            .collect();
        let part = crate::part::part_of(line, index, &[], &ids, &[], crate::part::SOLVE_NEAR);
        if part.sections.len() == n {
            return None;
        }
        // Every section of the part measured on an alignment of the part.
        if !measured_in(line, &part, &part.sections) {
            return None;
        }
        let to_whole: Vec<usize> = part
            .sections
            .iter()
            .filter_map(|s| index.position(crate::index::Of::Section, &s.id))
            .collect();
        if to_whole.len() != part.sections.len() {
            return None;
        }
        Some(Self {
            line: part,
            to_whole,
            exact,
        })
    }
}

/// The parameter sets of a line and each set's exact sections kept
/// between edits (C3's question 19, decided 2026-12-10): found again only
/// when something they are made of changed — the line's own parameters
/// (its calculation options among them), a route (its own set among it),
/// a structure's routes or the wires of its assemblies (where a structure
/// names no route: where it and the alignments are), a section's points,
/// a jumper or a spacer ([`Kept::key_of`]: a fingerprint of exactly
/// those). The parts themselves are taken again from the line each time
/// ([`SetPart::from_exact`]: what they read depends on where the
/// structures are). The same sets and parts as found again, bit for bit
/// (tested).
#[derive(Debug, Clone, Default)]
pub struct Kept {
    key: Option<u64>,
    sets: Option<ParameterSets>,
    /// Per set: its exact sections (none: every section, or not a set
    /// governing a section).
    exact: Vec<Option<BTreeSet<usize>>>,
}

/// A `fmt::Write` feeding a hasher (the fingerprint without copies).
struct HashWrite<'a>(&'a mut std::collections::hash_map::DefaultHasher);

impl std::fmt::Write for HashWrite<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        use std::hash::Hasher;
        self.0.write(s.as_bytes());
        Ok(())
    }
}

impl Kept {
    /// The fingerprint of what `line`'s sets and their exact sections are
    /// made of ([`Kept`]).
    pub fn key_of(line: &Line) -> u64 {
        use std::fmt::Write;
        use std::hash::Hasher;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let mut w = HashWrite(&mut h);
        // C3's question 16: the routes' library sets too.
        let _ = write!(
            w,
            "{:?}|{:?}|{:?}|",
            line.parameters(),
            line.routes,
            line.route_libraries
        );
        let unrouted = line.structures.iter().any(|s| s.routes.is_empty());
        for s in &line.structures {
            let _ = write!(w, "{}|{:?}|", s.id, s.routes);
            for x in &s.wires {
                let c = s.component(&x.label);
                let sets: Vec<Option<u32>> = c.wires.iter().map(|&i| s.wires[i].set).collect();
                let _ = write!(w, "{}:{:?}:{:?};", x.label, x.set, sets);
            }
            if unrouted {
                let _ = write!(w, "{:?}", s.position);
            }
        }
        if unrouted {
            let _ = write!(
                w,
                "{:?}|{:?}|{:?}",
                line.alignments, line.alignment_points, line.alignment
            );
        }
        for s in &line.sections {
            let _ = write!(w, "{}|{:?}|", s.id, s.points);
        }
        let _ = write!(w, "{:?}|{:?}", line.jumpers, line.spacers);
        h.finish()
    }

    /// The sets of `line` and, per set, its part ([`SetPart`]; none: the
    /// whole line) — the sets and exact sections kept when `line` has the
    /// same fingerprint as when they were found, else found again and
    /// kept. Parts only when the sets are not trivial.
    pub fn sets_and_parts(&mut self, line: &Line) -> (ParameterSets, Vec<Option<SetPart>>) {
        let key = Self::key_of(line);
        let fresh = self.key != Some(key) || self.sets.is_none();
        if fresh {
            let sets = line.parameter_sets();
            let mut exact = Vec::new();
            if !sets.is_trivial() {
                let parts = SetParts::new(line, &sets);
                for i in 0..sets.sets.len() {
                    let governs = (0..line.sections.len()).any(|k| sets.governing(k) == i);
                    exact.push(if governs {
                        SetPart::exact_of(&parts, i)
                    } else {
                        None
                    });
                }
            }
            self.key = Some(key);
            self.sets = Some(sets);
            self.exact = exact;
        }
        let sets = self.sets.clone().expect("set above");
        if sets.is_trivial() {
            return (sets, Vec::new());
        }
        let index = crate::index::LineIndex::of(line);
        let parts = self
            .exact
            .iter()
            .map(|e| {
                e.as_ref()
                    .and_then(|e| SetPart::from_exact(line, &index, e.clone()))
            })
            .collect();
        (sets, parts)
    }
}

#[cfg(test)]
mod tests;
