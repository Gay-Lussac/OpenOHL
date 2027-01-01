// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The loads on shared towers (ADR-0013, phase 10; decided 2026-11-16:
//! "shared towers checked under each line's cases, the worst kept").
//!
//! A tower carrying wires of several lines is, on a network, one
//! structure in each line's model — **twins**: of the same type, within
//! [`crate::reach::TWIN_TOLERANCE`] in plan (the network's import lists
//! them so). Each line's sections hang on its own twin's points. For a
//! structure of the working set with twins:
//!
//! - **under each line's load cases** (its own library's, else the
//!   shipped defaults): every line's sections on the tower solved in that
//!   case — each with its own line's settings and wires, what solving them
//!   alone reads (`Session::drawing_part`) — and the loads at its twin's
//!   points taken;
//! - **one tower's loads**: at a point holding one line's sections, that
//!   line's load there; at a point holding none, the case's line's own
//!   twin's (its strings only); at a point holding several lines'
//!   sections, their loads added (each line's strings there counted
//!   again: more load, conservative, said); the wind on the body once,
//!   the case's line's;
//! - **the worst kept**: per point and component the largest factored
//!   load by size, with the line and case giving it.
//!
//! A line whose sections there are on routes of different parameters gives
//! its loads under each of their sets
//! ([`ohl_loads::parameter_sets::load_variants`]): each its own case here,
//! named with the set (2026-12-24; before, the first route's set alone); and,
//! where several such sections hang there, each under a set of its own
//! ([`ohl_loads::each_set`], 2026-12-25).
//!
//! Each line's own structure groups decide which of its cases its twin
//! takes; the other lines' sections are solved in every case the twin
//! takes (their own groups set aside: the tower is the case's line's).
//! Solved rigid (calculation level 2): a line set to level 3 or 4 has
//! its own loads there larger where the structures' flexibility adds —
//! NOT ON THE SAFE SIDE, said with the tower.
//!
//! **Each line's own version of the type** (2026-12-26): twins are found by the
//! type's name, and a line, or a route, pinned to a release of its own may hold
//! another version under it. The tower is then checked as each line has it under
//! the same loads, the larger usage kept and named; a version without a usage is
//! said NOT ON THE SAFE SIDE, and one that is not read here (another line's, in
//! an offline working set) NOT ALL CHECKED. Twins whose points stand otherwise
//! ([`SAME_POINT`]) cannot be one tower: said.

use std::collections::BTreeMap;

use ohl_core::grid::Bounds;
use ohl_line::Line;
use ohl_line::solve::flexible::CalculationLevel;
use ohl_loads::capacity::StructureUsage;
use ohl_loads::route_types::{Other, keep_larger};
use ohl_loads::{AttachmentLoad, CaseLoads};
use serde::{Deserialize, Serialize};

use crate::reach::TWIN_TOLERANCE;
use crate::{Neighbour, NeighbourKind, Neighbourhood, PulledIn, Reach, WorkingSet};

/// A point's load in one case, the lines' added.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PointLoad {
    /// The point's label (empty: the wind on the body).
    pub point: String,
    /// The lines whose sections hang there (none: strings only).
    pub lines: Vec<String>,
    /// The sections hanging there (each line's).
    pub sections: Vec<String>,
    /// Unfactored, in the line's axes (x east, y north, z up), N.
    pub force: [f64; 3],
    /// Unfactored, in the structure's axes (transverse, longitudinal,
    /// vertical), N.
    pub local: [f64; 3],
    /// Factored, N.
    pub factored: [f64; 3],
}

/// One load case of one line on the tower.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaseOnTower {
    /// The line whose case it is.
    pub line: String,
    /// The case.
    pub case: String,
    /// Its loads per point.
    pub points: Vec<PointLoad>,
}

/// The worst of a point over every line's cases.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Worst {
    /// The point's label.
    pub point: String,
    /// Per component (transverse, longitudinal, vertical) the largest
    /// factored load by size, N.
    pub factored: [f64; 3],
    /// Per component, the line and case giving it.
    pub governing: [(String, String); 3],
}

/// A tower of the working set and its loads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TowerLoads {
    /// The working set's structure.
    pub structure: String,
    /// Its twins in other lines.
    pub twins: Vec<Neighbour>,
    /// Every line's cases on it.
    pub cases: Vec<CaseOnTower>,
    /// The worst per point.
    pub worst: Vec<Worst>,
    /// What it assumed (NOT ON THE SAFE SIDE where it is not).
    pub notes: Vec<String>,
    /// Per case of [`TowerLoads::cases`] (the same order), every line's
    /// loads on it as one load case of the working set's structure: what
    /// its usage check takes ([`tower_usage`], 2026-11-25).
    #[serde(skip)]
    pub combined: Vec<CombinedCase>,
    /// Its usage on the combined loads (none: not checked here — the
    /// neighbourhood left it to its caller, or it could not be checked,
    /// said in the result's NOT ALL CHECKED).
    #[serde(skip)]
    pub usage: Option<TowerUsage>,
}

