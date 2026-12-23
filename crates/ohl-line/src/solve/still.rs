// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Sections solved alone in still air, kept for the jumpers cut at their
//! ends (2026-12-16).
//!
//! A jumper given by its sag is cut between its end sections solved in
//! still air at its temperature ([`crate::jumper`]). Each of those solves
//! was made again for every jumper: twice for a section with a jumper at
//! either end, and once more where the line itself is solved in that very
//! case. Here they are kept: the first jumper's solve serves the next
//! ([`solved`]), and a line solve in still air at its jumpers' temperature
//! hands its own on ([`Noted`]).
//!
//! - **Never another result.** The key is a fingerprint of everything the
//!   solve of a section alone reads, the numbers exactly ([`key_of`]): the
//!   section, what holds it (the structure points moved by a reference
//!   state in use too), its cable, the loads the jumpers put on it, the
//!   temperature, the line's options. A line solve that loads a section
//!   otherwise (a jumper of another wire type on its clamp) has another
//!   key: it is not taken. Failed solves are not kept.
//! - **What is kept** is what a cut reads of a section's shape: its clamps
//!   and the two points of its wire next to either end ([`Ends`]), some
//!   hundred bytes instead of some ten thousand.
//! - **Memory**: at most [`STILL_BYTES`], the least recently used dropped
//!   first.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use ohl_cables::Cable;
use ohl_core::budget::Budget;
use ohl_core::units::Temperature;
use ohl_weather::WeatherCase;
use ohl_wirefe::default_fe_budget;

use super::memo::{Key, key};
use super::{
    Coupling, Holder, JumperLoadMap, LoadAt, SectionShape, SpanShape, against_the_line, cable_of,
    holders_of, solve_section_coupled_side, support,
};
use crate::condition::Method;
use crate::{Jumper, Line, LineError, Point, Section, SectionPoint};

/// The most memory the solves kept may take, bytes: those of some
/// 150 000 sections of a few spans (a line of 9 713 sections: about 4 MB).
pub const STILL_BYTES: usize = 64 << 20;

/// What a jumper's cut reads of a solved section.
#[derive(Debug, Clone, PartialEq)]
struct Ends {
    clamps: Box<[Point]>,
    /// How many spans it has.
    spans: usize,
    /// Its wire's first two points and its last two.
    wire: Box<[Point; 4]>,
}

impl Ends {
    /// Those of `shape`; none where its wire does not run from its first
    /// point to its last (a span broken).
    fn of(shape: &SectionShape) -> Option<Self> {
        let (first, last) = (&shape.spans.first()?.points, &shape.spans.last()?.points);
        let [a, b, ..] = first.as_slice() else {
            return None;
        };
        let [.., y, z] = last.as_slice() else {
            return None;
        };
        Some(Self {
            clamps: shape.clamps.clone().into(),
            spans: shape.spans.len(),
            wire: Box::new([*a, *b, *y, *z]),
        })
    }

    /// The shape of section `id` as a cut reads it: the clamps, the spans
    /// with the points next to the section's ends alone; everything else
    /// empty.
    fn shape(&self, id: &str) -> SectionShape {
        let mut spans: Vec<SpanShape> = (0..self.spans)
            .map(|_| SpanShape {
                points: Vec::new(),
                horizontal_tension: 0.0,
                max_tension: 0.0,
                mid_point: [0.0; 3],
                low_point: [0.0; 3],
                sag: 0.0,
                surface_radius: 0.0,
                polyline_error: 0.0,
                end_pulls: [[0.0; 3]; 2],
            })
            .collect();
        let [a, b, y, z] = *self.wire;
        if let Some(first) = spans.first_mut() {
            first.points.extend([a, b]);
        }
        if let Some(last) = spans.last_mut() {
            last.points.extend([y, z]);
        }
        SectionShape {
            section: id.to_owned(),
            clamps: self.clamps.to_vec(),
            spans,
            strings: Vec::new(),
            estimated_weights: Vec::new(),
            iterations: 0,
            attachment_loads: Vec::new(),
            flags: Vec::new(),
            lifted: Vec::new(),
            pulls: Vec::new(),
            nodes: Vec::new(),
            span_points: Vec::new(),
            spacers: Vec::new(),
            broken: None,
            broken_spans: Vec::new(),
            support_stiffness: None,
            hinges: Vec::new(),
        }
    }

