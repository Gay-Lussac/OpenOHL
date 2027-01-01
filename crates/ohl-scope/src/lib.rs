// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Scoped computations (ADR-0013, the country server's phase 10; built
//! 2026-11-20, in active development, not approved yet): a check run on a
//! working set pulls in, by **its own reach** ([`reach`]), what can change
//! its result — from its own line and from other lines — and **says what
//! it pulled in**.
//!
//! - [`clearance`]: clearances by rule, other lines' wires as targets
//!   (crossings among them), the line's own wires beyond the working set
//!   too; the reach is the largest of the wire rules' and grows with what
//!   is found (the voltages met, the highest wire) until it holds.
//! - [`fields`]: the magnetic field with the lines within the field
//!   distance (500 m, decided 2026-11-16) — the wires beyond it left out:
//!   **NOT ON THE SAFE SIDE**, said in every result.
//! - [`loads`]: the loads on shared towers (twins of other lines) with
//!   every line's sections on them, under each line's load cases, the
//!   worst kept.
//!
//! And of one line, a part of it ([`part`]): the sections of the routes
//! chosen solved without the others, with the whole line's results
//! ([`near`]: which others can come near them).
//!
//! Nothing here reads a store or decides rights: a [`Neighbourhood`]
//! gives what lies near (the network's server: its models in memory and
//! their tile index, each part taken as `Session::drawing_part` takes it —
//! never a whole line or the whole network copied) and the server
//! filters what it reports by the rights.
//!
//! **Safe side**: a scoped result equals the same check on the whole
//! network (every line solved whole, every wire a target), or is more
//! conservative — tested on the synthetic country (its tests, `tests.rs`). What a
//! check could not pull in makes it *not all checked*, never a pass.

pub mod areas;
pub mod bound;
pub mod clearance;
pub mod electric;
pub mod fields;
pub mod loads;
pub mod near;
pub mod part;
pub mod reach;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ohl_core::grid::Bounds;
use ohl_line::electrical::Potential;
use ohl_line::{Line, Point};
use ohl_loads::LoadCase;
use ohl_weather::WeatherCase;
use serde::{Deserialize, Serialize};
#[cfg(test)]
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

pub use bound::SpanChord;
pub use reach::{CheckKind, Reach, reach_of};

/// What kind of object a neighbour is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NeighbourKind {
    /// A tension section.
    Section,
    /// A jumper.
    Jumper,
    /// A structure (a twin tower).
    Structure,
}

impl NeighbourKind {
    /// In words.
    pub fn word(self) -> &'static str {
        match self {
            NeighbourKind::Section => "section",
            NeighbourKind::Jumper => "jumper",
            NeighbourKind::Structure => "structure",
        }
    }
}

/// An object pulled in.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Neighbour {
    /// Its model (line).
    pub model: String,
    /// What it is.
    pub kind: NeighbourKind,
    /// Its id.
    pub id: String,
}

impl Neighbour {
    /// A neighbour.
    pub fn new(model: &str, kind: NeighbourKind, id: &str) -> Self {
        Self {
            model: model.to_owned(),
            kind,
            id: id.to_owned(),
        }
    }
}

/// What a scoped check pulled in.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PulledIn {
    /// Every object read beside the working set (solved, looked at).
    pub read: BTreeSet<Neighbour>,
    /// Of those, the ones within the check's reach: its targets, the
    /// wires on its towers, the lines in its field.
    pub used: BTreeSet<Neighbour>,
}

impl PulledIn {
    /// The models (lines) used.
    pub fn lines(&self) -> BTreeSet<&str> {
        self.used.iter().map(|n| n.model.as_str()).collect()
    }
}

/// A working set as a check takes it: its model and what it checks.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WorkingSet {
    /// The model (line).
    pub model: String,
    /// The sections checked.
    pub sections: Vec<String>,
    /// The jumpers checked.
    pub jumpers: Vec<String>,
    /// The structures checked (structure loads).
    pub structures: Vec<String>,
}

/// A model's cases: its weather cases and its load cases (each line's
/// own library, else the shipped defaults).
#[derive(Debug, Clone, Default)]
pub struct Cases {
    /// Weather cases.
    pub weather: Vec<WeatherCase>,
    /// Load cases.
    pub loads: Vec<LoadCase>,
    /// Where they came from, in words.
    pub source: String,
}

/// The shipped default weather and load cases.
pub fn default_cases() -> Result<Cases, String> {
    let weather = ohl_weather::WeatherCases::parse(include_str!(
        "../../../libraries/weather/default-weather-cases.ohlwc"
    ))?
    .cases;
    Ok(Cases {
        weather,
        loads: ohl_loads::default_load_cases().cases,
        source: "the shipped default cases".into(),
    })
}

