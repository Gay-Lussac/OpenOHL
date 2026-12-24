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

use std::collections::BTreeSet;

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
    /// Its wire type.
    pub cable: String,
    /// Subconductors.
    pub bundle: u32,
    /// The phase current, A rms, or why there is none (earthed, its
    /// system gives none).
    pub current: Result<f64, String>,
    /// Per ambient case: the heat balance of one subconductor at its
    /// steady temperature, or why there is none.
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
    // C3's question 24: each section's wire as its route's library set
    // reads it ([`ohl_line::Line::reading_wires`]).
    let read = line.reading_wires();
    let line = &*read;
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
    let mut notes = not_safe_notes_read(&line.reading_wires(), library);
    // C3's question 24: sections on routes whose library sets hold
    // different versions of their wire, rated under the governing one.
    notes.extend(line.route_wire_note("the thermal ratings"));
    notes
}

/// [`not_safe_notes`] of a line as its readers read it.
fn not_safe_notes_read(line: &Line, library: &Library) -> Vec<String> {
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
    let steel: BTreeSet<&str> = live
        .iter()
        .filter(|s| {
            library.get(&s.cable).is_some_and(|c| {
                matches!(
                    c.kind,
                    ohl_cables::CableKind::Acsr | ohl_cables::CableKind::Acss
                )
            })
        })
        .map(|s| s.id.as_str())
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
