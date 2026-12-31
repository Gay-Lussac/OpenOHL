// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The conductor temperature of a line's sections for the current their
//! circuits carry (2026-11-04): per section, its phase current — given,
//! or its system's operating current from the line file
//! ([`ohl_line::electrical::System::current_a`]) — shared by the
//! subconductors of its bundle, and the steady temperature of one
//! subconductor at that share ([`crate::temperature`]) in each ambient
//! case. Earthed sections (earth wires, OPGW) carry no operating current
//! and get none. The formulas are those of [`crate::temperature`]; only
//! the current per subconductor is found here.
//!
//! **A section on routes of different parameters** (Criteria › Parameters per
//! route: the wire's default emissivity, absorptivity and roughness, the
//! ground's albedo) **or of different library sets** (another version of its
//! wire) is rated with the values of each of them ([`rated_as`], 2026-12-31; before,
//! a route's own default values were not read): the hottest temperature, the
//! lowest limit and the least ampacity are kept, named with the parameters
//! they are under. Where one of them gives no value the section has none: the
//! others' would not hold for it.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use ohl_cables::Library;
use ohl_line::{Defaults, Line};

use crate::{Ambient, Conductor, HeatBalance, Method};

/// Where a section's current comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Current {
    /// Each phase section's system's operating current (line file); a
    /// system without one: none.
    Line,
    /// This current, A rms per phase, in every phase section.
    Given(f64),
}

/// One section's steady temperature at its current.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionHeat {
    /// Section id.
    pub section: String,
    /// Its wire type: rated in several ways, the hottest's.
    pub cable: String,
    /// The parameters that is under, in words ([`RatedAs::under`]).
    pub under: Option<String>,
    /// Every way it was rated ([`rated_as`]), the one it is drawn with first;
    /// one for most sections.
    pub wires: Vec<RatedAs>,
    /// Subconductors.
    pub bundle: u32,
    /// The phase current, A rms, or why there is none (earthed, its
    /// system gives none).
    pub current: Result<f64, String>,
    /// Per ambient case: the heat balance of one subconductor at its
    /// steady temperature, or why there is none; rated in several ways the
    /// hottest in that case, none where one of them has none.
    pub cases: Vec<Result<HeatBalance, String>>,
}

impl SectionHeat {
    /// The current per subconductor, A.
    pub fn per_wire(&self) -> Option<f64> {
        self.current
            .as_ref()
            .ok()
            .map(|i| i / f64::from(self.bundle.max(1)))
    }