/// What lies near a working set, on the network: the server's models and
/// their tile index, or the lines of a test. Every part asked is what
/// solving the sections alone reads (`Session::drawing_part`), structure
/// types resolved — never a whole line.
pub trait Neighbourhood {
    /// The sections of every model with a span or a structure in `area`:
    /// (model, section).
    fn sections_in(&mut self, area: &Bounds) -> Vec<(String, String)>;
    /// The structures of every model standing in `area`: (model, id).
    fn structures_in(&mut self, area: &Bounds) -> Vec<(String, String)>;
    /// A structure's position and type (none: not there).
    fn structure(&mut self, model: &str, id: &str) -> Option<(Point, Option<String>)>;
    /// The sections of `model` with a point on structure `id`.
    fn sections_at(&mut self, model: &str, id: &str) -> Vec<String>;
    /// The span chords of `sections` of `model` (a section not there: none).
    fn chords(&mut self, model: &str, sections: &[String]) -> Vec<(String, Vec<SpanChord>)>;
    /// What solving `sections` of `model` alone reads, with `structures`
    /// (structure types resolved).
    fn part(
        &mut self,
        model: &str,
        structures: &[String],
        sections: &[String],
    ) -> Result<Line, String>;
    /// Every potential a section of `model` can have (each phase of each
    /// of its systems, and earthed): a superset of its sections' own.
    fn potentials(&mut self, model: &str) -> Vec<Option<Potential>>;
    /// The model's wire library.
    fn library(&mut self, model: &str) -> Result<Arc<ohl_cables::Library>, String>;
    /// The model's cases.
    fn cases(&mut self, model: &str) -> Result<Arc<Cases>, String>;
    /// An upper bound of every span's margin on the network
    /// ([`SpanChord::margin`]), m: the candidate search looks this much
    /// further (it may only grow).
    fn max_margin(&mut self) -> f64;
    /// What the usage check of `model`'s structures reads: its structure
    /// types and member sections ([`loads::StructureChecks`]), for the
    /// usage of a shared tower on the combined loads (2026-11-25). `None`
    /// (the default): this neighbourhood leaves that check to its caller
    /// (OHL-Design's window checks with its own libraries); an error: not
    /// checked, said NOT ALL CHECKED.
    fn structure_checks(
        &mut self,
        _model: &str,
    ) -> Option<Result<Arc<loads::StructureChecks>, String>> {
        None
    }
    /// What tells the versions `types` (by their ids in `model`'s library) of
    /// structure `id`'s type from those of another line: the same text for the
    /// same type with the same files beside it, whatever its id. `None` (the
    /// default): not known here.
    fn type_versions(
        &mut self,
        _model: &str,
        _id: &str,
        _types: &[String],
    ) -> Option<BTreeSet<String>> {
        None
    }
}