/// One line's load case on a shared tower with every line's loads on it,
/// as a load case of the working set's structure (2026-11-25): what the
/// usage check takes, the same check as the line's own loads
/// ([`ohl_loads::capacity`]).
///
/// - **The loads**: at each point those [`one_tower`] adds — the loads of
///   every line whose sections hang there, else the case's line's own
///   (its strings only); the wind on the body the case's line's — each
///   moved onto the working set's structure (its id), nothing else
///   changed (the same type: the same points).
/// - **A broken wire in every span**: each line's sections are solved
///   with it (the case taken whole), each break its own load: every
///   combination of one break per line is a variant of its own (the
///   finite-element and pole checks take each, the worst kept; the
///   allowable loads the envelope, the lines' envelopes added: larger by
///   size than any combination's). More than [`MAX_COMBINATIONS`]: the
///   first of them, NOT ALL CHECKED (said).
/// - **Missing wires** of any line at its twin: the check incomplete
///   (never a pass).
#[derive(Debug, Clone, PartialEq)]
pub struct CombinedCase {
    /// The line whose case it is.
    pub line: String,
    /// The case.
    pub case: String,
    /// The tower's loads in it, every line's.
    pub loads: CaseLoads,
    /// The case's weather (the line's own).
    pub weather: Option<ohl_weather::WeatherCase>,
    /// What this case's usage could not take: each makes it NOT ALL
    /// CHECKED.
    pub not_all_checked: Vec<String>,
}

/// Every combination of one break per line, at most (2026-11-25): each a
/// finite-element solve of the tower per case.
pub const MAX_COMBINATIONS: usize = 256;

/// Every combination of the lines' parameter sets on a tower, at most, per
/// case.
pub const MAX_SETS: usize = ohl_loads::each_set::MAX_STATES;

/// What the usage check of a line's structures reads: its structure types
/// (their capacity, models and poles) and the members' cross-section
/// library, with the folder they were written to (removed when dropped:
/// the models are read from it).
#[derive(Debug, Default)]
pub struct StructureChecks {
    /// The structure types.
    pub types: ohl_structures::StructureLibrary,
    /// The cross-section library.
    pub sections: ohl_sections::SectionLibrary,
    /// The folder holding their files (none: kept elsewhere).
    pub folder: Option<std::path::PathBuf>,
}

impl Drop for StructureChecks {
    fn drop(&mut self) {
        if let Some(f) = &self.folder {
            let _ = std::fs::remove_dir_all(f);
        }
    }
}

/// A shared tower's usage on the combined loads ([`tower_usage`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TowerUsage {
    /// Per case of [`TowerLoads::combined`] (the same order): the line, the
    /// case and the structure's usage in it.
    pub cases: Vec<(String, String, ohl_loads::capacity::StructureUsage)>,
    /// What it could not check: each makes it NOT ALL CHECKED.
    pub not_all_checked: Vec<String>,
}

impl TowerUsage {
    /// The governing case: the one using most of the structure's capacity
    /// (none: nothing checked).
    pub fn governing(&self) -> Option<&(String, String, ohl_loads::capacity::StructureUsage)> {
        self.cases
            .iter()
            .filter(|c| c.2.governing().is_some())
            .max_by(|a, b| {
                let u = |c: &(String, String, ohl_loads::capacity::StructureUsage)| {
                    c.2.governing().map_or(f64::NEG_INFINITY, |g| g.usage)
                };
                ohl_structures_fe::check::usage_order(u(a), u(b))
            })
    }
}

/// The loads on a working set's structures, shared towers with every
/// line's sections.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct LoadsResult {
    /// Per structure.
    pub towers: Vec<TowerLoads>,
    /// What it pulled in.
    pub pulled: PulledIn,
    /// What it could not do: each makes it *not all checked*.
    pub not_all_checked: Vec<String>,
}

impl LoadsResult {
    /// The reach.
    pub fn reach(&self) -> Reach {
        Reach::Towers {
            tolerance: TWIN_TOLERANCE,
        }
    }
}

/// A line's part at its twin of a tower: the line, the twin, the part and the
/// line's wire library.
type TwinPart = (String, String, Line, std::sync::Arc<ohl_cables::Library>);

/// One line's loads in a case, or why the case failed.
type CaseResult = Result<CaseLoads, String>;

/// A line's loads in a case under the parameter sets (in words; none: its
/// sections under their own routes').
type UnderSet = (String, CaseResult);

/// A line's loads at its twin in line x's cases.
struct OfLine {
    /// The line and its twin.
    model: String,
    twin: String,
    /// Per case: every section under its own routes' set, under each other
    /// one at a time (as many as `solved` in all), then each section under a
    /// set of its own.
    cases: Vec<Vec<UnderSet>>,
    solved: usize,
    /// Per case, how many there are, where not all are in `cases`.
    more: Vec<Option<usize>>,
}

impl OfLine {
    /// Line `x`'s cases `cases` on the twin `twin` of line `model`, solved
    /// under each of `under` (the first its own), and every combination of
    /// its sections' sets from these ([`ohl_loads::each_set`]); with what
    /// is not taken.
    fn of(
        model: &str,
        twin: &str,
        x: &str,
        cases: &[ohl_loads::LoadCase],
        under: &[(String, Line)],
        solve: impl Fn(&Line) -> Vec<CaseResult>,
    ) -> (Self, Vec<String>) {
        let runs: Vec<Vec<CaseResult>> = under
            .iter()
            .map(|(_, part)| {
                let mut part = std::borrow::Cow::Borrowed(part);
                if model != x {
                    // The tower is line x's: its cases taken whole.
                    part.to_mut().structure_groups.clear();
                }
                solve(&part)
            })
            .collect();
        let at = std::collections::BTreeSet::from([twin.to_owned()]);
        let others: Vec<ohl_loads::each_set::Run> = (under.iter().zip(&runs).skip(1))
            .map(|((words, _), run)| ohl_loads::each_set::Run {
                words,
                at: &at,
                loads: run.iter().flatten().collect(),
            })
            .collect();
        let own: Vec<&CaseLoads> = runs[0].iter().flatten().collect();
        let states = ohl_loads::each_set::states(&under[0].1, &own, &others);
        let words = |w: &str| match (w, model == x) {
            ("", _) => String::new(),
            (w, true) => w.to_owned(),
            (w, false) => format!("line {model}'s {w}"),
        };
        let (mut out, mut said) = (Vec::new(), Vec::new());
        let mut runs: Vec<_> = runs.into_iter().map(Vec::into_iter).collect();
        for case in cases {
            let mut here: Vec<UnderSet> = (under.iter().zip(&mut runs))
                .map(|((w, _), run)| {
                    let none = || Err("not solved".to_owned());
                    (words(w), run.next().unwrap_or_else(none))
                })
                .collect();
            here.extend(
                (states.at(&case.name, twin)).map(|(w, loads)| (words(w), Ok(loads.clone()))),
            );
            out.push(here);
            // (How many there are is said with the other lines' below.)
            if states.more(&case.name, twin).is_none() {
                said.extend(
                    (states.left_out(&case.name, twin).into_iter())
                        .map(|n| format!("structure {twin}, line {x}'s case {}: {n}", case.name)),
                );
            }
        }
        let line = Self {
            model: model.to_owned(),
            twin: twin.to_owned(),
            cases: out,
            solved: under.len(),
            more: (cases.iter()).map(|c| states.more(&c.name, twin)).collect(),
        };
        (line, said)
    }
}