    /// The hottest ambient case: its index and the temperature, °C.
    pub fn hottest(&self) -> Option<(usize, f64)> {
        self.cases
            .iter()
            .enumerate()
            .filter_map(|(k, b)| b.as_ref().ok().map(|b| (k, b.temperature)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The temperature in ambient case `k`, °C.
    pub fn in_case(&self, k: usize) -> Option<f64> {
        self.cases.get(k)?.as_ref().ok().map(|b| b.temperature)
    }
}

/// One of the ways a section is rated: under one of the parameter sets its own
/// routes give.
#[derive(Debug, Clone, PartialEq)]
pub struct RatedAs {
    /// Its wire, as that set's library has it.
    pub wire: String,
    /// The set's place among the line's
    /// ([`ohl_line::parameters::ParameterSets::sets`]).
    pub set: usize,
    /// The set in words, "route B's parameters" (none: the section's routes
    /// give one alone).
    pub under: Option<String>,
    /// The set's default values: those of the wire where its type gives none.
    defaults: Defaults,
}

impl RatedAs {
    /// "AL1 under route B's parameters", the wire alone where there is one
    /// way.
    pub fn words(&self) -> String {
        named(&self.wire, self.under.as_deref())
    }

    /// What of the wire's surface it is rated with.
    fn surface(&self) -> [f64; 4] {
        let d = &self.defaults;
        [
            d.thermal_emissivity,
            d.thermal_absorptivity,
            d.thermal_albedo,
            d.thermal_roughness,
        ]
    }

    /// `e`, why there is no value, with the way it is of where there are
    /// several.
    pub(crate) fn said(&self, e: String) -> String {
        match self.under {
            Some(_) => format!("{}: {e}", self.words()),
            None => e,
        }
    }

    /// The conductor for the thermal rating (the default values where the
    /// wire type gives none), or why there is none.
    pub fn conductor(&self, library: &Library) -> Result<Conductor, String> {
        let c = (library.get(&self.wire))
            .ok_or_else(|| format!("wire type {} not in the library", self.wire))?;
        Conductor::from_cable(c)
            .map(|c| c.with_defaults(&self.defaults))
            .map_err(|e| e.to_string())
    }
}

/// A section's `wire`, with the parameters `under` which its values are where
/// it was rated in several ways: "AL1 under route B's parameters".
pub fn named(wire: &str, under: Option<&str>) -> String {
    match under {
        Some(set) => format!("{wire} under {set}"),
        None => wire.to_owned(),
    }
}

/// The ways each section of `line` is rated, in the line's order: under each
/// parameter set its own routes give, the one it is drawn with first; sets that
/// give the same wire and the same default values for its rating are one.
///
/// Expected cost: a pass over the sections; the line's parameter sets once
/// where its routes carry some.
pub fn rated_as(line: &Line) -> Vec<Vec<RatedAs>> {
    let libs = &line.route_libraries;
    if !line.has_route_parameters() {
        let one = |s: &ohl_line::Section| {
            vec![RatedAs {
                wire: match libs.has_wires() {
                    true => libs.wire_in(libs.own, &s.cable).to_owned(),
                    false => s.cable.clone(),
                },
                set: 0,
                under: None,
                defaults: line.defaults,
            }]
        };
        return line.sections.iter().map(one).collect();
    }
    let sets = line.parameter_sets();
    let words: Vec<String> = (0..sets.sets.len()).map(|i| sets.words(i)).collect();
    (line.sections.iter().zip(&sets.own))
        .map(|(s, own)| {
            let way = |&i: &usize| {
                let of = &sets.sets[i].0;
                RatedAs {
                    wire: libs.wire_in(of.library, &s.cable).to_owned(),
                    set: i,
                    under: (own.len() > 1).then(|| words[i].clone()),
                    defaults: of.defaults,
                }
            };
            let mut each: Vec<RatedAs> = Vec::with_capacity(own.len());
            for way in own.iter().map(way) {
                let same = |r: &RatedAs| r.wire == way.wire && r.surface() == way.surface();
                if !each.iter().any(same) {
                    each.push(way);
                }
            }
            if let [one] = each.as_mut_slice() {
                one.under = None;
            }
            each
        })
        .collect()
}

/// `line` as sections of it are read: `set` none, every one with its wire as
/// the set it is drawn with has it; else those of `on` with that set's version
/// of their wire. (Solved with the parameters they are drawn with either way.)
pub(crate) struct Reading<'a> {
    pub line: Cow<'a, Line>,
    pub set: Option<usize>,
    on: BTreeSet<String>,
}

impl Reading<'_> {
    /// Whether section `id` is solved on it.
    pub fn takes(&self, id: &str) -> bool {
        self.set.is_none() || self.on.contains(id)
    }

    /// Of the ways `each` its section is rated, the one this is.
    pub fn way<'r>(&self, each: &'r [RatedAs]) -> Option<&'r RatedAs> {
        match self.set {
            Some(i) => each.iter().find(|r| r.set == i),
            None => each.first(),
        }
    }
}

/// Of the ways `each` a section is rated, those with a version of its wire that
/// none before them has: each is a solve of its own.
fn of_other_wires(each: &[RatedAs]) -> impl Iterator<Item = &RatedAs> {
    let new = |k: &usize| each[..*k].iter().all(|r| r.wire != each[*k].wire);
    (1..each.len()).filter(new).map(|k| &each[k])
}

