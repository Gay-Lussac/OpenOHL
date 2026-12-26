// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **What a line gives its placed structures, computed from a copy of it**
//! ([`LineInputs`]; moved here from OHL-Design 2026-12-23, unchanged): the
//! desktop application fills it from the line it has open, the headless tool
//! from files ([`LineInputs::load`]). One computation, so that the load
//! cases made for a structure are the same on every way.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ohl_line::Line;
use ohl_line::solve::flexible::CalculationLevel;
use ohl_structure_loads::{PlacedFoundation, PlacedLink, PlacedValues};
use ohl_structures::StructureLibrary;
use ohl_weather::{WeatherCase, WindSide};
use serde::{Deserialize, Serialize};

use crate::{SectionLibrary, StructureCaseLoads};

/// Why a line without load cases sends no values. It begins with
/// [`ohl_structure_loads::NO_LOAD_CASE_FILE`]: OHL-Structure then says
/// plainly that the project has no load cases.
pub const NO_CASES: &str = "no load case file: add load cases in Project › Structures › Load \
    cases… (or from a design-code plugin: Project › Criteria › Design code…); each structure takes \
    those of its groups (Project › Structures › Load cases per group…)";

/// A copy of the line, its cables, weather and load cases.
pub struct LineInputs {
    /// The line, its structures merged with their types.
    pub line: Line,
    /// Its wires.
    pub library: ohl_cables::Library,
    /// Its weather cases, as the desktop application takes them
    /// ([`from_the_right`]).
    pub weather: Vec<WeatherCase>,
    /// The line's load case library: its cases go to the placed
    /// structures (each those of its groups).
    pub load_cases: Vec<ohl_loads::LoadCase>,
    /// Every case with the structures' local conditions, as the line's
    /// check with **Use local conditions** ticked (decision 3 of
    /// 2026-11-14; [`crate::StructureCases::with_local`]).
    pub local: bool,
    /// The placed structures' own links that differ from their types'
    /// ([`placed_links`]), by structure id.
    pub links: HashMap<String, Vec<PlacedLink>>,
    /// What the placed structures stand on, as the line says it, by
    /// structure id.
    pub foundations: HashMap<String, PlacedFoundation>,
    /// Solved at calculation level 3 or 4 (the line's setting, or the
    /// Structure loads window's): the level, the structure types and the
    /// models' sections. None: rigid.
    pub level: Option<(CalculationLevel, StructureLibrary, SectionLibrary)>,
}

impl LineInputs {
    /// The structures' loads in the cases the line sends to them: the
    /// load case library's cases (each structure takes those of its
    /// groups in [`LineInputs::placed_values`]) — as Checks › Structure
    /// loads computes them (seconds for a long line: one solve per case and
    /// section). Err: no case to send (no load case library).
    pub fn compute(&self) -> Result<StructureCaseLoads, String> {
        self.compute_within(&ohl_loads::default_budget())
    }

    /// [`LineInputs::compute`] within `budget` (one with a cancel token can be
    /// stopped: what it gives then is not all of it).
    pub fn compute_within(
        &self,
        budget: &ohl_core::budget::Budget,
    ) -> Result<StructureCaseLoads, String> {
        let mut cases =
            crate::structure_cases(&self.weather, &self.load_cases).with_local(self.local);
        if let Some((level, types, sections)) = &self.level {
            cases = cases.at_level(*level, types.clone(), sections.clone());
        }
        if cases.is_empty() {
            return Err(NO_CASES.into());
        }
        crate::structure_case_loads(&self.line, &self.library, cases, budget)
    }

    /// The values of structure `structure` from the line's `loads`: what
    /// its line-values file says, not written.
    pub fn placed_values(
        &self,
        loads: &StructureCaseLoads,
        structure: &str,
        line_name: &str,
    ) -> PlacedValues {
        self.with_own(crate::placed_values_with(
            loads, &self.line, structure, line_name,
        ))
    }

    /// [`LineInputs::placed_values`] without the other places of its type.
    pub(crate) fn place_alone(
        &self,
        loads: &StructureCaseLoads,
        structure: &str,
        line_name: &str,
    ) -> PlacedValues {
        let v = crate::values_with(loads, &self.line, structure, line_name, false);
        self.with_own(v)
    }

    /// `v` with the structure's own links and what it stands on.
    fn with_own(&self, mut v: PlacedValues) -> PlacedValues {
        let structure = v.structure.as_str();
        if let Some(l) = self.links.get(structure) {
            v.links.clone_from(l);
        }
        v.foundation = self.foundations.get(structure).cloned();
        v
    }
}

/// The files of a line, for a program without the line open.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineFiles {
    /// The line (`.ohl.json`).
    pub line: PathBuf,
    /// Its name.
    pub name: String,
    /// The wire library (a file or a folder).
    pub cables: PathBuf,
    /// The folder of the structure types.
    pub structures: PathBuf,
    /// The folder of the insulator assemblies.
    pub insulators: PathBuf,
    /// The cross-sections (a file or a folder; none: the types' own).
    #[serde(default)]
    pub sections: Option<PathBuf>,
    /// The weather cases (`.ohlwc`).
    pub weather: PathBuf,
    /// The load cases (`.ohllc`).
    pub load_cases: PathBuf,
    /// With the structures' local conditions.
    #[serde(default)]
    pub local: bool,
}

/// A line read from its files.
pub struct ReadLine {
    /// What its structures' values are computed from.
    pub inputs: LineInputs,
    /// Its structure types.
    pub types: StructureLibrary,
    /// The cross-sections.
    pub sections: SectionLibrary,
    /// What applies to all of it (the state its structures are taken in).
    pub notes: Vec<String>,
}