/// The tower's loads in one case of line `own`: `twins` gives, per line,
/// (model, its twin's id, its loads in that case). See the module's notes.
/// `None`: the case's line's twin takes no such case.
pub fn one_tower(
    own: &str,
    twins: &[(String, String, &CaseLoads)],
    notes: &mut Vec<String>,
) -> Option<Vec<PointLoad>> {
    let at = |s: &str, l: &CaseLoads| -> Vec<AttachmentLoad> {
        l.loads
            .iter()
            .filter(|a| a.structure == s)
            .cloned()
            .collect()
    };
    let (_, own_id, own_loads) = twins.iter().find(|t| t.0 == own)?;
    let own_at = at(own_id, own_loads);
    if own_at.is_empty() {
        return None;
    }
    // Per point: the loads of each line holding sections there.
    let mut points: BTreeMap<String, Vec<(String, AttachmentLoad)>> = BTreeMap::new();
    for (m, s, l) in twins {
        for a in at(s, l) {
            if !a.sections.is_empty() {
                points
                    .entry(a.point.clone())
                    .or_default()
                    .push((m.clone(), a));
            }
        }
    }
    let mut out = Vec::new();
    let mut labels: Vec<String> = own_at.iter().map(|a| a.point.clone()).collect();
    labels.extend(points.keys().cloned());
    labels.sort();
    labels.dedup();
    for label in labels {
        let (lines, loads): (Vec<String>, Vec<AttachmentLoad>) = match points.get(&label) {
            Some(held) if label.is_empty() => {
                // The body's wind: the case's line's own.
                let _ = held;
                (
                    Vec::new(),
                    own_at
                        .iter()
                        .filter(|a| a.point.is_empty())
                        .cloned()
                        .collect(),
                )
            }
            Some(held) => held.iter().cloned().unzip(),
            None => (
                Vec::new(),
                own_at
                    .iter()
                    .filter(|a| a.point == label)
                    .cloned()
                    .collect(),
            ),
        };
        if loads.is_empty() {
            continue;
        }
        let mut lines = lines;
        lines.sort();
        lines.dedup();
        if lines.len() > 1 {
            notes.push(format!(
                "point {label}: sections of {} lines added, each line's strings there counted \
                 again (more load: conservative)",
                lines.len()
            ));
        }
        let mut sections: Vec<String> = loads.iter().flat_map(|a| a.sections.clone()).collect();
        sections.sort();
        sections.dedup();
        let mut local = [0.0; 3];
        let mut factored = [0.0; 3];
        let mut force = [0.0; 3];
        for a in &loads {
            for k in 0..3 {
                local[k] += a.local[k];
                factored[k] += a.factored[k];
                force[k] += a.force[k];
            }
        }
        out.push(PointLoad {
            point: label,
            lines,
            sections,
            force,
            local,
            factored,
        });
    }
    Some(out)
}

/// The loads of `lines` ((line, its loads at its twin)) at the tower as
/// [`one_tower`] adds them, moved onto structure `own_id`: at a point
/// holding sections, the loads with sections of every line there; else
/// (and the body's wind) the case's line `x`'s own.
fn select(own_id: &str, x: &str, lines: &[(String, Vec<AttachmentLoad>)]) -> Vec<AttachmentLoad> {
    let held: std::collections::BTreeSet<&str> = lines
        .iter()
        .flat_map(|(_, l)| l.iter())
        .filter(|a| !a.point.is_empty() && !a.sections.is_empty())
        .map(|a| a.point.as_str())
        .collect();
    let mut out = Vec::new();
    for (m, loads) in lines {
        for a in loads {
            let take = if a.point.is_empty() || !held.contains(a.point.as_str()) {
                m == x
            } else {
                !a.sections.is_empty()
            };
            if take {
                let mut a = a.clone();
                a.structure = own_id.to_owned();
                out.push(a);
            }
        }
    }
    out
}