/// Every potential a section of `line` can have: each phase of each of
/// its systems, and earthed (`None`).
pub fn system_potentials(line: &Line) -> Vec<Option<Potential>> {
    let mut out: Vec<Option<Potential>> = vec![None];
    for s in &line.systems {
        for k in 0..s.phases.len() {
            let p = Some(Potential {
                nominal_kv: s.voltage_kv,
                kind: s.kind,
                frequency_hz: s.frequency_hz,
                to_earth: s.to_earth(k),
            });
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

/// The budget of every solve a scoped check makes (2026-11-25): the wire
/// solver's iteration limit (`ohl_wirefe::default_fe_budget`'s 100) and
/// **no clock** — a check's result never depends on how loaded the machine
/// is. Found: under heavy load (load average ~115) the network's electric
/// field check on an offline file gave three spans 0.74–1.45 kV/m where
/// the same check gave 1.16–2.03 kV/m alone — with the solver's 120 s
/// time limit a neighbour's section could stop on the clock and its wires
/// be left out (said NOT ALL CHECKED, yet a lower value that depended on
/// timing). A solve that does not converge now fails the same way every
/// time, said NOT ALL CHECKED.
pub fn solve_budget() -> ohl_core::budget::Budget {
    ohl_core::budget::Budget::new().max_iterations(100)
}

/// What a scoped check in `case` says of the structures' local conditions
/// (their factors on the wind for clearances and on the wire ice), which it
/// does not take: NOT ON THE SAFE SIDE where one of `part` (of line
/// `model`) is above 1; none where none is given or the case has no wind
/// or ice for it (2026-12-22).
pub fn local_note(model: &str, part: &Line, case: &WeatherCase) -> Option<String> {
    let (wind, ice) = (case.wind_pressure.si() > 0.0, case.has_ice());
    let most = part
        .structures
        .iter()
        .flat_map(|s| {
            [
                s.local.wind_clearance.filter(|_| wind),
                s.local.wire_ice.filter(|_| ice),
            ]
        })
        .flatten()
        .reduce(f64::max)?;
    let safe = if most > 1.0 {
        format!(
            "NOT ON THE SAFE SIDE (local conditions not taken): a structure's local wind or ice \
             factor is above 1 (the largest {most}), its spans carry more than the weather case \
             as written. "
        )
    } else {
        String::new()
    };
    Some(format!(
        "line {model}: {safe}local conditions not taken. This check never takes them; the check \
         windows of OHL-Design do (Use local conditions)"
    ))
}

/// A part's wires solved, what did not solve, and the jumpers that can
/// rest in two shapes without wind.
#[derive(Debug, Default)]
pub(crate) struct Solved {
    /// The wires.
    pub(crate) wires: Vec<ohl_clearance::Wire>,
    /// What did not solve, and why.
    pub(crate) failed: Vec<String>,
    /// The jumpers with two shapes without wind.
    pub(crate) still: ohl_clearance::positions::StillShapes,
    /// Per section wanted: its suspension strings the wire lifts.
    pub(crate) lifted: BTreeMap<String, ohl_line::solve::LiftedStrings>,
}

/// The areas around the working set's `wires`, each with its section (a
/// jumper's by itself).
pub(crate) fn around_wires<'a>(
    net: &mut dyn Neighbourhood,
    ws: &WorkingSet,
    wires: impl IntoIterator<Item = &'a ohl_clearance::Wire>,
) -> areas::Areas {
    let mut of: BTreeMap<&str, Bounds> = BTreeMap::new();
    for w in wires {
        if let Some(b) = Bounds::of_points(&w.points) {
            let at = of.entry(&w.section).or_insert(b);
            *at = at.union(&b);
        }
    }
    let mut out = areas::Areas::default();
    for (section, chords) in net.chords(&ws.model, &ws.sections) {
        let spans = chords.iter().map(|c| Bounds::new(c.a, c.b));
        if let Some(b) = spans.reduce(|a, b| a.union(&b)) {
            out.take(&b, of.remove(&*section).as_ref());
        }
    }
    for b in of.values() {
        out.take(b, None);
    }
    out
}

/// Solves `part` in `case` and gives the wires of `sections` and of every
/// jumper in it (a jumper as `jumper:ID`; one that can rest in two shapes
/// without wind in both, [`ohl_clearance::wires_both_shapes`]), with what
/// did not solve.
pub(crate) fn solve_wires(
    part: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    sections: &BTreeSet<String>,
    jumpers: Option<&BTreeSet<String>>,
) -> Solved {
    let mut failed = Vec::new();
    let mut shapes = Vec::new();
    for (k, r) in ohl_line::solve::solve_line_with(part, library, case, &solve_budget())
        .into_iter()
        .enumerate()
    {
        match ohl_clearance::implausible::real_section(part, &part.sections[k], library, case, r) {
            Ok(s) => shapes.push(s),
            Err(e) => {
                let id = &part.sections[k].id;
                if sections.contains(id) {
                    failed.push(format!("section {id}: {e}"));
                }
            }
        }
    }
    let mut lifted: BTreeMap<String, ohl_line::solve::LiftedStrings> = BTreeMap::new();
    for s in shapes
        .iter()
        .filter(|s| !s.lifted.is_empty() && sections.contains(&s.section))
    {
        lifted
            .entry(s.section.clone())
            .or_default()
            .add(&case.name, s);
    }
    let mut js = Vec::new();
    let mut still = ohl_clearance::positions::StillShapes::default();
    for (k, r) in ohl_loads::jumper_sets::solve_jumpers(part, library, case, &shapes)
        .into_iter()
        .enumerate()
    {
        let id = &part.jumpers[k].id;
        let wanted = jumpers.is_none_or(|j| j.contains(id));
        match ohl_clearance::implausible::real_jumper(r) {
            Ok(j) => {
                if wanted {
                    still.add(id, &j);
                }
                js.push(j);
            }
            Err(e) if wanted => failed.push(format!("jumper {id}: {e}")),
            Err(_) => {}
        }
    }
    let wires = ohl_clearance::wires_both_shapes(part, &shapes, &js)
        .into_iter()
        .filter(|w| match w.section.strip_prefix("jumper:") {
            Some(j) => jumpers.is_none_or(|set| set.contains(j)),
            None => sections.contains(&w.section),
        })
        .collect();
    Solved {
        wires,
        failed,
        still,
        lifted,
    }
}