/// The lines the sections of `line` (those in `only`; none: every one) are
/// solved on: one, borrowed, for a line whose routes hold one version of each
/// wire; else one more per set that has another.
pub(crate) fn readings<'a>(line: &'a Line, only: Option<&BTreeSet<String>>) -> Vec<Reading<'a>> {
    let mut wires: BTreeMap<usize, BTreeMap<String, String>> = BTreeMap::new();
    for (s, each) in line.sections.iter().zip(rated_as(line)) {
        if only.is_none_or(|o| o.contains(&s.id)) {
            for way in of_other_wires(&each) {
                let of = wires.entry(way.set).or_default();
                of.insert(s.id.clone(), way.wire.clone());
            }
        }
    }
    let first = line.reading_wires();
    let others = wires.into_iter().map(|(set, of)| {
        let mut read = Line::clone(&first);
        for s in &mut read.sections {
            if let Some(w) = of.get(&s.id) {
                s.cable.clone_from(w);
            }
        }
        Reading {
            line: Cow::Owned(read),
            set: Some(set),
            on: of.into_keys().collect(),
        }
    });
    let mut out: Vec<Reading<'a>> = others.collect();
    out.insert(
        0,
        Reading {
            line: first,
            set: None,
            on: BTreeSet::new(),
        },
    );
    out
}

/// How many times the sections of `line` (of `only` when given) are solved at a
/// temperature: once, and once more per further version of their wire.
pub fn ratings(line: &Line, only: Option<&BTreeSet<String>>) -> usize {
    let on = |s: &&ohl_line::Section| only.is_none_or(|o| o.contains(&s.id));
    let more: usize = if line.has_route_parameters() {
        (line.sections.iter().zip(rated_as(line)))
            .filter(|(s, _)| on(s))
            .map(|(_, each)| of_other_wires(&each).count())
            .sum()
    } else {
        0
    };
    line.sections.iter().filter(on).count() + more
}

/// That sections of `line` are rated in several ways ([`rated_as`]), naming
/// them; none where no section is.
fn ways_note(line: &Line) -> Option<String> {
    if !line.has_route_parameters() {
        return None;
    }
    let ways = rated_as(line);
    let several: Vec<_> = (line.sections.iter().zip(&ways))
        .filter(|(_, each)| each.len() > 1)
        .collect();
    let mut named: Vec<String> = (several.iter().take(10))
        .map(|(s, each)| {
            let each: Vec<String> = each.iter().map(RatedAs::words).collect();
            format!("{}: {}", s.id, each.join(", "))
        })
        .collect();
    if several.len() > named.len() {
        named.push("…".to_owned());
    }
    (!several.is_empty()).then(|| {
        format!(
            "Parameters per route: {} section(s) on routes of different parameters or library \
             sets are rated with the default values (emissivity, absorptivity, roughness) and the \
             version of their wire of each; the hottest temperature, the lowest limit and the \
             least ampacity are kept, with whose they are: {}",
            several.len(),
            named.join("; ")
        )
    })
}

/// The conductors of a section, one per way it is rated.
#[derive(Debug, Clone, PartialEq)]
pub struct Conductors(Vec<(Option<String>, Conductor)>);

/// The conductors of the ways `each` a section is rated ([`rated_as`]); where
/// one has none: why, naming it.
pub fn conductors_of(library: &Library, each: &[RatedAs]) -> Result<Conductors, String> {
    let of = |r: &RatedAs| match r.conductor(library) {
        Ok(c) => Ok((r.under.is_some().then(|| r.words()), c)),
        Err(e) => Err(r.said(e)),
    };
    each.iter()
        .map(of)
        .collect::<Result<_, _>>()
        .map(Conductors)
}