impl LineInputs {
    /// Reads `f`: the line as the desktop application takes it when it
    /// opens it, solved at the line's calculation level.
    pub fn load(f: &LineFiles) -> Result<ReadLine, String> {
        let stored = Line::load(&f.line).map_err(|e| e.to_string())?;
        let types = StructureLibrary::load_dir(&f.structures).map_err(|e| e.to_string())?;
        let insulators =
            ohl_structures::InsulatorLibrary::load_dir(&f.insulators).map_err(|e| e.to_string())?;
        let library = ohl_cables::Library::load(&f.cables).map_err(|e| e.to_string())?;
        let sections = match &f.sections {
            Some(p) => {
                crate::section_library(p).map_err(|e| format!("the cross-section library: {e}"))?
            }
            None => SectionLibrary::default(),
        };
        let weather = ohl_weather::WeatherCases::load(&f.weather)?.cases;
        let load_cases = ohl_loads::LoadCases::load(&f.load_cases)?.cases;
        let mut line = stored
            .resolve(&types, &insulators)
            .map_err(|e| e.to_string())?;
        line.set_weather_cases(&weather);
        let weather: Vec<WeatherCase> = weather.into_iter().map(from_the_right).collect();
        if line.reference.is_some() || line.has_foot_movements() {
            ohl_loads::reference::check_reference(&mut line, &library, &types, &sections, &weather);
        }
        let level = line.solver.structures.level();
        let mut notes: Vec<String> = line.reference_note().into_iter().collect();
        notes.push(solved_words(level, f.local));
        Ok(ReadLine {
            inputs: Self {
                links: placed_links(&stored, &line, &types),
                // (For the load cases only: no load comes from them.)
                foundations: HashMap::new(),
                library,
                weather,
                load_cases,
                local: f.local,
                level: (level.flexible()).then(|| (level, types.clone(), sections.clone())),
                line,
            },
            types,
            sections,
            notes,
        })
    }
}

/// How the wires' forces are solved, in the words of the report.
pub fn solved_words(level: CalculationLevel, local: bool) -> String {
    format!(
        "The wires' forces are solved with {}, {} the structures' local conditions.",
        ohl_line::StructuresInSolve::of_level(level).describe(),
        if local { "with" } else { "without" }
    )
}

/// `case` as the desktop application takes it: the wind of a case without a
/// direction of its own from the right, of one with a direction from that
/// direction, whatever side an old file names (the checks add the other side
/// themselves).
pub fn from_the_right(mut case: WeatherCase) -> WeatherCase {
    let as_given = match case.own_side() {
        Some(own) => case.wind_from == own,
        None => case.wind_from == WindSide::Right,
    };
    if as_given {
        return case;
    }
    match case.wind_direction {
        Some(d) if d.across_side().is_some() => case.wind_from = case.wind_from.opposite(),
        Some(d) => {
            case.wind_direction = Some(d.mirrored());
            case.wind_from = WindSide::Right;
        }
        None => case.wind_from = WindSide::Right,
    }
    case
}

/// The placed structures' own links that differ from their types' (the line
/// as stored, `stored`: a relink, a move, an unlink made there; as merged
/// with the types: `line`), per structure id — sent to OHL-Structure in the
/// line-values file (version 9).
pub fn placed_links(
    stored: &Line,
    line: &Line,
    types: &StructureLibrary,
) -> HashMap<String, Vec<PlacedLink>> {
    let mut out = HashMap::new();
    let versions = ohl_loads::route_types::TypeVersions::of(line);
    for s in stored.structures.iter().filter(|s| !s.points.is_empty()) {
        // (As its type's version there, which the points are resolved with.)
        let resolved = line.structure(&s.id);
        let Some(t) = (versions.type_of(resolved.unwrap_or(s))).and_then(|t| types.get(t)) else {
            continue;
        };
        let mut links = Vec::new();
        for own in &s.points {
            if !t.points.iter().any(|p| p.label == own.label) {
                continue;
            }
            // As resolved (its joint found, unlinked when its joint went).
            let p = resolved.and_then(|r| r.point(&own.label)).unwrap_or(own);
            let link = PlacedLink {
                label: p.label.clone(),
                joint: (!p.unlinked).then(|| p.joint.clone()).flatten(),
                offset: if p.unlinked { [0.0; 3] } else { p.offset },
                unlinked: p.unlinked || p.joint.is_none(),
            };
            let same = match (t.point_link(&p.label), &link.joint) {
                (Some((j, o)), Some(lj)) => {
                    j == lj && (0..3).all(|k| (o[k] - link.offset[k]).abs() <= 1e-9)
                }
                (None, None) => true,
                _ => false,
            };
            if !same {
                links.push(link);
            }
        }
        if !links.is_empty() {
            out.insert(s.id.clone(), links);
        }
    }
    out
}

/// The structure file of placed structure `id` of `line` with its type's
/// name (or why there is none).
pub fn structure_file(
    line: &Line,
    types: Option<&StructureLibrary>,
    id: &str,
) -> (String, Result<PathBuf, String>) {
    match line.structure(id).and_then(|s| s.structure_type.as_deref()) {
        None => (
            String::new(),
            Err(
                "it has no structure type, so no structure file (Properties \u{203a} Strings and \
                 points\u{2026})"
                    .to_owned(),
            ),
        ),
        Some(t) => (
            t.to_owned(),
            (types.and_then(|l| l.path(t)))
                .map(Path::to_path_buf)
                .ok_or_else(|| format!("structure type {t}: no file read")),
        ),
    }
}