    /// The most memory it takes kept, bytes: itself, its points, and its
    /// place in a table up to 16/7 as large as what it holds.
    fn bytes(&self) -> usize {
        (std::mem::size_of::<(Key, (u64, Self))>() + 1) * 16 / 7
            + std::mem::size_of_val(&*self.clamps)
            + std::mem::size_of_val(&*self.wire)
    }
}

/// The solves kept, with their last use.
#[derive(Default)]
struct Kept {
    map: HashMap<Key, (u64, Ends)>,
    clock: u64,
    bytes: usize,
}

impl Kept {
    fn get(&mut self, key: &Key) -> Option<&Ends> {
        self.clock += 1;
        let (used, ends) = self.map.get_mut(key)?;
        *used = self.clock;
        Some(ends)
    }

    /// Keeps `ends`; beyond `most` bytes the least recently used go until
    /// an eighth is free.
    fn put(&mut self, key: Key, ends: Ends, most: usize) {
        self.clock += 1;
        self.bytes += ends.bytes();
        if let Some((_, before)) = self.map.insert(key, (self.clock, ends)) {
            self.bytes -= before.bytes();
        }
        if self.bytes <= most {
            return;
        }
        let mut uses: Vec<(u64, usize)> = self.map.values().map(|(u, e)| (*u, e.bytes())).collect();
        uses.sort_unstable();
        let mut last = 0;
        for (used, bytes) in uses {
            if self.bytes <= most - most / 8 {
                break;
            }
            self.bytes -= bytes;
            last = used;
        }
        self.map.retain(|_, (used, _)| *used > last);
    }
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

fn recall(key: &Key, id: &str) -> Option<SectionShape> {
    let mut kept = KEPT.lock().ok()?;
    kept.as_mut()?.get(key).map(|ends| ends.shape(id))
}

fn keep(key: Key, shape: &SectionShape) {
    if let Some(ends) = Ends::of(shape)
        && let Ok(mut kept) = KEPT.lock()
    {
        kept.get_or_insert_default().put(key, ends, STILL_BYTES);
    }
}

/// Forgets every solve kept, its memory given back.
pub(super) fn forget() {
    if let Ok(mut kept) = KEPT.lock() {
        *kept = None;
    }
}

/// The loads of `all` the solve of `section` reads: on its clamps and its
/// span points. None by the ruling span, which takes no jumpers.
fn loads_on(section: &Section, all: &JumperLoadMap) -> JumperLoadMap {
    let mut own = JumperLoadMap::new();
    if section.calculation.method() == Method::Rs {
        return own;
    }
    for p in &section.points {
        let at = LoadAt::Clamp(p.clone());
        if let Some(f) = all.get(&at) {
            own.insert(at, *f);
        }
    }
    let first = LoadAt::Span(crate::SpanPointRef {
        section: section.id.clone(),
        point: String::new(),
    });
    own.extend(
        all.range(first..)
            .take_while(|(at, _)| matches!(at, LoadAt::Span(r) if r.section == section.id))
            .map(|(at, f)| (at.clone(), *f)),
    );
    own
}

/// What a section's solve alone in still air ([`solve_section_coupled_side`])
/// reads of the line, besides the temperature, its wire, the jumpers' loads
/// on it and the line's options ([`Options`]): the section (its places by
/// station as the fractions they are), its holders (with the other sections'
/// clamps in its assemblies) and, with a reference state in use, those moved
/// by it. The one description of it, for the solves kept here and for the
/// jumpers' cuts ([`crate::jumper`]'s `design_key`).
#[derive(Debug)]
#[expect(dead_code, reason = "read as `Debug` text, the key")]
pub(crate) struct Reads<'a> {
    section: std::borrow::Cow<'a, Section>,
    holders: Vec<Holder>,
    moved: Option<Vec<Holder>>,
}

