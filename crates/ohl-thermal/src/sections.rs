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
//! **A section on routes whose library sets hold different versions of its
//! wire** is rated as each of them ([`readings`], 2026-12-26): the hottest
//! temperature, the lowest limit and the least ampacity are kept, named with
//! the version they are of. One that cannot be rated leaves the section
//! without a value: the others' would not hold for it.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use ohl_cables::Library;
use ohl_line::Line;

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
    /// Its wire type: of several versions, the hottest's.
    pub cable: String,
    /// Every version of its wire it was rated as ([`readings`]), its
    /// governing route's first; one for most sections.
    pub wires: Vec<String>,
    /// Subconductors.
    pub bundle: u32,
    /// The phase current, A rms, or why there is none (earthed, its
    /// system gives none).
    pub current: Result<f64, String>,
    /// Per ambient case: the heat balance of one subconductor at its
    /// steady temperature, or why there is none; of several versions of its
    /// wire the hottest's in that case, none where one of them has none.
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

/// The conductor of wire type `cable` for the thermal rating (the line's
/// default values where the wire type gives none), or why there is none.
pub fn conductor_of(line: &Line, library: &Library, cable: &str) -> Result<Conductor, String> {
    let c = library
        .get(cable)
        .ok_or_else(|| format!("wire type {cable} not in the library"))?;
    Conductor::from_cable(c)
        .map(|c| c.with_defaults(&line.defaults))
        .map_err(|e| e.to_string())
}

/// `line` as its sections' wires are read ([`Line::reading_wires`]), and the
/// sections it is for: first each section's wire under its governing set
/// (`None`: every section), then, for the sections on routes whose sets hold
/// further versions of their wire ([`Line::sections_of_several_wires`]), each
/// of those. One reading, borrowed, for a line without any.
pub(crate) fn readings(line: &Line) -> Vec<(Cow<'_, Line>, Option<BTreeSet<String>>)> {
    let first = line.reading_wires();
    let several = line.sections_of_several_wires();
    let most = several
        .iter()
        .map(|(_, each)| each.len())
        .max()
        .unwrap_or(1);
    let mut out = vec![(first, None)];
    for n in 1..most {
        let nth: BTreeMap<String, String> = (several.iter())
            .filter_map(|(s, each)| Some((s.clone(), each.get(n)?.clone())))
            .collect();
        let read = with_wires(&out[0].0, &nth).into_owned();
        out.push((Cow::Owned(read), Some(nth.into_keys().collect())));
    }
    out
}

/// `line` with the wires `wires` (section id → wire id) on their sections, as
/// one of its readings has them ([`Line::reading_wires`]); borrowed where they
/// are its own.
pub fn with_wires<'a>(line: &'a Line, wires: &BTreeMap<String, String>) -> Cow<'a, Line> {
    let other = |s: &ohl_line::Section| wires.get(&s.id).filter(|w| **w != s.cable);
    if line.sections.iter().all(|s| other(s).is_none()) {
        return Cow::Borrowed(line);
    }
    let mut out = line.clone();
    for s in &mut out.sections {
        if let Some(w) = other(s).cloned() {
            s.cable = w;
        }
    }
    Cow::Owned(out)
}

/// How many times the sections of `line` (of `only` when given) are rated:
/// once, those of several versions of their wire once each ([`readings`]).
pub fn ratings(line: &Line, only: Option<&BTreeSet<String>>) -> usize {
    let on = |id: &str| only.is_none_or(|o| o.contains(id));
    let more = line.sections_of_several_wires().into_iter();
    line.sections.iter().filter(|s| on(&s.id)).count()
        + (more.filter(|(id, _)| on(id)))
            .map(|(_, each)| each.len() - 1)
            .sum::<usize>()
}

/// That sections of `line` are rated as several versions of their wire
/// ([`readings`]), naming them; none where no section is.
fn versions_note(line: &Line) -> Option<String> {
    let several = line.sections_of_several_wires();
    let mut named: Vec<String> = (several.iter().take(10))
        .map(|(s, each)| {
            let each: Vec<String> = each.iter().map(|w| version_words(line, w)).collect();
            format!("{s}: {}", each.join(", "))
        })
        .collect();
    if several.len() > named.len() {
        named.push("…".to_owned());
    }
    (!several.is_empty()).then(|| {
        format!(
            "Library sets per route: {} section(s) on routes whose sets hold different versions of \
             their wire are rated as each of them; the hottest temperature, the lowest limit and \
             the least ampacity are kept, and the wire type listed is the version they are of: {}",
            several.len(),
            named.join("; ")
        )
    })
}