/// Line `x`'s case `case` on the tower with every line's loads `twins`
/// ((model, its twin, its loads in that case)), as one load case of
/// structure `own_id` ([`CombinedCase`]); none: `x` not among them.
pub fn combine(
    own_id: &str,
    x: &str,
    twins: &[(String, String, &CaseLoads)],
    case: &ohl_loads::LoadCase,
    weather: Option<ohl_weather::WeatherCase>,
) -> Option<CombinedCase> {
    let at = |t: &str, loads: &[AttachmentLoad]| -> Vec<AttachmentLoad> {
        loads.iter().filter(|a| a.structure == t).cloned().collect()
    };
    let own = twins.iter().find(|t| t.0 == x)?;
    // Per line: its envelope at its twin, and each break's.
    let mut envelope: Vec<(String, Vec<AttachmentLoad>)> = Vec::new();
    let mut breaks: Vec<Vec<(Option<usize>, Vec<AttachmentLoad>)>> = Vec::new();
    let mut missing = Vec::new();
    for (m, t, l) in twins {
        envelope.push((m.clone(), at(t, &l.loads)));
        breaks.push(if l.broken_each.is_empty() {
            vec![(None, at(t, &l.loads))]
        } else {
            l.broken_each
                .iter()
                .map(|b| (Some(b.span), at(t, &b.loads)))
                .collect()
        });
        for w in l.missing.iter().filter(|w| w.structure == *t) {
            let mut w = w.clone();
            w.structure = own_id.to_owned();
            missing.push(w);
        }
    }
    let loads = select(own_id, x, &envelope);
    let mut not_all_checked = Vec::new();
    let mut broken_each = Vec::new();
    if twins.iter().any(|(_, _, l)| !l.broken_each.is_empty()) {
        let count = breaks
            .iter()
            .map(Vec::len)
            .fold(1usize, usize::saturating_mul);
        if count > MAX_COMBINATIONS {
            not_all_checked.push(format!(
                "structure {own_id}, line {x}'s case {}: the broken wires of the {} lines on it \
                 make {count} combinations of one break per line; the finite-element, pole \
                 and allowable-loads checks take the first {MAX_COMBINATIONS} — a member force \
                 combines the load's components, so a combination left out can load a member \
                 more, or pull a point up more; the allowable loads take the lines' envelopes \
                 added too, which hold every other load of every combination",
                case.name,
                twins.len()
            ));
        }
        let x_at = twins.iter().position(|t| t.0 == x).unwrap_or(0);
        // Every combination, the last line's break changing fastest.
        let mut index = vec![0usize; breaks.len()];
        for _ in 0..count.min(MAX_COMBINATIONS) {
            let v: Vec<(String, Vec<AttachmentLoad>)> = twins
                .iter()
                .zip(breaks.iter().zip(&index))
                .map(|((m, _, _), (e, &k))| (m.clone(), e[k].1.clone()))
                .collect();
            // Named by the case's line's break (else the first line's).
            let span = breaks[x_at][index[x_at]]
                .0
                .or_else(|| breaks.iter().zip(&index).find_map(|(e, &k)| e[k].0))
                .unwrap_or(0);
            broken_each.push(ohl_loads::BrokenLoads {
                span,
                loads: select(own_id, x, &v),
            });
            for k in (0..index.len()).rev() {
                index[k] += 1;
                if index[k] < breaks[k].len() {
                    break;
                }
                index[k] = 0;
            }
        }
    }
    Some(CombinedCase {
        line: x.to_owned(),
        case: case.name.clone(),
        loads: CaseLoads {
            case: case.clone(),
            loads,
            failed: Vec::new(),
            missing,
            structure_wind: own.2.structure_wind,
            broken_each,
            notes: Vec::new(),
            unknown_sets: Vec::new(),
            lifted: Default::default(),
            own_pull: Default::default(),
            broken_slack: Default::default(),
            level: None,
            parts: Vec::new(),
        },
        weather,
        not_all_checked,
    })
}

/// The usage of structure `id` of `part` (its line's part holding it,
/// structure types resolved) on every case of `combined`
/// ([`TowerLoads::combined`]), by **the same check as its line's own
/// loads** ([`ohl_loads::capacity::usage_with_progress`]) with `checks`
/// and its line's wire library `library`. Its line's structure groups are
/// set aside: the cases are those the loads took (each line's cases its
/// twin takes). None: stopped.
///
/// Expected cost: per case the structure's checks once (a finite-element
/// or pole solve per break combination: milliseconds each).
pub fn tower_usage(
    part: &Line,
    id: &str,
    checks: &StructureChecks,
    library: &ohl_cables::Library,
    combined: &[CombinedCase],
    progress: &ohl_loads::capacity::Progress<'_>,
) -> Option<TowerUsage> {
    let usage = usage_of(part, id, checks, library, combined, progress)?;
    let mut out = TowerUsage::default();
    for (c, u) in combined.iter().zip(usage) {
        out.not_all_checked
            .extend(c.not_all_checked.iter().cloned());
        match u {
            Some(s) => out.cases.push((c.line.clone(), c.case.clone(), s)),
            None => out.not_all_checked.push(format!(
                "structure {id}, line {}'s case {}: no usage computed on the combined loads",
                c.line, c.case
            )),
        }
    }
    out.not_all_checked.dedup();
    Some(out)
}