impl<'a> Reads<'a> {
    /// None where its holders cannot be told (its solve says why).
    pub(crate) fn of(line: &Line, section: &'a Section) -> Option<Self> {
        let section = line.section_with_fractions(section);
        let holders = holders_of(line, &section).ok()?;
        let moved = line.reference_in_use().map(|_| {
            let mut moved = holders.clone();
            support::move_points(&mut moved, &section, line, &Coupling::default());
            moved
        });
        Some(Self {
            section,
            holders,
            moved,
        })
    }
}

/// The line's options a section's solve in still air reads, the weather
/// cases its permanent state comes from among them, and the iteration
/// limit.
#[derive(Debug)]
#[expect(dead_code, reason = "read as `Debug` text, the key")]
pub(crate) struct Options<'a> {
    defaults: &'a crate::Defaults,
    solver: &'a crate::SolverOptions,
    bimetallic: &'a ohl_cables::BimetallicModel,
    creep_stretch: &'a crate::condition::CreepStretch,
    condition_cases: (&'a Option<WeatherCase>, &'a Vec<WeatherCase>),
    iterations: Option<u64>,
}

impl<'a> Options<'a> {
    pub(crate) fn of(line: &'a Line, budget: &Budget) -> Self {
        Self {
            defaults: &line.defaults,
            solver: &line.solver,
            bimetallic: &line.bimetallic,
            creep_stretch: &line.creep_stretch,
            condition_cases: line.condition_cases.solved(),
            iterations: budget.iteration_limit(),
        }
    }
}

/// The key of `section` solved alone in still air at the temperature of
/// `case`: a fingerprint of everything its solve reads there — what it
/// reads of the line ([`Reads`], [`Options`]), its cable, the jumpers'
/// loads on it (`loads`, [`loads_on`]), whether it runs against the line.
/// None where its holders cannot be told (its solve says why).
fn key_of(
    line: &Line,
    section: &Section,
    cable: &Cable,
    case: &WeatherCase,
    loads: &JumperLoadMap,
    against: bool,
    budget: &Budget,
) -> Option<Key> {
    Some(key(&[
        &Reads::of(line, section)?,
        cable,
        &case.temperature,
        loads,
        &against,
        &Options::of(line, budget),
    ]))
}

/// Whether nothing but the wire's temperature tells `case` from still air
/// as the jumpers are cut in: no ice and no wind (its name, its texts and
/// what only rates a wire or turns a wind into its pressure are not read by
/// a section's solve).
fn is_still(case: &WeatherCase) -> bool {
    let bare = WeatherCase {
        name: String::new(),
        description: String::new(),
        tags: Vec::new(),
        air_density_factor: None,
        ambient_temperature: None,
        ..case.clone()
    };
    format!("{bare:?}") == format!("{:?}", WeatherCase::still("", case.temperature))
}