impl Conductors {
    /// The least ampacity of one subconductor at temperature `t`, °C, in `a`,
    /// and the way it is of, in words (none: there is one).
    pub fn ampacity(
        &self,
        method: Method,
        a: &Ambient,
        t: f64,
    ) -> Result<(HeatBalance, Option<&str>), String> {
        let mut least: Option<(HeatBalance, Option<&str>)> = None;
        for (words, c) in &self.0 {
            let words = words.as_deref();
            let b = crate::ampacity(method, c, a, t).map_err(|e| match words {
                Some(w) => format!("{w}: {e}"),
                None => e.to_string(),
            })?;
            if least.as_ref().is_none_or(|(l, _)| b.current < l.current) {
                least = Some((b, words));
            }
        }
        least.ok_or_else(|| "no wire".to_owned())
    }
}

/// The steady temperature of each section of `line` (those in `only`;
/// `None`: every one) carrying `current` in each of the `ambient` cases,
/// by `method`. Microseconds per section and case.
pub fn section_temperatures(
    line: &Line,
    library: &Library,
    method: Method,
    ambient: &[Ambient],
    current: Current,
    only: Option<&BTreeSet<String>>,
) -> Vec<SectionHeat> {
    let phases = line.section_phases().unwrap_or_default();
    (line.sections.iter().zip(rated_as(line)))
        .filter(|(s, _)| only.is_none_or(|o| o.contains(&s.id)))
        .filter_map(|(s, wires)| {
            let system = phases.get(&s.id).copied().flatten().map(|(k, _)| k);
            let current = match (system, current) {
                (None, _) => Err("earthed: no operating current".to_owned()),
                (Some(_), Current::Given(i)) => Ok(i),
                (Some(k), Current::Line) => line.systems[k].current_a.ok_or_else(|| {
                    format!(
                        "system {} gives no operating current (Project › Sections › Electrical systems, \"A\")",
                        line.systems[k].id
                    )
                }),
            };
            let bundle = s.bundle.max(1);
            let one = |way: &RatedAs| {
                let conductor = way.conductor(library);
                let in_case = |a: &Ambient| {
                    let i = current.as_ref().map_err(Clone::clone)?;
                    let c = conductor.as_ref().map_err(|e| way.said(e.clone()))?;
                    let budget = crate::default_steady_budget();
                    crate::temperature(method, c, a, i / f64::from(bundle), &budget)
                        .map_err(|e| way.said(e.to_string()))
                };
                SectionHeat {
                    section: s.id.clone(),
                    cable: way.wire.clone(),
                    under: way.under.clone(),
                    wires: Vec::new(),
                    bundle,
                    current: current.clone(),
                    cases: ambient.iter().map(in_case).collect(),
                }
            };
            let heat = wires.iter().map(one).reduce(SectionHeat::or_hotter)?;
            Some(SectionHeat { wires, ..heat })
        })
        .collect()
}

impl SectionHeat {
    /// This, or `other`, the same section rated in another way: per case the
    /// hotter, none where one of them has none.
    fn or_hotter(mut self, other: SectionHeat) -> Self {
        if other.hottest().map(|x| x.1) > self.hottest().map(|x| x.1) {
            self.cable = other.cable;
            self.under = other.under;
        }
        for (mine, theirs) in self.cases.iter_mut().zip(other.cases) {
            let colder = match (&*mine, &theirs) {
                (Err(_), _) => false,
                (Ok(a), Ok(b)) => b.temperature > a.temperature,
                (Ok(_), Err(_)) => true,
            };
            if colder {
                *mine = theirs;
            }
        }
        self
    }
}