/// The usage of [`tower_usage`], one per case of `combined`: of each version
/// of its type that the line's own routes hold, the larger. None: stopped.
fn usage_of(
    part: &Line,
    id: &str,
    checks: &StructureChecks,
    library: &ohl_cables::Library,
    combined: &[CombinedCase],
    progress: &ohl_loads::capacity::Progress<'_>,
) -> Option<Vec<Option<StructureUsage>>> {
    let mut line = part.clone();
    line.structure_groups.clear();
    // Each case its own weather (two lines may name theirs alike).
    let mut weather = Vec::new();
    let results: Vec<CaseLoads> = combined
        .iter()
        .enumerate()
        .map(|(k, c)| {
            let mut l = c.loads.clone();
            if let Some(w) = &c.weather {
                let mut w = w.clone();
                w.name = format!("{k}\u{1f}{}", w.name);
                l.case.weather = w.name.clone();
                weather.push(w);
            }
            l
        })
        .collect();
    let usage_as = |line: &Line| -> Option<Vec<Option<StructureUsage>>> {
        let usage = ohl_loads::capacity::usage_with_progress(
            line,
            &checks.types,
            &checks.sections,
            library,
            &weather,
            &results,
            progress,
        )?;
        Some(
            (usage.into_iter())
                .map(|u| u.structures.into_iter().find(|s| s.structure == id))
                .collect(),
        )
    };
    let mut usage = usage_as(&line)?;
    // On routes of several versions of its type: every version under the
    // same loads, the larger usage kept.
    for (words, under) in ohl_loads::route_types::other_versions(&line, id) {
        let type_id = under
            .structure(id)
            .and_then(|s| s.structure_type.as_deref());
        for (mine, theirs) in usage.iter_mut().zip(usage_as(&under)?) {
            // (The same loads: listed under each version or under none.)
            debug_assert_eq!(mine.is_some(), theirs.is_some());
            if let Some(ours) = mine {
                keep_larger(ours, theirs, &Other::of_routes(&words, type_id));
            }
        }
    }
    Some(usage)
}

/// Another line's twin of a shared tower, to check the tower as that line has
/// it: its type is of that line's libraries, and may be another version.
struct AsTwin<'a> {
    part: &'a Line,
    twin: &'a str,
    checks: &'a StructureChecks,
    library: &'a ohl_cables::Library,
    /// Whose version, in words that follow "under".
    words: String,
}

/// Into `out`, the usage of structure `own_id` on `combined`, its usage as line
/// `t` has it, under the same loads: the larger kept, named with the line.
/// None: stopped.
fn add_twin(
    out: &mut TowerUsage,
    own_id: &str,
    t: &AsTwin<'_>,
    combined: &[CombinedCase],
    progress: &ohl_loads::capacity::Progress<'_>,
) -> Option<()> {
    // The loads onto the twin, by the points' labels (one tower's).
    let moved: Vec<CombinedCase> = (combined.iter().cloned())
        .map(|mut c| {
            let broken = c.loads.broken_each.iter_mut().flat_map(|b| &mut b.loads);
            for a in c.loads.loads.iter_mut().chain(broken) {
                t.twin.clone_into(&mut a.structure);
            }
            for m in &mut c.loads.missing {
                t.twin.clone_into(&mut m.structure);
            }
            c
        })
        .collect();
    let theirs = usage_of(t.part, t.twin, t.checks, t.library, &moved, progress)?;
    let versions = ohl_loads::route_types::TypeVersions::of(t.part);
    let type_id = t.part.structure(t.twin).and_then(|s| versions.type_of(s));
    let other = Other {
        why: "Shared tower",
        words: &t.words,
        type_id,
        safe: "the lines sharing the tower pinned to one release of the structure types, or that \
               release with a capacity, a model or a pole",
    };
    for (c, theirs) in combined.iter().zip(theirs) {
        let theirs = theirs.map(|mut s| {
            own_id.clone_into(&mut s.structure);
            s
        });
        let ours = (out.cases.iter_mut()).find(|(l, k, _)| *l == c.line && *k == c.case);
        match (ours, theirs) {
            (Some((_, _, ours)), theirs) => keep_larger(ours, theirs, &other),
            // (Said as no usage computed: [`tower_usage`].)
            (None, Some(s)) => out.cases.push((c.line.clone(), c.case.clone(), s)),
            (None, None) => {}
        }
    }
    Some(())
}

/// The worst per point over `cases` (per component the largest by size).
pub fn worst(cases: &[CaseOnTower]) -> Vec<Worst> {
    let mut by_point: BTreeMap<String, Worst> = BTreeMap::new();
    for c in cases {
        for p in &c.points {
            let w = by_point.entry(p.point.clone()).or_insert_with(|| Worst {
                point: p.point.clone(),
                factored: [0.0; 3],
                governing: Default::default(),
            });
            for k in 0..3 {
                if p.factored[k].abs() > w.factored[k].abs() || w.governing[k].1.is_empty() {
                    w.factored[k] = p.factored[k];
                    w.governing[k] = (c.line.clone(), c.case.clone());
                }
            }
        }
    }
    by_point.into_values().collect()
}