/// `section` of the line solved alone in still air at the temperature of
/// `case` (its jumpers' design case), as [`super::solve_one`] solves it —
/// what a jumper's cut reads of it: its clamps, and its wire's points next
/// to its ends —, taken from those kept where it was solved before.
///
/// Expected cost: the key (some ten microseconds) and a lookup where kept,
/// else the solve.
pub(crate) fn solved(
    line: &Line,
    section: &Section,
    library: &ohl_cables::Library,
    case: &WeatherCase,
) -> Result<SectionShape, LineError> {
    let budget = default_fe_budget();
    let cable = match library.get(&section.cable) {
        Some(c) if is_still(case) => c,
        _ => return super::solve_one(line, section, library, case),
    };
    let loads = if section.calculation.method() == Method::Rs {
        JumperLoadMap::new()
    } else {
        // Those [`super::solve_one`] takes: the jumpers of its own wire.
        let own = line.bimetallic.apply(cable);
        let all = crate::jumper::end_loads_on(line, case, &section.cable, &own);
        loads_on(section, &all)
    };
    let against = against_the_line(line, section);
    let key = key_of(line, section, cable, case, &loads, against, &budget);
    if let Some(shape) = key.and_then(|k| recall(&k, &section.id)) {
        return Ok(shape);
    }
    let coupling = Coupling {
        jumpers: Some(loads),
        ..Coupling::default()
    };
    let shape =
        solve_section_coupled_side(line, section, cable, case, &budget, &coupling, against)?;
    if let Some(key) = key {
        keep(key, &shape);
    }
    Ok(shape)
}

/// A line solve's sections handed on to the jumpers cut at their ends: made
/// once per solve, where its case is the still air some of them are cut
/// in.
pub(crate) struct Noted<'a> {
    line: &'a Line,
    case: &'a WeatherCase,
    budget: &'a Budget,
    /// The wire points those jumpers end at.
    ends: HashSet<&'a SectionPoint>,
}

impl<'a> Noted<'a> {
    /// For a solve of `line` in `case`; none where no jumper is cut in it,
    /// or where as many cuts are kept as the line has of them: they are
    /// its own, most likely, and need no section again (if not, the cuts
    /// solve theirs, as ever).
    pub(crate) fn of(line: &'a Line, case: &'a WeatherCase, budget: &'a Budget) -> Option<Self> {
        let kept = crate::jumper::cuts_kept().entries;
        Self::beyond(line, case, budget, kept)
    }

    /// [`Noted::of`] with `kept` cuts kept.
    fn beyond(
        line: &'a Line,
        case: &'a WeatherCase,
        budget: &'a Budget,
        kept: usize,
    ) -> Option<Self> {
        let cut = |j: &&Jumper| {
            j.length.is_none()
                && (j.sag.is_some() || j.tension.is_some())
                && Temperature::from_celsius(j.temperature) == case.temperature
        };
        let jumpers: Vec<&Jumper> = line.jumpers.iter().filter(cut).collect();
        if jumpers.len() <= kept || !is_still(case) {
            return None;
        }
        Some(Self {
            line,
            case,
            budget,
            ends: jumpers.iter().flat_map(|j| j.points()).collect(),
        })
    }

    /// Keeps `shape`, the solve of `section` alone with the jumpers' loads
    /// `jumpers` and nothing else of other sections.
    ///
    /// Expected cost: the key, some ten microseconds, where such a jumper
    /// ends on it.
    pub(crate) fn keep(
        &self,
        library: &ohl_cables::Library,
        section: &Section,
        jumpers: &JumperLoadMap,
        against: bool,
        shape: &SectionShape,
    ) {
        if !section.points.iter().any(|p| self.ends.contains(p)) {
            return;
        }
        let Ok(cable) = cable_of(library, section) else {
            return;
        };
        let loads = loads_on(section, jumpers);
        if let Some(key) = key_of(
            self.line,
            section,
            cable,
            self.case,
            &loads,
            against,
            self.budget,
        ) {
            keep(key, shape);
        }
    }
}