/// What the thermal results of `line` leave out, not on the safe side
/// (2026-11-08): for the sections carrying current, one uniform
/// temperature in the conductor and along the section; for those of
/// steel-cored conductors (ACSR, ACSS), the core's magnetic heating
/// beyond what the AC resistance holds; the bimetallic wire types
/// modelled as a bird cage or with a compression limit
/// ([`ohl_line::bimetallic_notes`], 2026-11-11: their hot sag is not the
/// largest of the models). Empty: no section carries current.
pub fn not_safe_notes(line: &Line, library: &Library) -> Vec<String> {
    let potentials = line.potentials().unwrap_or_default();
    let live: Vec<&ohl_line::Section> = line
        .sections
        .iter()
        .filter(|s| potentials.get(&s.id).is_some_and(Option::is_some))
        .collect();
    if live.is_empty() {
        return Vec::new();
    }
    let mut notes = vec![
        "NOT ON THE SAFE SIDE: one uniform temperature in the conductor — at a high current \
         its core runs hotter than its surface and the sag is larger than at the temperature \
         given; not modelled yet: keep a margin on the hot sag"
            .to_owned(),
        "NOT ON THE SAFE SIDE: the same temperature along each section — a span sheltered from \
         the wind runs hotter and sags more; give a weather case with less wind for such spans"
            .to_owned(),
    ];
    let steel_cored = |wire: &String| {
        library.get(wire).is_some_and(|c| {
            matches!(
                c.kind,
                ohl_cables::CableKind::Acsr | ohl_cables::CableKind::Acss
            )
        })
    };
    let live: BTreeSet<&str> = live.iter().map(|s| s.id.as_str()).collect();
    // (Under any version of its wire.)
    let steel: BTreeSet<&str> = (line.sections.iter())
        .zip(&line.route_wires().section_each)
        .filter(|(s, each)| live.contains(s.id.as_str()) && each.iter().any(steel_cored))
        .map(|(s, _)| s.id.as_str())
        .collect();
    if !steel.is_empty() {
        let mut first: Vec<&str> = steel.iter().copied().take(10).collect();
        if steel.len() > 10 {
            first.push("…");
        }
        notes.push(format!(
            "NOT ON THE SAFE SIDE: the steel core's magnetic heating beyond what the AC \
             resistance holds not counted, so the conductor can run hotter than computed ({} \
             section(s) of steel-cored conductors: {}); give an AC resistance that holds it \
             (the maker's data)",
            steel.len(),
            first.join(", ")
        ));
    }
    // Bimetallic wires modelled otherwise than with the outer strands in
    // compression without limit: their hot sag is not the largest of the
    // models (roadmap O22 item 1).
    notes.extend(
        ohl_line::bimetallic_notes(line, library)
            .into_iter()
            .filter(|n| n.starts_with("NOT ON THE SAFE SIDE: ")),
    );
    notes.extend(ways_note(line));
    notes
}

/// The note of the ambient cases `ambient` lower than the line `line` they
/// are used for by more than 100 m: thinner air cools less, and an ambient
/// case without an elevation is computed at sea level.
pub fn elevation_note(line: &Line, ambient: &[crate::Ambient]) -> Option<String> {
    let highest = line
        .structures
        .iter()
        .map(|s| s.position[2])
        .fold(f64::NEG_INFINITY, f64::max);
    let low: Vec<String> = ambient
        .iter()
        .filter(|a| highest - a.elevation > 100.0)
        .map(|a| format!("\"{}\" ({:.0} m)", a.name, a.elevation))
        .collect();
    (!low.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE: ambient case(s) {} computed lower than the line's highest \
             structure ({highest:.0} m): thinner air cools less (at 1500 m the ampacity is about \
             6 % smaller than at 0 m, the wire some 5 °C hotter). Safe: `elevation` in the \
             ambient case, the line's highest",
            low.join(", ")
        )
    })
}