/// The loads on the structures of working set `ws` (its `structures`),
/// each shared tower with every line's sections on it, under each line's
/// cases, the worst kept (see the module's notes).
///
/// Expected cost: per tower, per line on it, its sections there solved
/// once per load case of every line on it.
pub fn shared_tower_loads(
    net: &mut dyn Neighbourhood,
    ws: &WorkingSet,
    budget: &ohl_core::budget::Budget,
) -> Result<LoadsResult, String> {
    let mut out = LoadsResult::default();
    let checks = if ws.structures.is_empty() {
        None
    } else {
        net.structure_checks(&ws.model)
    };
    // The other lines' structure libraries, read where one is needed.
    let mut others_checks = OthersChecks::new();
    for s in &ws.structures {
        let Some((pos, kind)) = net.structure(&ws.model, s) else {
            out.not_all_checked
                .push(format!("structure {s}: not on its line: not checked"));
            continue;
        };
        let area = Bounds::new([pos[0], pos[1]], [pos[0], pos[1]]).grown(TWIN_TOLERANCE);
        let mut group: Vec<(String, String)> = vec![(ws.model.clone(), s.clone())];
        for (m, t) in net.structures_in(&area) {
            if m == ws.model {
                continue;
            }
            let Some((p, k)) = net.structure(&m, &t) else {
                continue;
            };
            if (p[0] - pos[0]).hypot(p[1] - pos[1]) <= TWIN_TOLERANCE && k == kind {
                group.push((m, t));
            }
        }
        group.sort();
        group.dedup();
        let twins: Vec<Neighbour> = group
            .iter()
            .filter(|(m, _)| *m != ws.model)
            .map(|(m, t)| Neighbour::new(m, NeighbourKind::Structure, t))
            .collect();
        let (mut tower, parts) = tower_loads(net, ws, s, &group, budget, &mut out)?;
        let own = parts.iter().find(|(m, t, ..)| *m == ws.model && t == s);
        for t in &twins {
            out.pulled.read.insert(t.clone());
            out.pulled.used.insert(t.clone());
        }
        // Its usage on the combined loads, where the neighbourhood checks
        // it (2026-11-25).
        match (checks.as_ref(), own) {
            (None, _) => {}
            (Some(Err(e)), _) => out.not_all_checked.push(format!(
                "structure {s}: NOT CHECKED: its usage on every line's loads: {e} — its loads \
                 there can use more of its capacity than this line's alone; check it where the \
                 structure types are read (OHL-Design's Structure loads window)"
            )),
            (Some(Ok(_)), None) => out.not_all_checked.push(format!(
                "structure {s}: NOT CHECKED: its usage on every line's loads: its own line's \
                 part not read"
            )),
            (Some(Ok(c)), Some((_, _, part, library))) => {
                match tower_usage(
                    part,
                    s,
                    c,
                    library,
                    &tower.combined,
                    &ohl_loads::capacity::Progress {
                        threads: 1,
                        ..Default::default()
                    },
                ) {
                    Some(u) => {
                        out.not_all_checked
                            .extend(u.not_all_checked.iter().cloned());
                        tower.usage = Some(u);
                    }
                    None => out
                        .not_all_checked
                        .push(format!("structure {s}: its usage check stopped")),
                }
            }
        }
        // As each other line has the tower: its own version of the type.
        if let Some(own) = own {
            let others = parts.iter().filter(|(m, ..)| *m != ws.model);
            for t in others {
                as_the_twin(net, own, t, &mut others_checks, &mut tower, &mut out);
            }
        }
        out.towers.push(TowerLoads { twins, ..tower });
    }
    out.not_all_checked.sort();
    out.not_all_checked.dedup();
    Ok(out)
}

/// The other lines' structure libraries, by line; none: left to the caller.
type OthersChecks = BTreeMap<String, Option<Result<std::sync::Arc<StructureChecks>, String>>>;

/// The tower of `own` as line `other` has it, its twin. That line's version of
/// the type (its own libraries') is checked under the same loads where it is
/// not this line's, the larger usage kept; one that stands otherwise is no twin
/// but another tower, and said so.
fn as_the_twin(
    net: &mut dyn Neighbourhood,
    own: &TwinPart,
    other: &TwinPart,
    checks: &mut OthersChecks,
    tower: &mut TowerLoads,
    out: &mut LoadsResult,
) {
    let ((own_model, id, own_part, _), (m, twin, part, library)) = (own, other);
    let (Some(a), Some(b)) = (own_part.structure(id), part.structure(twin)) else {
        return;
    };
    if a.structure_type.is_none() {
        return; // no type, no version of one
    }
    if let Some(what) = stands_otherwise(a, b) {
        out.not_all_checked.push(format!(
            "structure {id}: line {m}'s twin {twin} cannot be the same tower: {what}. NOT ON THE \
             SAFE SIDE: the lines' loads are added at the points of one name, so the loads and the \
             usage here can be wrong either way. Safe: the same structure type, extension and legs \
             in both lines, or the two moved apart if they are two towers"
        ));
    }
    let mut versions = |model: &str, part: &Line, id: &str| {
        let types = ohl_loads::route_types::every_version(part, id);
        net.type_versions(model, id, &types)
    };
    let (ours, theirs) = (versions(own_model, own_part, id), versions(m, part, twin));
    let placed = |s: &ohl_line::Structure| (s.extension.clone(), s.legs.clone());
    if let (Some(ours), Some(theirs)) = (&ours, &theirs)
        && theirs.is_subset(ours)
        && placed(a) == placed(b)
    {
        return; // the same type, checked already
    }
    let known = ours.is_some() && theirs.is_some();
    let what = if known {
        "stands as another version of the type, or with another extension or legs"
    } else {
        "may stand as another version of the type (not known here)"
    };
    let mut not = |why: &str| {
        out.not_all_checked.push(format!(
            "structure {id}: line {m}'s twin {twin} {what}, and its usage as that line has it is \
             not checked: {why}. That version may be weaker than this line's. Safe: the check on \
             the network's server, or both lines pinned to one release of the structure types"
        ));
    };
    let libraries = (checks.entry(m.clone())).or_insert_with(|| net.structure_checks(m));
    match (libraries, tower.usage.as_mut()) {
        (None, _) => not("that line's structure types are not read here"),
        (Some(Err(e)), _) => not(e),
        // (Why not is said with the structure's own usage.)
        (Some(Ok(_)), None) => not("this line's own usage is not computed"),
        (Some(Ok(c)), Some(usage)) => {
            let as_twin = AsTwin {
                part,
                twin,
                checks: c,
                library,
                words: format!("line {m}'s version of its type"),
            };
            let progress = ohl_loads::capacity::Progress {
                threads: 1,
                ..Default::default()
            };
            if add_twin(usage, id, &as_twin, &tower.combined, &progress).is_none() {
                not("its check stopped");
            }
        }
    }
}

/// Points of twins of one name standing further apart than this, m, are of two
/// towers.
pub const SAME_POINT: f64 = 0.1;