/// A state of the structures moved by the wires, in use: the points of
/// structure `id` moved by `by`.
#[cfg(test)]
pub(crate) fn leaning(
    line: &Line,
    id: &str,
    by: crate::Point,
) -> crate::reference::StructureReference {
    use crate::reference::{ReferenceFingerprint, ReferencePoint, ReferenceState, ReferenceStatus};
    let s = line.structure(id).unwrap();
    let labels = s.points.iter().map(|p| &p.label);
    let wires = s.wires.iter().map(|w| &w.label);
    crate::reference::StructureReference {
        state: Some(ReferenceState {
            case: "c".into(),
            sections: Default::default(),
            structure_cases: Default::default(),
            level: 3,
            fingerprint: ReferenceFingerprint::default(),
            points: labels
                .chain(wires)
                .map(|label| ReferencePoint {
                    structure: id.to_owned(),
                    label: label.clone(),
                    displacement: by,
                    force: [0.0; 3],
                    strung: [0.0; 3],
                })
                .collect(),
            rigid: Vec::new(),
            notes: Vec::new(),
            passes: 1,
            seconds: 0.0,
        }),
        status: ReferenceStatus::Current,
        ..crate::reference::StructureReference::new("c")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::condition::Calculation;
    use std::path::Path;

    fn library() -> ohl_cables::Library {
        ohl_cables::Library::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
        )
        .unwrap()
    }

    fn still(t: f64) -> WeatherCase {
        WeatherCase::still("jumper design", Temperature::from_celsius(t))
    }

    /// Section `k`'s key in the design case `case`.
    fn key_at(line: &Line, lib: &ohl_cables::Library, k: usize, case: &WeatherCase) -> Key {
        let section = &line.sections[k];
        let cable = lib.get(&section.cable).unwrap();
        let own = line.bimetallic.apply(cable);
        let all = crate::jumper::end_loads_on(line, case, &section.cable, &own);
        let loads = loads_on(section, &all);
        let against = against_the_line(line, section);
        key_of(
            line,
            section,
            cable,
            case,
            &loads,
            against,
            &default_fe_budget(),
        )
        .unwrap()
    }

    /// What a cut reads of every section of `line` in `case` is that of
    /// the section solved alone, bit for bit, solved here or kept.
    fn assert_as_alone(line: &Line, lib: &ohl_cables::Library, case: &WeatherCase) {
        for s in &line.sections {
            let alone = super::super::solve_one(line, s, lib, case);
            for _ in 0..2 {
                let ours = solved(line, s, lib, case);
                match (&ours, &alone) {
                    (Ok(a), Ok(b)) => {
                        assert_eq!(a.section, b.section);
                        assert_eq!(a.spans.len(), b.spans.len());
                        assert_eq!(
                            format!("{:?}", Ends::of(a).unwrap()),
                            format!("{:?}", Ends::of(b).unwrap())
                        );
                    }
                    _ => assert_eq!(
                        ours.map(|_| ()).unwrap_err().to_string(),
                        alone.as_ref().map(|_| ()).unwrap_err().to_string()
                    ),
                }
            }
        }
    }

    /// The solves kept are those of the sections alone, in every condition
    /// and by the ruling span, and everything that changes one is in its
    /// key: the line changed, the sections concerned are solved again.
    #[test]
    fn kept_sections_are_the_sections_solved_alone() {
        let lib = library();
        let mut line = crate::tests::example();
        line.condition_cases.creep = Some(still(-5.0));
        line.condition_cases.loads = vec![WeatherCase {
            wind_pressure: ohl_core::units::Stress::from_si(500.0),
            ..still(5.0)
        }];
        for calculation in [
            Calculation::INITIAL_FE,
            Calculation::CREEP_FE,
            Calculation::MAX_SAG_RS,
        ] {
            for s in &mut line.sections {
                s.calculation = calculation;
            }
            assert_as_alone(&line, &lib, &still(15.0));
            assert_as_alone(&line, &lib, &still(40.0));
            // Not still air: solved as it is.
            assert_as_alone(&line, &lib, &line.condition_cases.loads[0]);
        }
        for s in &mut line.sections {
            s.calculation = Calculation::CREEP_FE;
        }
        // The first jumper's end section and the structure it ends on.
        let end = line.jumpers[0].from.point().unwrap().clone();
        let at = line
            .sections
            .iter()
            .position(|s| s.points.contains(&end))
            .unwrap();
        let there = line
            .structures
            .iter()
            .position(|s| s.id == end.structure)
            .unwrap();
        let before = key_at(&line, &lib, at, &still(15.0));
        type Change = fn(&mut Line, usize, usize);
        let changes: [(&str, Change); 10] = [
            ("the jumper's sag, so its load", |l, _, _| {
                l.jumpers[0].sag = Some(1.7)
            }),
            ("the stringing", |l, s, _| {
                if let crate::Stringing::Tension { temperature, .. }
                | crate::Stringing::Sag { temperature, .. } = &mut l.sections[s].stringing
                {
                    *temperature += 5.0;
                }
            }),
            ("a wire point", |l, _, t| {
                for w in &mut l.structures[t].wires {
                    w.position[2] += 0.25;
                }
            }),
            ("the creep case", |l, _, _| {
                l.condition_cases.creep = Some(still(5.0))
            }),
            ("the insulators' stiffness", |l, _, _| {
                l.defaults.insulator_stiffness *= 0.5
            }),
            ("the loads per metre", |l, _, _| {
                l.solver.loads_per = crate::LoadsPer::Unstretched
            }),
            ("the blocks", |l, _, _| {
                l.solver.blocks = crate::InTheBlocks::EqualH
            }),
            ("the calculation", |l, s, _| {
                l.sections[s].calculation = Calculation::INITIAL_FE
            }),
            ("the bundle", |l, s, _| l.sections[s].bundle += 1),
            ("a reference state", |l, _, t| {
                let id = l.structures[t].id.clone();
                l.reference = Some(leaning(l, &id, [0.1, 0.0, 0.0]));
            }),
        ];
        for (what, change) in changes {
            let mut other = line.clone();
            change(&mut other, at, there);
            assert_as_alone(&other, &lib, &still(15.0));
            assert_ne!(key_at(&other, &lib, at, &still(15.0)), before, "{what}");
            // And back: the first again.
            assert_as_alone(&line, &lib, &still(15.0));
        }
        assert_ne!(key_at(&line, &lib, at, &still(15.5)), before);
    }

    /// A line solve in still air at its jumpers' temperature hands its
    /// sections on: each is found by a cut's key and is the section alone;
    /// one loaded otherwise (a jumper of another wire on its clamp) is not
    /// found. Nothing where no jumper is cut in the case, or where the cuts
    /// are kept.
    #[test]
    fn a_line_solve_hands_its_sections_on() {
        let mut lib = library();
        let file =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables/acsr-examples.ohlw");
        let text = std::fs::read_to_string(&file).unwrap();
        let same_data = text.replace("acsr-drake-26-7", "another-wire");
        lib.add_toml(Path::new("another.ohlw"), &same_data).unwrap();
        let budget = default_fe_budget();
        let line = crate::tests::example();
        let t = line.jumpers[0].temperature;
        let case = WeatherCase {
            name: "any name".into(),
            description: "text".into(),
            ..still(t)
        };
        let hand_on = |line: &Line| {
            forget();
            let noted = Noted::beyond(line, &case, &budget, 0).expect("a jumper is cut in it");
            let loads = crate::jumper::end_loads_of(line, &case, &lib);
            let coupling = Coupling {
                jumpers: Some((*loads).clone()),
                ..Coupling::default()
            };
            for s in &line.sections {
                let cable = cable_of(&lib, s).unwrap();
                let against = against_the_line(line, s);
                let shape =
                    solve_section_coupled_side(line, s, cable, &case, &budget, &coupling, against)
                        .unwrap();
                noted.keep(&lib, s, &loads, against, &shape);
            }
            (0..line.sections.len())
                .map(|k| recall(&key_at(line, &lib, k, &still(t)), &line.sections[k].id))
                .collect::<Vec<_>>()
        };
        let ends_on = |line: &Line, k: usize| {
            line.jumpers[0]
                .points()
                .any(|p| line.sections[k].points.contains(p))
        };
        let found = hand_on(&line);
        for (k, shape) in found.iter().enumerate() {
            assert_eq!(shape.is_some(), ends_on(&line, k), "section {k}");
            if let Some(shape) = shape {
                let alone =
                    super::super::solve_one(&line, &line.sections[k], &lib, &still(t)).unwrap();
                assert_eq!(Ends::of(shape), Ends::of(&alone), "section {k}");
            }
        }
        // The jumper on another wire than its sections: a section alone
        // takes the jumpers of its own wire only, the line's solve all.
        let mut other = line.clone();
        other.jumpers[0].cable = "another-wire".into();
        assert!(hand_on(&other).iter().all(Option::is_none));
        assert_as_alone(&other, &lib, &still(t));
        // When there is nothing to hand on.
        let none = |line: &Line, case: &WeatherCase, kept: usize| {
            Noted::beyond(line, case, &budget, kept).is_none()
        };
        assert!(!none(&line, &case, 0));
        assert!(none(&line, &case, line.jumpers.len()));
        assert!(none(&line, &still(t + 1.0), 0));
        let mut given = line.clone();
        for j in &mut given.jumpers {
            j.length = Some(5.0);
        }
        assert!(none(&given, &case, 0));
    }

    /// Only still air as the jumpers are cut in is still.
    #[test]
    fn still_air_alone_is_still() {
        use ohl_core::units::{Density, Length, Stress};
        use ohl_weather::WindSide;
        let plain = still(15.0);
        assert!(is_still(&plain));
        assert!(is_still(&WeatherCase {
            name: "other".into(),
            tags: vec!["clearance".into()],
            ambient_temperature: Some(Temperature::from_celsius(5.0)),
            ..plain.clone()
        }));
        for other in [
            WeatherCase {
                wind_pressure: Stress::from_si(1e-9),
                ..plain.clone()
            },
            WeatherCase {
                wind_pressure: Stress::from_si(-0.0),
                ..plain.clone()
            },
            WeatherCase {
                ice_thickness: Length::from_si(1e-6),
                ..plain.clone()
            },
            WeatherCase {
                ice_density: Some(Density::from_si(900.0)),
                ..plain.clone()
            },
            WeatherCase {
                wind_from: WindSide::Left,
                ..plain.clone()
            },
        ] {
            assert!(!is_still(&other), "{other:?}");
        }
    }

    /// What is kept stays within its bytes, the least recently used
    /// dropped first.
    #[test]
    fn the_sections_kept_stay_within_their_memory() {
        let ends = |n: usize| Ends {
            clamps: vec![[0.0; 3]; n].into(),
            spans: n - 1,
            wire: Box::new([[0.0; 3]; 4]),
        };
        let most = 100 * ends(10).bytes();
        let mut kept = Kept::default();
        for k in 0..1000_usize {
            // The first used again all the time: it stays.
            kept.get(&key(&[&0_usize]));
            kept.put(key(&[&k]), ends(2 + k % 17), most);
            let held: usize = kept.map.values().map(|(_, e)| e.bytes()).sum();
            assert_eq!(held, kept.bytes);
            assert!(held <= most, "{held} > {most}");
            assert!(kept.get(&key(&[&0_usize])).is_some(), "{k}");
            assert!(kept.get(&key(&[&k])).is_some(), "{k}");
        }
        assert!(kept.map.len() > 50);
        assert!(kept.get(&key(&[&500_usize])).is_none());
        // Put again: counted once.
        let held = kept.bytes;
        kept.put(key(&[&0_usize]), ends(2), most);
        assert_eq!(kept.bytes, held);
        // About 4 MB for a line of 9 713 sections of three spans.
        let line = 9_713 * ends(4).bytes();
        assert!((3_000_000..8_000_000).contains(&line), "{line}");
    }
}