/// [`not_safe_notes`] for one wire type rated alone: its uniform
/// temperature, and the steel core's magnetic heating when it is
/// steel-cored (ACSR, ACSS).
pub fn cable_notes(cable: &ohl_cables::Cable) -> Vec<String> {
    let mut notes = vec![
        "NOT ON THE SAFE SIDE: one uniform temperature in the conductor — at a high current \
         its core runs hotter than its surface and the sag is larger than at the temperature \
         given; not modelled yet: keep a margin on the hot sag"
            .to_owned(),
    ];
    if matches!(
        cable.kind,
        ohl_cables::CableKind::Acsr | ohl_cables::CableKind::Acss
    ) {
        notes.push(
            "NOT ON THE SAFE SIDE: the steel core's magnetic heating beyond what the AC \
             resistance holds not counted, so the conductor can run hotter than computed; give \
             an AC resistance that holds it (the maker's data)"
                .to_owned(),
        );
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// Ambient cases at sea level on a line 1500 m up are said, with the
    /// line's height given they are not.
    #[test]
    fn an_ambient_case_far_below_the_line_is_said() {
        let ex = root().join("examples/synthetic-line");
        let mut line = Line::load(&ex.join("synthetic-line.ohl.json")).unwrap();
        let mut ambient = crate::AmbientCases::load(&ex.join("thermal-ambient.ohlta"))
            .unwrap()
            .cases;
        for a in &mut ambient {
            a.elevation = 0.0;
        }
        let top = |line: &Line| {
            let z = line.structures.iter().map(|s| s.position[2]);
            z.fold(f64::NEG_INFINITY, f64::max)
        };
        let up = 1500.0 - top(&line);
        for s in &mut line.structures {
            s.position[2] += up;
        }
        let said = elevation_note(&line, &ambient).unwrap();
        assert!(said.starts_with("NOT ON THE SAFE SIDE"), "{said}");
        assert!(
            said.contains(&ambient[0].name) && said.contains("1500 m"),
            "{said}"
        );
        for a in &mut ambient {
            a.elevation = 1450.0;
        }
        assert_eq!(elevation_note(&line, &ambient), None);
    }

    #[test]
    fn the_line_current_or_a_given_one() {
        let ex = root().join("examples/synthetic-line");
        let mut line = Line::load(&ex.join("synthetic-line.ohl.json")).unwrap();
        let library = Library::load(&root().join("libraries/cables")).unwrap();
        let ambient = crate::AmbientCases::load(&ex.join("thermal-ambient.ohlta"))
            .unwrap()
            .cases;
        // No current in the line: none, said why.
        let none = section_temperatures(
            &line,
            &library,
            Method::Ieee738,
            &ambient,
            Current::Line,
            None,
        );
        assert_eq!(none.len(), line.sections.len());
        assert!(
            none.iter()
                .all(|s| s.current.is_err() && s.hottest().is_none())
        );
        // The system's current: every phase section, every case.
        line.systems[0].current_a = Some(900.0);
        let from_line = section_temperatures(
            &line,
            &library,
            Method::Ieee738,
            &ambient,
            Current::Line,
            None,
        );
        let given = section_temperatures(
            &line,
            &library,
            Method::Ieee738,
            &ambient,
            Current::Given(900.0),
            None,
        );
        assert_eq!(from_line, given);
        let s1 = &from_line[0];
        assert_eq!(s1.current, Ok(900.0));
        let (k, t) = s1.hottest().unwrap();
        // The same as the conductor alone at 900 A per subconductor.
        let c = s1.wires[0].conductor(&library).unwrap();
        let b = crate::temperature(
            Method::Ieee738,
            &c,
            &ambient[k],
            900.0 / f64::from(s1.bundle),
            &crate::default_steady_budget(),
        )
        .unwrap();
        assert!((b.temperature - t).abs() < 1e-9);
        // The hottest is the hottest.
        assert!(s1.cases.iter().flatten().all(|b| b.temperature <= t));
        // A bundle of two shares it: cooler.
        line.sections[0].bundle = 2;
        let two = section_temperatures(
            &line,
            &library,
            Method::Ieee738,
            &ambient,
            Current::Given(900.0),
            None,
        );
        assert_eq!(two[0].per_wire(), Some(450.0));
        assert!(two[0].hottest().unwrap().1 < t);
        // Only some sections.
        let only: BTreeSet<String> = ["S2".to_owned()].into();
        let one = section_temperatures(
            &line,
            &library,
            Method::Ieee738,
            &ambient,
            Current::Line,
            Some(&only),
        );
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].section, "S2");
    }
}