/// How the two twins differ so that they are not one tower, in words: a point
/// one of them has not, or one standing elsewhere on it, each in its own axes
/// from its own place. None: they do not.
pub(crate) fn stands_otherwise(a: &ohl_line::Structure, b: &ohl_line::Structure) -> Option<String> {
    let points = |s: &ohl_line::Structure| -> BTreeMap<String, [f64; 3]> {
        let at =
            |p: [f64; 3]| ohl_structures::structures::to_local(s.position, s.orientation_deg, p);
        (s.points.iter())
            .map(|p| (p.label.clone(), at(p.position)))
            .collect()
    };
    let (a, b) = (points(a), points(b));
    let alone = |x: &BTreeMap<String, [f64; 3]>, y: &BTreeMap<String, [f64; 3]>| {
        x.keys().find(|k| !y.contains_key(*k)).cloned()
    };
    if let Some(label) = alone(&a, &b) {
        return Some(format!("it has no attachment point {label}"));
    }
    if let Some(label) = alone(&b, &a) {
        return Some(format!(
            "it has an attachment point {label} that this structure has not"
        ));
    }
    let apart = |(label, p): (&String, &[f64; 3])| {
        let q = b[label];
        let d = (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt();
        (d, label.clone())
    };
    let (d, label) = (a.iter().map(apart)).max_by(|x, y| x.0.total_cmp(&y.0))?;
    (d > SAME_POINT || !d.is_finite())
        .then(|| format!("its attachment point {label} stands {d:.2} m from this structure's"))
}

fn tower_loads(
    net: &mut dyn Neighbourhood,
    ws: &WorkingSet,
    own_id: &str,
    group: &[(String, String)],
    budget: &ohl_core::budget::Budget,
    out: &mut LoadsResult,
) -> Result<(TowerLoads, Vec<TwinPart>), String> {
    let own_model = ws.model.as_str();
    let mut notes = Vec::new();
    // Each line's part at its twin: its sections there and what solving
    // them reads.
    let mut parts = Vec::new();
    for (m, t) in group {
        let sections = net.sections_at(m, t);
        let part = match net.part(m, std::slice::from_ref(t), &sections) {
            Ok(p) => p,
            Err(e) => {
                out.not_all_checked.push(format!(
                    "structure {own_id}: line {m}'s sections on its twin not read ({e}): \
                     its loads missing"
                ));
                continue;
            }
        };
        if part.solver.structures.level() != CalculationLevel::Rigid {
            notes.push(format!(
                "NOT ON THE SAFE SIDE: line {m} is set to calculation level 3 or 4 — the \
                 shared tower's loads are solved rigid (level 2) here, so they leave out \
                 the extra pull the structures' flexibility adds and can be too small; \
                 check the tower with that line's own loads, at its own level"
            ));
        }
        // (Of the tower itself: those of the line's other routes.)
        let own = m == own_model && t == own_id;
        for sec in (sections.iter()).filter(|x| !own || !ws.sections.contains(x)) {
            let n = Neighbour::new(m, NeighbourKind::Section, sec);
            out.pulled.read.insert(n.clone());
            out.pulled.used.insert(n);
        }
        let library = net.library(m)?;
        // Under each set of its sections there: the first its own.
        let mut under = vec![(String::new(), part.clone())];
        under.extend(
            ohl_loads::parameter_sets::load_variants(&part)
                .into_iter()
                .filter(|(_, _, at)| at.contains(t))
                .map(|(words, line, _)| (words, line)),
        );
        if under.len() > 1 {
            notes.push(format!(
                "structure {t}: line {m}'s sections on it are on routes of different parameters: \
                 its loads there also under {}, and each section under a set of its own in every \
                 combination, each a case of its own named with its set (a case named without one: \
                 each section under its first route's), the worst kept (the safe side)",
                (under.iter().skip(1))
                    .map(|u| u.0.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
            notes.extend(ohl_loads::each_set::notes(&part, &|s| s == t, false));
        }
        notes.extend(part.route_library_notes());
        parts.push((m.clone(), t.clone(), part, library, under));
    }
    // The twins' axes: the loads are added in each one's own (the same
    // type: the same points), right only where they turn alike.
    let own_turn = parts
        .iter()
        .find(|(m, t, ..)| m == own_model && t == own_id)
        .and_then(|(_, t, p, ..)| p.structure(t).map(|s| s.orientation_deg));
    for (m, t, part, ..) in &parts {
        let turn = part.structure(t).map(|s| s.orientation_deg);
        if let (Some(a), Some(b)) = (own_turn, turn) {
            let off = ((b - a + 180.0).rem_euclid(360.0) - 180.0).abs();
            if off > TURN_TOLERANCE_DEG {
                out.not_all_checked.push(format!(
                    "structure {own_id}: line {m}'s twin {t} is turned {off:.1}° from it — each \
                     line's loads are in its own twin's axes and at its points by label, added \
                     as if the axes were one: with the twins turned apart a point's label can \
                     name another place and the components other directions, so the loads and \
                     their usage can be wrong either way; give the twins the same orientation \
                     (one tower) in every line"
                ));
            }
        }
    }
    let mut cases_out = Vec::new();
    let mut combined = Vec::new();
    // The suspension strings the wire lifts at the twins.
    let mut lifted = ohl_line::solve::LiftedStrings::default();
    // Per line, its jumpers at the tower whose own pull is missing in the
    // loads, or is one that no wire holds: the largest over every case.
    let mut own_pull = vec![ohl_loads::own_pull::OwnPull::default(); parts.len()];
    for (x, _) in group {
        let cases = match net.cases(x) {
            Ok(c) => c,
            Err(e) => {
                out.not_all_checked.push(format!(
                    "structure {own_id}: line {x}'s load cases not read ({e}): its cases not \
                     checked"
                ));
                continue;
            }
        };
        let known: Vec<String> = cases.loads.iter().map(|c| c.name.clone()).collect();
        // Every line's loads at its twin in line x's cases.
        let mut per_line: Vec<OfLine> = Vec::new();
        for ((m, t, _, library, under), own_pull) in parts.iter().zip(&mut own_pull) {
            let (line, said) = OfLine::of(m, t, x, &cases.loads, under, |part| {
                ohl_loads::structure_loads_each(
                    part,
                    library,
                    &cases.weather,
                    &cases.loads,
                    &known,
                    budget,
                )
            });
            notes.extend(said);
            for (_, loads) in line.cases.iter().flatten() {
                loads.iter().for_each(|l| own_pull.merge(&l.own_pull));
            }
            per_line.push(line);
        }
        let solved: Vec<usize> = per_line.iter().map(|l| l.solved).collect();
        let mut chosen: Vec<(usize, &ohl_loads::LoadCase, Vec<usize>)> = Vec::new();
        for (k, case) in cases.loads.iter().enumerate() {
            let sets: Vec<usize> = per_line.iter().map(|l| l.cases[k].len()).collect();
            let taken = set_combinations(&solved, &sets);
            let all = (per_line.iter().zip(&sets)).fold(1usize, |n, (l, s)| {
                n.saturating_mul(l.more[k].unwrap_or(*s))
            });
            if all > taken.len() {
                out.not_all_checked.push(format!(
                    "structure {own_id}, line {x}'s case {}: the parameter sets of the sections on \
                     it make {all} combinations; {} of them are taken (those with every section of \
                     a line under one set at a time first) — one left out can load it more; safe: \
                     the same parameters on the routes sharing it",
                    case.name,
                    taken.len()
                ));
            }
            chosen.extend(taken.into_iter().map(|c| (k, case, c)));
        }
        for (k, case, chosen) in &chosen {
            let k = *k;
            // Its name with the sets it is under.
            let under: Vec<&str> = (per_line.iter().zip(chosen))
                .map(|(l, &s)| l.cases[k][s].0.as_str())
                .filter(|w| !w.is_empty())
                .collect();
            let label = if under.is_empty() {
                case.name.clone()
            } else {
                format!("{}, under {}", case.name, under.join(" and "))
            };
            let mut twins: Vec<(String, String, &CaseLoads)> = Vec::new();
            let mut ok = true;
            for (line, &s) in per_line.iter().zip(chosen) {
                let (m, t) = (&line.model, &line.twin);
                match &line.cases[k][s].1 {
                    Ok(l) => {
                        for miss in &l.missing {
                            if miss.structure == *t {
                                out.not_all_checked.push(format!(
                                    "structure {own_id}, line {x}'s case {}: line {m}'s {} \
                                     {} did not solve — its forces missing",
                                    label,
                                    miss.kind.as_str(),
                                    miss.id
                                ));
                            }
                        }
                        twins.push((m.clone(), t.clone(), l));
                    }
                    Err(e) => {
                        ok = false;
                        out.not_all_checked.push(format!(
                            "structure {own_id}, line {x}'s case {label}: line {m}: {e}"
                        ));
                    }
                }
            }
            if !ok {
                continue;
            }
            for (m, t, l) in twins.iter().filter(|(_, _, l)| !l.lifted.is_empty()) {
                let mut here = l.lifted.clone();
                here.retain(|s| s == t);
                lifted.merge(&here.called(|s| format!("line {m}: {s}")));
            }
            for (m, t, l) in &twins {
                let said = l.broken_slack.at(t).note();
                notes.extend(said.map(|n| format!("line {m}, case {label}: {n}")));
            }
            if let Some(points) = one_tower(x, &twins, &mut notes) {
                let weather = cases
                    .weather
                    .iter()
                    .find(|w| w.name == case.weather)
                    .cloned();
                if let Some(mut c) = combine(own_id, x, &twins, case, weather) {
                    c.case = label.clone();
                    combined.push(c);
                } else {
                    continue;
                }
                cases_out.push(CaseOnTower {
                    line: x.clone(),
                    case: label,
                    points,
                });
            }
        }
    }
    notes.extend(lifted.notes());
    for ((m, t, part, ..), own_pull) in parts.iter().zip(&own_pull) {
        let of = ohl_loads::own_pull::Of::Loads;
        let said = ohl_loads::own_pull::notes(part, own_pull, of, &|s| s == t);
        notes.extend(said.into_iter().map(|n| format!("line {m}: {n}")));
    }
    notes.sort();
    notes.dedup();
    let parts = (parts.into_iter())
        .map(|(m, t, p, l, _)| (m, t, p, l))
        .collect();
    Ok((
        TowerLoads {
            structure: own_id.to_owned(),
            twins: Vec::new(),
            worst: worst(&cases_out),
            cases: cases_out,
            notes,
            combined,
            usage: None,
        },
        parts,
    ))
}

/// Every choice of one of `sets` per line, at most [`MAX_SETS`]: those of the
/// first `solved` of each line first (every section of a line under one set at
/// a time).
pub(crate) fn set_combinations(solved: &[usize], sets: &[usize]) -> Vec<Vec<usize>> {
    let first = |c: &Vec<usize>| c.iter().zip(solved).all(|(c, n)| c < n);
    ohl_loads::each_set::combinations(solved)
        .chain(ohl_loads::each_set::combinations(sets).filter(|c| !first(c)))
        .take(MAX_SETS)
        .collect()
}

/// Twins turned apart by more than this, degrees, are said NOT ALL
/// CHECKED: their loads are added by point label in each one's axes.
pub const TURN_TOLERANCE_DEG: f64 = 0.5;