/// Version `wire` of a section's wire in words, with whose it is: "AL1__0123
/// (the library set of route B)".
pub fn version_words(line: &Line, wire: &str) -> String {
    let libs = &line.route_libraries;
    let holds = |s: &ohl_line::route_libraries::RouteLibrary| {
        (s.entries.get("cables")).is_some_and(|m| m.values().any(|w| w == wire))
    };
    let k = libs.sets.iter().position(holds).map_or(0, |k| k + 1);
    format!("{wire} ({})", libs.words(k))
}

/// The conductors of a section's wire, one per version of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Conductors(Vec<(String, Conductor)>);

/// The conductors of the versions `wires` of a section's wire
/// ([`conductor_of`]); one that has none: why, naming it.
pub fn conductors_of(
    line: &Line,
    library: &Library,
    wires: &[String],
) -> Result<Conductors, String> {
    let of = |w: &String| {
        if wires.len() == 1 {
            return Ok((String::new(), conductor_of(line, library, w)?));
        }
        let words = version_words(line, w);
        match conductor_of(line, library, w) {
            Ok(c) => Ok((words, c)),
            Err(e) => Err(format!("{words}: {e}")),
        }
    };
    wires
        .iter()
        .map(of)
        .collect::<Result<_, _>>()
        .map(Conductors)
}

impl Conductors {
    /// The least ampacity of one subconductor at temperature `t`, °C, in `a`,
    /// and the version it is of, in words (none: there is one).
    pub fn ampacity(
        &self,
        method: Method,
        a: &Ambient,
        t: f64,
    ) -> Result<(HeatBalance, Option<&str>), String> {
        let mut least: Option<(HeatBalance, Option<&str>)> = None;
        for (words, c) in &self.0 {
            let words = (!words.is_empty()).then_some(words.as_str());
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
    let readings = readings(line);
    let of = |k: usize| {
        let (read, on): &(Cow<Line>, _) = &readings[k];
        let both = on.as_ref().map(|on| match only {
            Some(only) => on & only,
            None => on.clone(),
        });
        temperatures_read(
            read,
            library,
            method,
            ambient,
            current,
            both.as_ref().or(only),
        )
    };
    let mut out = of(0);
    for k in 1..readings.len() {
        let more = of(k);
        let mut place = 0;
        for h in more {
            // (In the line's order, as the first reading's.)
            while out[place].section != h.section {
                place += 1;
            }
            out[place].or_hotter(line, h);
            place += 1;
        }
    }
    out
}

impl SectionHeat {
    /// This, or `other`, the same section as another version of its wire: per
    /// case the hotter, none where one of them has none.
    fn or_hotter(&mut self, line: &Line, other: SectionHeat) {
        // (Why the first version has none, naming it as the others are.)
        if self.wires.len() == 1 && self.current.is_ok() {
            let words = version_words(line, &self.cable);
            for e in self.cases.iter_mut().filter_map(|c| c.as_mut().err()) {
                *e = format!("{words}: {e}");
            }
        }
        if other.hottest().map(|x| x.1) > self.hottest().map(|x| x.1) {
            self.cable.clone_from(&other.cable);
        }
        for (mine, theirs) in self.cases.iter_mut().zip(other.cases) {
            match (&*mine, theirs) {
                (Err(_), _) => {}
                (Ok(a), Ok(b)) => {
                    if b.temperature > a.temperature {
                        *mine = Ok(b);
                    }
                }
                (Ok(_), Err(e)) => {
                    *mine = Err(format!("{}: {e}", version_words(line, &other.cable)));
                }
            }
        }
        self.wires.extend(other.wires);
    }
}

/// [`section_temperatures`] of a line as its wires are read.
fn temperatures_read(
    line: &Line,
    library: &Library,
    method: Method,
    ambient: &[Ambient],
    current: Current,
    only: Option<&BTreeSet<String>>,
) -> Vec<SectionHeat> {
    let phases = line.section_phases().unwrap_or_default();
    line.sections
        .iter()
        .filter(|s| only.is_none_or(|o| o.contains(&s.id)))
        .map(|s| {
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
            let conductor = conductor_of(line, library, &s.cable);
            let cases = ambient
                .iter()
                .map(|a| {
                    let i = current.as_ref().map_err(Clone::clone)?;
                    let c = conductor.as_ref().map_err(Clone::clone)?;
                    crate::temperature(
                        method,
                        c,
                        a,
                        i / f64::from(bundle),
                        &crate::default_steady_budget(),
                    )
                    .map_err(|e| e.to_string())
                })
                .collect();
            SectionHeat {
                section: s.id.clone(),
                cable: s.cable.clone(),
                wires: vec![s.cable.clone()],
                bundle,
                current,
                cases,
            }
        })
        .collect()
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
    notes.extend(versions_note(line));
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
        let c = conductor_of(&line, &library, &s1.cable).unwrap();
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
