// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The reference state of the structures (plan of 2026-11-15, phase 5b;
//! decided 2026-11-16; in active development): the line's reference case
//! solved once with the structures flexible, kept with the line
//! ([`ohl_line::reference`]), checked current against the inputs before
//! any solve takes it, and the structures' deflected bodies for drawing.
//!
//! - [`solve_reference`]: the case at calculation level 3 (each structure
//!   with a model a linear stiffness at its points, condensed at the
//!   stringing state, its own wind and ice of the case in its
//!   deflection; the structures as drawn are the structures as strung),
//!   or at level 4 (from there, each structure solved in full) when the
//!   line's setting is full structures ([`reference_level`], the one
//!   place the level is chosen) — the points' displacements and forces,
//!   the structures taken rigid, the fingerprint, and each flexible
//!   structure's deflected body (drawn on the level-3 tangent). A state
//!   solved at another level than the setting's now is out of date.
//! - [`check_reference`]: compares the stored fingerprint with the
//!   inputs now (the line, the wires, the structure types with their
//!   models and poles and the cross-sections, the case's weather) and
//!   marks the state current — then every level-2 solve of that line
//!   takes it — or out of date with what changed (never used then).
//! - [`reference_bodies`]: the deflected bodies again from the stored
//!   state (a project opened: not stored, they are large).
//! - **Foot movements** (decided 2026-11-16: "the tower should not be
//!   initially built from a scan but from plans then adjusted based on the
//!   movement of the feet and the lean of the weather case"): each
//!   structure's measured foot movements ([`ohl_line::feet`]) are in the
//!   reference solve (the level-3 setup moves its points by them, the
//!   rigid-body motion and the elastic distortion: `ohl_structures_fe::feet`) and
//!   in its fingerprint; without a reference state in use, [`check_reference`]
//!   solves the structures with their foot movements alone, without loads
//!   ([`solve_feet`], automatically: [`ohl_line::reference::FeetState`]).
//! - **Each section in its own case** (decided 2026-11-29: "i would like to
//!   be able to choose the line's own as the first choice so that if we
//!   implemented a thermal caluclation with weather data corresponding to
//!   the survey data, we can show it"): [`solve_reference_each_section`]
//!   solves the coupled line once with every section's wires in its own
//!   case (its display case: [`ohl_line::solve::LineCases`]), each
//!   structure's own wind and ice in the one of its sections' cases that
//!   deflects it most; its fingerprint covers which case each section
//!   takes and each case's weather ([`fingerprint_each_kept`]);
//!   [`check_reference_own`] compares the cases each section takes now.
//! - **The reference case's wind** is taken as OHL-Design shows it
//!   ([`as_shown`]): a case without a direction of its own from the
//!   right, so a state solved by one program is current in the other
//!   (decided 2026-11-16).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use ohl_core::budget::Budget;
use ohl_line::Line;
use ohl_line::reference::{
    FeetState, ReferenceFingerprint, ReferencePoint, ReferenceRigid, ReferenceState,
    ReferenceStatus, StableHash, feet_fingerprint, line_fingerprint,
};
use ohl_line::solve::flexible::{CalculationLevel, FlexibleOptions};
use ohl_structures_fe::drawn::BodyDeflection;
use ohl_weather::WeatherCase;

use crate::LoadCase;
use crate::analysis::Analyses;

/// The calculation level `line`'s reference state is solved at (phase 6,
/// 2026-11-16): 4 when its setting (Project › Criteria › Calculation
/// options, [`ohl_line::SolverOptions::structures`]) is full structures,
/// else 3 — the user chooses it with that setting.
pub fn reference_level(line: &Line) -> CalculationLevel {
    match line.solver.structures.level() {
        CalculationLevel::Full => CalculationLevel::Full,
        _ => CalculationLevel::Linear,
    }
}

/// Why a check keeps the structures as drawn: the structure loads (rigid,
/// on the safe side — decided 2026-11-15: never below rigid).
pub const LOADS_AS_DRAWN: &str = "the structure loads keep the structures as drawn, rigid: on \
    the safe side";

/// `case` as OHL-Design shows and solves it, as the reference solve takes
/// it (decided 2026-11-16): a case without a direction of its own blowing
/// from the right; one at an angle from the right's side (mirrored when
/// its side was the left); one with its own direction across the line as
/// it is from its own side. The same case in the command line and in
/// OHL-Design, so a state saved by one is not out of date in the other.
/// Only the reference solve, its fingerprint and its bodies take it: the
/// command line's other checks keep the weather file's side.
pub fn as_shown(case: &WeatherCase) -> WeatherCase {
    let mut c = case.clone();
    let right = ohl_weather::WindSide::Right;
    let side = match c.own_side() {
        Some(own) if c.wind_from == own => right,
        Some(_) => ohl_weather::WindSide::Left,
        None => c.wind_from,
    };
    if side != right {
        match c.wind_direction {
            Some(d) if d.across_side().is_some() => c.wind_from = c.wind_from.opposite(),
            Some(d) => {
                c.wind_direction = Some(d.mirrored());
                c.wind_from = right;
            }
            None => c.wind_from = right,
        }
    }
    c
}

/// The fingerprint of what a reference state of `line` in weather case
/// `case` is solved from ([`ReferenceFingerprint`]): the line as solved,
/// the wires it uses, the structure types it places (each type, its
/// model file, its pole) with the cross-section library, the case's
/// weather.
///
/// Expected cost: a pass over the line as JSON, the types used and
/// their model files and poles read and hashed (on a real line of 78
/// structures about 0.6 s, nearly all of it the structures' part: kept
/// between edits by [`fingerprint_kept`]).
pub fn fingerprint(
    line: &Line,
    library: &ohl_cables::Library,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    case: &WeatherCase,
) -> ReferenceFingerprint {
    fingerprint_kept(
        line,
        library,
        types,
        sections,
        case,
        &mut StructuresPart::default(),
    )
}

/// [`fingerprint`] with its structures' part taken from `part` when it
/// holds it for the types `line` places and these cross-sections (else
/// made and kept there): the same fingerprint, the model files and poles
/// read only when the part is made. `part` holds for one reading of the
/// libraries: its holder makes a new one (or [`StructuresPart::forget`])
/// whenever it reads the structure library or its files again; a model
/// or pole file with another modified time or length on the disk makes
/// the part anew by itself.
///
/// Expected cost: a pass over the line as JSON (tens of ms on a long
/// line); the structures' part as [`fingerprint`]'s when made.
pub fn fingerprint_kept(
    line: &Line,
    library: &ohl_cables::Library,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    case: &WeatherCase,
    part: &mut StructuresPart,
) -> ReferenceFingerprint {
    let mut weather = StableHash::default();
    weather.debug(&as_shown(case));
    ReferenceFingerprint {
        case: weather.hex(),
        ..common_fingerprint(line, library, types, sections, part)
    }
}

/// The parts of a reference fingerprint that do not depend on the case:
/// the line, its wires, its structures (kept in `part`), its foot
/// movements.
fn common_fingerprint(
    line: &Line,
    library: &ohl_cables::Library,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    part: &mut StructuresPart,
) -> ReferenceFingerprint {
    let mut wires = StableHash::default();
    let mut cables: Vec<&str> = line
        .sections
        .iter()
        .map(|s| s.cable.as_str())
        .chain(line.jumpers.iter().map(|j| j.cable.as_str()))
        .collect();
    // C3's question 24: the routes' own versions of the wires too (none
    // without them: the fingerprint as before).
    let route = line.route_libraries.has_wires().then(|| line.route_wires());
    if let Some(w) = &route {
        cables.extend(w.sections.iter().chain(&w.jumpers).map(String::as_str));
    }
    cables.sort_unstable();
    cables.dedup();
    for id in cables {
        wires.debug(&(id, library.get(id)));
    }
    ReferenceFingerprint {
        line: line_fingerprint(line),
        wires: wires.hex(),
        structures: part.of(line, types, sections),
        case: String::new(),
        feet: feet_fingerprint(line),
        cases: BTreeMap::new(),
        stretch: stretch_fingerprint(line),
    }
}

/// The fingerprint of the weather the permanent stretch by creep and by
/// load is taken from, each case as shown ([`as_shown`]: OHL-Design holds
/// them so, the command line as the file has them); empty where no wire is
/// solved or strung after one ([`Line::has_final_wires`]).
fn stretch_fingerprint(line: &Line) -> String {
    if !line.has_final_wires() {
        return String::new();
    }
    let cases = &line.condition_cases;
    let loads: Vec<WeatherCase> = cases.loads.iter().map(as_shown).collect();
    let mut h = StableHash::default();
    h.debug(&(cases.creep.as_ref().map(as_shown), loads));
    // (The routes' own, for whose criteria part of the line is solved. A
    // state of such a line kept before 2026-12-23 took the line's: out of
    // date.)
    if !cases.of_routes.is_empty() {
        h.debug(&(cases.of_routes.iter().map(as_shown)).collect::<Vec<_>>());
    }
    h.hex()
}

/// The fingerprint of a reference state of `line` with each section in
/// its own case ([`solve_reference_each_section`]): as [`fingerprint_kept`]
/// with, in place of one case's weather, which case each section takes
/// (`cases`: section id → case name; [`ReferenceFingerprint::case`]) and
/// each of those cases' weather as shown ([`as_shown`], from `weather`;
/// [`ReferenceFingerprint::cases`]). Err: a case not among `weather`.
///
/// Expected cost: [`fingerprint_kept`]'s and one hash per different case
/// (far below 1 ms for hundreds).
#[allow(clippy::too_many_arguments)]
pub fn fingerprint_each_kept(
    line: &Line,
    library: &ohl_cables::Library,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    cases: &BTreeMap<String, String>,
    weather: &[WeatherCase],
    part: &mut StructuresPart,
) -> Result<ReferenceFingerprint, String> {
    let mut which = StableHash::default();
    which.json(cases);
    let mut each = BTreeMap::new();
    for name in cases.values() {
        if each.contains_key(name) {
            continue;
        }
        let w = weather.iter().find(|w| w.name == *name).ok_or_else(|| {
            format!("weather case \"{name}\" is not among the project's weather cases")
        })?;
        let mut h = StableHash::default();
        h.debug(&as_shown(w));
        each.insert(name.clone(), h.hex());
    }
    Ok(ReferenceFingerprint {
        case: which.hex(),
        cases: each,
        ..common_fingerprint(line, library, types, sections, part)
    })
}

/// The structures' part of a reference fingerprint, kept for one reading
/// of the structure library ([`fingerprint_kept`], [`check_reference_kept`]):
/// made again only when the line places another set of types, the
/// cross-sections differ, or a file it read (a model, a pole) has another
/// modified time or length on the disk — so a model changed by another
/// program is noticed at the next check, as when nothing is kept. A new
/// one (or one [`StructuresPart::forget`] made forget) makes it at its
/// first use.
#[derive(Debug, Clone, Default)]
pub struct StructuresPart {
    /// What the part was made from and the part.
    kept: Option<KeptPart>,
}

/// A structures' part kept ([`StructuresPart`]).
#[derive(Debug, Clone)]
struct KeptPart {
    /// The types placed (sorted, each once).
    used: Vec<String>,
    /// The cross-sections.
    sections: ohl_sections::SectionLibrary,
    /// The files read, each as it was just before the part was made.
    files: Vec<(std::path::PathBuf, FileStamp)>,
    /// The part.
    part: String,
}

/// A file as found on the disk: its modified time and length (none: not
/// there, or not to be read).
type FileStamp = Option<(std::time::SystemTime, u64)>;

/// The stamp of the file at `path` now.
fn file_stamp(path: &std::path::Path) -> FileStamp {
    let m = std::fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// The files [`fingerprint_structures`] reads for the types `used`, each
/// with its stamp now: a type's model file (its own file for a design
/// with members), its pole's file — or every pole file of its folder
/// where it names the pole by id — in the order read. Kept beside
/// [`fingerprint_structures`]: what that reads, this lists.
///
/// Expected cost: one look at each file's entry (no file read); far below
/// 1 ms for a hundred types.
fn files_read(
    used: &[&str],
    types: &ohl_structures::StructureLibrary,
) -> Vec<(std::path::PathBuf, FileStamp)> {
    use ohl_structures_fe::pole::POLE_FILE_EXTENSION;
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    for &id in used {
        let Some(t) = types.get(id) else { continue };
        let dir = types
            .path(id)
            .and_then(std::path::Path::parent)
            .map(std::path::Path::to_path_buf)
            .unwrap_or_default();
        if let Some(file) = &t.model {
            files.extend(ohl_structures::file_beside(&dir, file));
        } else if t.members_designed()
            && let Some(path) = types.path(id)
        {
            files.push(path.to_path_buf());
        }
        match &t.pole {
            Some(ohl_structures::PoleRef::File(name))
                if ohl_core::files::has_extension(
                    std::path::Path::new(name),
                    POLE_FILE_EXTENSION,
                ) =>
            {
                files.extend(ohl_structures::file_beside(&dir, name));
            }
            Some(ohl_structures::PoleRef::File(_)) => {
                files.extend(ohl_core::files::files_with_extension(
                    &dir,
                    POLE_FILE_EXTENSION,
                ));
            }
            Some(ohl_structures::PoleRef::Inline(_)) | None => {}
        }
    }
    files
        .into_iter()
        .map(|f| {
            let stamp = file_stamp(&f);
            (f, stamp)
        })
        .collect()
}

impl StructuresPart {
    /// Forgets the part kept (the libraries read again).
    pub fn forget(&mut self) {
        self.kept = None;
    }

    /// The structures' part of `line`'s fingerprint with `types` and
    /// `sections`: the one kept when made for the same types placed and
    /// cross-sections and every file it read is on the disk as it was
    /// (modified time and length), else made (the model files and poles
    /// read) and kept.
    pub fn of(
        &mut self,
        line: &Line,
        types: &ohl_structures::StructureLibrary,
        sections: &ohl_sections::SectionLibrary,
    ) -> String {
        let read = crate::route_types::reading_types(line);
        let used = used_types(&read);
        // The files as they are before anything is read: a file changed
        // while the part is made has another stamp at the next check.
        let files = files_read(&used, types);
        if let Some(k) = &self.kept
            && k.used.iter().map(String::as_str).eq(used.iter().copied())
            && &k.sections == sections
            && k.files == files
        {
            return k.part.clone();
        }
        let part = fingerprint_structures(&used, types, sections);
        self.kept = Some(KeptPart {
            used: used.iter().map(|u| (*u).to_owned()).collect(),
            sections: sections.clone(),
            files,
            part: part.clone(),
        });
        part
    }
}

/// The structure types `line` places, sorted, each once.
fn used_types(line: &Line) -> Vec<&str> {
    let mut used: Vec<&str> = line
        .structures
        .iter()
        .filter_map(|s| s.structure_type.as_deref())
        .collect();
    used.sort_unstable();
    used.dedup();
    used
}

/// The structures' part of [`fingerprint`]: the types `used` (those the
/// line places, [`used_types`]), their models (the files' bytes), poles
/// and the cross-sections.
fn fingerprint_structures(
    used: &[&str],
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
) -> String {
    let mut structures = StableHash::default();
    for &id in used {
        let Some(t) = types.get(id) else {
            structures.debug(&(id, "not in the library"));
            continue;
        };
        structures.debug(t);
        let dir = types
            .path(id)
            .and_then(std::path::Path::parent)
            .map(std::path::Path::to_path_buf)
            .unwrap_or_default();
        if let Some(file) = &t.model {
            match ohl_structures::file_beside(&dir, file).map(std::fs::read) {
                Ok(Ok(bytes)) => structures.bytes(&bytes),
                Ok(Err(e)) => structures.debug(&e.kind()),
                Err(e) => structures.debug(&e),
            }
        } else if t.members_designed()
            && let Some(path) = types.path(id)
            && let Ok(bytes) = std::fs::read(path)
        {
            structures.bytes(&bytes);
        }
        structures.debug(&ohl_structures_fe::pole::structure_pole(
            t,
            &dir,
            sections,
            ohl_member_check::load_values::wind(),
        ));
    }
    structures.debug(sections);
    structures.hex()
}

/// Marks `line`'s reference state current or out of date against the
/// inputs now (`library`, `types`, `sections`, the weather cases
/// `weather`): current only when it was solved in the case set now, at
/// the level the reference solve takes ([`reference_level`]), and every
/// part of its fingerprint is that of the inputs ([`fingerprint`]); else
/// out of date with what changed. No state: not checked (said as not
/// solved). Returns the status set (none: no reference case).
///
/// When the line's structures have foot movements and no reference state
/// is current, the structures moved by their foot movements alone are
/// solved ([`solve_feet`]) and kept current in [`Line::feet_state`] —
/// automatically, said in the results ([`Line::reference_note`]); else
/// that is emptied.
///
/// Expected cost: [`fingerprint`]; with foot movements and no current
/// state, [`solve_feet`] (kept per inputs: once while they do not change).
pub fn check_reference(
    line: &mut Line,
    library: &ohl_cables::Library,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    weather: &[WeatherCase],
) -> Option<ReferenceStatus> {
    check_reference_kept(
        line,
        library,
        types,
        sections,
        weather,
        &mut StructuresPart::default(),
    )
}

/// [`check_reference`] with the fingerprint's structures' part kept in
/// `part` ([`fingerprint_kept`]: the same status; the model files and
/// poles read only when the part is made — once per reading of the
/// libraries while the line places the same types and the files are on
/// the disk as they were).
///
/// Expected cost: a pass over the line as JSON and a look at each file's
/// entry when `part` holds; else as [`check_reference`].
pub fn check_reference_kept(
    line: &mut Line,
    library: &ohl_cables::Library,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    weather: &[WeatherCase],
    part: &mut StructuresPart,
) -> Option<ReferenceStatus> {
    check_reference_own(line, library, types, sections, weather, part, None)
}

/// [`check_reference_kept`] with the case each section takes now (`own`:
/// section id → case name — OHL-Design's display cases; none: the cases
/// the state was solved in, [`ohl_line::reference::ReferenceState::sections`])
/// for a reference of each section's own case: out of date when a
/// section takes another case, has none, or a case's weather changed,
/// said with which. The same as [`check_reference_kept`] for one case.
///
/// Expected cost: as [`check_reference_kept`], and one hash per different
/// case.
pub fn check_reference_own(
    line: &mut Line,
    library: &ohl_cables::Library,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    weather: &[WeatherCase],
    part: &mut StructuresPart,
    own: Option<&BTreeMap<String, String>>,
) -> Option<ReferenceStatus> {
    let status = check_case(line, library, types, sections, weather, part, own);
    let current = status == Some(ReferenceStatus::Current);
    line.feet_state = if line.has_foot_movements() && !current {
        FeetState {
            state: Some(feet_kept(line, types, sections, part)),
            status: ReferenceStatus::Current,
        }
    } else {
        FeetState::default()
    };
    status
}

/// [`check_reference`] of the reference case alone.
fn check_case(
    line: &mut Line,
    library: &ohl_cables::Library,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    weather: &[WeatherCase],
    part: &mut StructuresPart,
    own: Option<&BTreeMap<String, String>>,
) -> Option<ReferenceStatus> {
    let level = reference_level(line).number();
    let status = {
        let r = line.reference.as_ref()?;
        match &r.state {
            None => ReferenceStatus::Unchecked,
            Some(state) if r.each_section || state.each_section() => match own {
                // The sections' own conditions saved with the line (since
                // 2026-12-06): compared as the case and Solve and keep form
                // them ([`section_conditions`]: the cases made of display
                // temperatures among the weather), not with the file's
                // weather cases alone.
                None if line.sections.iter().any(ohl_line::Section::has_display) => {
                    let c = section_conditions(line, weather, None);
                    check_each(
                        line,
                        library,
                        types,
                        sections,
                        &c.weather,
                        part,
                        Some(&c.own),
                        level,
                    )
                }
                _ => check_each(line, library, types, sections, weather, part, own, level),
            },
            Some(state) => match weather.iter().find(|w| w.name == r.case) {
                _ if state.case != r.case => ReferenceStatus::Stale(format!(
                    "solved in case \"{}\", the reference case is now \"{}\"",
                    state.case, r.case
                )),
                _ if state.level != level => ReferenceStatus::Stale(format!(
                    "solved at calculation level {}, the reference solve is now at level {level} \
                     (Project › Criteria › Calculation options)",
                    state.level
                )),
                None => ReferenceStatus::Stale(format!(
                    "weather case \"{}\" is not among the project's weather cases",
                    r.case
                )),
                Some(w) => {
                    let now = fingerprint_kept(line, library, types, sections, w, part);
                    let changed = state.fingerprint.changed(&now);
                    if changed.is_empty() {
                        ReferenceStatus::Current
                    } else {
                        ReferenceStatus::Stale(format!(
                            "{} changed since it was solved",
                            join(&changed)
                        ))
                    }
                }
            },
        }
    };
    if let Some(r) = line.reference.as_mut() {
        r.status = status.clone();
    }
    Some(status)
}

/// [`check_case`] of a reference of each section's own case (or of a
/// state solved so, the setting now one case).
#[allow(clippy::too_many_arguments)]
fn check_each(
    line: &Line,
    library: &ohl_cables::Library,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    weather: &[WeatherCase],
    part: &mut StructuresPart,
    own: Option<&BTreeMap<String, String>>,
    level: u8,
) -> ReferenceStatus {
    let Some(r) = line.reference.as_ref() else {
        return ReferenceStatus::Unchecked;
    };
    let Some(state) = &r.state else {
        return ReferenceStatus::Unchecked;
    };
    if !r.each_section {
        return ReferenceStatus::Stale(format!(
            "solved in each section's own case, the reference case is now \"{}\"",
            r.case
        ));
    }
    if !state.each_section() {
        return ReferenceStatus::Stale(format!(
            "solved in case \"{}\", the reference is now each section's own case",
            state.case
        ));
    }
    if state.level != level {
        return ReferenceStatus::Stale(format!(
            "solved at calculation level {}, the reference solve is now at level {level} (Project › \
             Criteria › Calculation options)",
            state.level
        ));
    }
    let given = own.unwrap_or(&state.sections);
    let mut now = BTreeMap::new();
    let mut missing = Vec::new();
    for s in &line.sections {
        match given.get(&s.id) {
            Some(c) => {
                now.insert(s.id.clone(), c.clone());
            }
            None => missing.push(s.id.as_str()),
        }
    }
    if !missing.is_empty() {
        return ReferenceStatus::Stale(format!(
            "no display case for section(s) {} (Sections table)",
            few(&missing)
        ));
    }
    let other: Vec<String> = now
        .iter()
        .filter_map(|(id, c)| {
            let was = state.sections.get(id)?;
            (was != c).then(|| format!("{id} now \"{c}\", solved in \"{was}\""))
        })
        .collect();
    if !other.is_empty() {
        let refs: Vec<&str> = other.iter().map(String::as_str).collect();
        return ReferenceStatus::Stale(format!(
            "the display case of section(s) {} changed since it was solved",
            few(&refs)
        ));
    }
    match fingerprint_each_kept(line, library, types, sections, &now, weather, part) {
        Err(e) => ReferenceStatus::Stale(e),
        Ok(fingerprint) => {
            let changed = state.fingerprint.changed_words(&fingerprint);
            if changed.is_empty() {
                ReferenceStatus::Current
            } else {
                let refs: Vec<&str> = changed.iter().map(String::as_str).collect();
                ReferenceStatus::Stale(format!("{} changed since it was solved", join(&refs)))
            }
        }
    }
}

/// At most three of `items`, then "and N more".
fn few(items: &[&str]) -> String {
    let more = items.len().saturating_sub(3);
    let shown = items[..items.len().min(3)].join("; ");
    if more > 0 {
        format!("{shown} and {more} more")
    } else {
        shown
    }
}

/// "a, b and c".
fn join(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// A reference state solved ([`solve_reference`]).
#[derive(Debug, Clone, PartialEq)]
pub struct ReferenceSolve {
    /// The state, to keep with the line.
    pub state: ReferenceState,
    /// Each flexible structure's deflected body (by id; display only,
    /// not stored: [`reference_bodies`] makes them again).
    pub bodies: BTreeMap<String, BodyDeflection>,
    /// The structures whose body could not be found, with why (drawn as
    /// they are).
    pub bodies_failed: Vec<String>,
    /// The time of the structures' setup (the stringing state's solve and
    /// the condensations).
    pub setup: Duration,
    /// The time of the coupled solve of the case.
    pub solve: Duration,
    /// The time of the deflected bodies.
    pub drawing: Duration,
    /// Each section as solved in it, in the line's order (with each
    /// section in its own case: drawn as the case "Each section's own case
    /// (Sections table)", decided 2026-12-06 — the kept state and the
    /// drawing from one solve).
    pub sections: Vec<Result<ohl_line::solve::SectionShape, ohl_line::LineError>>,
    /// Each jumper (by id, in the line's order) solved between those
    /// sections in its own end's section's case (as the coupled solve
    /// takes it); with each section in its own case only (empty
    /// otherwise).
    pub jumpers: Vec<(
        String,
        Result<ohl_line::jumper::JumperShape, ohl_line::LineError>,
    )>,
    /// The time of the jumpers.
    pub jumpers_time: Duration,
}

/// The conditions each section of a line takes in the case "Each
/// section's own case (Sections table)" and in the reference state of
/// that name (decided 2026-12-06: one set of conditions, one solver —
/// [`section_conditions`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SectionConditions {
    /// Each section's conditions, by the name of a case of
    /// [`SectionConditions::weather`] (section id → name); a section
    /// without any and no line's case given: left out.
    pub own: BTreeMap<String, String>,
    /// The weather cases given, then those made from the sections'
    /// display temperatures (each once, named after it:
    /// [`ohl_line::Section::own_conditions`]).
    pub weather: Vec<WeatherCase>,
    /// The sections with neither a display case nor a display temperature
    /// (in the line's case when one was given).
    pub without: Vec<String>,
    /// The sections whose first display case is not among the weather
    /// cases, with its name (in the line's case when one was given:
    /// nothing put in the name's place).
    pub unknown: Vec<(String, String)>,
    /// The line's case the sections without their own take (its name).
    pub line_case: Option<String>,
}

impl SectionConditions {
    /// The different cases the sections take.
    pub fn different(&self) -> usize {
        let mut v: Vec<&String> = self.own.values().collect();
        v.sort_unstable();
        v.dedup();
        v.len()
    }

    /// What it says beside the results: the sections in the line's case
    /// (never silently), the names not among the weather cases.
    pub fn notes(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.without.is_empty() {
            out.push(match &self.line_case {
                Some(c) => format!(
                    "{} section(s) without a display case or a display temperature drawn in the \
                     line's case \"{c}\": {}",
                    self.without.len(),
                    few(&self.without.iter().map(String::as_str).collect::<Vec<_>>())
                ),
                None => format!(
                    "{} section(s) without a display case or a display temperature: {}",
                    self.without.len(),
                    few(&self.without.iter().map(String::as_str).collect::<Vec<_>>())
                ),
            });
        }
        if !self.unknown.is_empty() {
            let named: Vec<String> = self
                .unknown
                .iter()
                .map(|(s, n)| format!("{s} \"{n}\""))
                .collect();
            out.push(format!(
                "display case not among the weather cases (nothing put in its place{}): {}",
                self.line_case.as_ref().map_or(String::new(), |c| format!(
                    "; drawn in the line's case \"{c}\""
                )),
                few(&named.iter().map(String::as_str).collect::<Vec<_>>())
            ));
        }
        out
    }
}

/// The conditions of each section of `line` (decided 2026-12-06): its
/// first display case among `weather`, else still air without ice — its
/// conductor temperature replaced by its display temperature when it has
/// one ([`ohl_line::Section::own_conditions`]: a case made and named
/// after it, added to the weather cases). A section with neither, or
/// whose first display case is not among `weather`, takes `line_case`
/// (listed: [`SectionConditions::notes`]); none given: left out (a solve
/// then refuses it, listed).
///
/// A display and scan comparison state, not a design check: still air
/// without ice is the state a scan is flown in, nothing here is a load
/// case.
///
/// Expected cost: one pass over the sections (a name search among the
/// weather cases each).
pub fn section_conditions(
    line: &Line,
    weather: &[WeatherCase],
    line_case: Option<&WeatherCase>,
) -> SectionConditions {
    let mut out = SectionConditions {
        weather: weather.to_vec(),
        line_case: line_case.map(|c| c.name.clone()),
        ..SectionConditions::default()
    };
    if let Some(c) = line_case
        && !out.weather.iter().any(|w| w.name == c.name)
    {
        out.weather.push(c.clone());
    }
    for s in &line.sections {
        match s.own_conditions(weather) {
            ohl_line::OwnConditions::Case(w) => {
                if !out.weather.iter().any(|x| x.name == w.name) {
                    out.weather.push(w.clone());
                }
                out.own.insert(s.id.clone(), w.name);
                continue;
            }
            ohl_line::OwnConditions::None => out.without.push(s.id.clone()),
            ohl_line::OwnConditions::Unknown(n) => out.unknown.push((s.id.clone(), n)),
        }
        if let Some(c) = line_case {
            out.own.insert(s.id.clone(), c.name.clone());
        }
    }
    out
}

/// `line`'s structures solved in weather case `case` (by name, among
/// `weather`) at the reference level ([`reference_level`]: 3, or 4 when
/// the line's setting is full structures) to keep as its reference state:
/// the structures set up as the checks at that level set them up
/// ([`crate::prepare_check_level`]: condensed at the stringing state,
/// their own wind and ice of the case in their deflection; level 4 their
/// full models besides), the case solved by the coupled loop (from the
/// structures as strung: a state already in use is set aside), each
/// flexible
/// structure's points with their displacement and forces, the
/// structures taken rigid with why, the fingerprint of the inputs, and
/// the deflected bodies. `done` told per structure set up, `cancel`
/// stops it. Err: the case is not there, or its coupled solve did not
/// converge (with why) — nothing to keep.
///
/// Expected cost: the structure types' models read once (on a real line
/// of 78 types about 8 s: their files, wind faces and member-check
/// plugins), one rigid line solve and one condensation per placed
/// structure (the setup), 2–5 line solves (the case), one more
/// factorisation per flexible structure (its body, from the models the
/// setup read).
#[allow(clippy::too_many_arguments)]
pub fn solve_reference(
    line: &Line,
    library: &ohl_cables::Library,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    weather: &[WeatherCase],
    case: &str,
    budget: &Budget,
    done: Option<&(dyn Fn(usize, usize) + Sync)>,
    cancel: Option<&ohl_core::budget::CancelToken>,
) -> Result<ReferenceSolve, String> {
    let w = weather
        .iter()
        .find(|w| w.name == case)
        .ok_or_else(|| format!("no weather case \"{case}\" among the project's weather cases"))?;
    let w = &as_shown(w);
    let drawn = line.as_drawn(ohl_line::solve::flexible::STRUNG);
    let line = &*drawn;
    let started = Instant::now();
    let at = reference_level(line);
    // The models read once: the setup's, and the deflected bodies' below
    // (2026-11-29: before, read again for the bodies — the same models,
    // the same bodies bit for bit).
    let analyses = std::sync::Arc::new(Analyses::load_for(types, sections, line));
    let level = crate::check_level::prepare_check_level_with(
        line,
        library,
        types,
        sections,
        std::slice::from_ref(w),
        at,
        budget,
        done,
        cancel,
        Some(analyses.clone()),
    );
    let setup_time = started.elapsed();
    if cancel.is_some_and(ohl_core::budget::CancelToken::is_cancelled) {
        return Err("stopped".into());
    }
    let solving = Instant::now();
    let solved = level.solve(line, library, w, budget);
    let solve_time = solving.elapsed();
    let flexible = match solved.level {
        Some(Ok(f)) => f,
        Some(Err(why)) => return Err(why),
        None => {
            return Err(format!(
                "no structure set up at calculation level {}",
                at.number()
            ));
        }
    };
    let setup = level
        .setup
        .as_ref()
        .ok_or_else(|| format!("no structure set up at calculation level {}", at.number()))?;
    let strung = &setup.setup.reference.forces;
    let points: Vec<ReferencePoint> = flexible
        .points
        .iter()
        .map(|p| ReferencePoint {
            structure: p.structure.clone(),
            label: p.label.clone(),
            displacement: p.displacement,
            force: p.flexible.unwrap_or([0.0; 3]),
            strung: strung
                .get(&(p.structure.clone(), p.label.clone()))
                .copied()
                .unwrap_or([0.0; 3]),
        })
        .collect();
    let rigid = setup
        .setup
        .structures
        .rigid
        .iter()
        .map(|r| ReferenceRigid {
            structure: r.structure.clone(),
            reason: r.reason.clone(),
        })
        .collect();
    let mut state = ReferenceState {
        case: case.to_owned(),
        level: at.number(),
        fingerprint: fingerprint(line, library, types, sections, w),
        points,
        rigid,
        notes: (flexible.notes.iter().cloned())
            .chain(lost_notes(line, &flexible.sections))
            .collect(),
        passes: flexible.passes.len(),
        seconds: 0.0,
        sections: BTreeMap::new(),
        structure_cases: BTreeMap::new(),
    };
    let drawing = Instant::now();
    let (bodies, bodies_failed) = bodies_of(line, types, &analyses, &state, Bodies::One(w));
    let drawing_time = drawing.elapsed();
    state.seconds = (setup_time + solve_time).as_secs_f64();
    Ok(ReferenceSolve {
        state,
        bodies,
        bodies_failed,
        setup: setup_time,
        solve: solve_time,
        drawing: drawing_time,
        sections: flexible.sections,
        jumpers: Vec::new(),
        jumpers_time: Duration::ZERO,
    })
}

/// The notes of a reference state whose solve lost some of the wire of a
/// section ([`crate::implausible`]): the structures' deflection has its forces.
pub fn lost_notes(
    line: &Line,
    sections: &[Result<ohl_line::solve::SectionShape, ohl_line::LineError>],
) -> Vec<String> {
    (line.sections.iter().zip(sections))
        .filter_map(|(s, r)| {
            let why = r.as_ref().err()?.to_string();
            let (_, why) = why.split_once(crate::implausible::NO_SOLUTION)?;
            Some(format!(
                "The structures' deflection with section {} short of wire: NOT ON THE SAFE SIDE. \
                 Its solve{why}. Its structures are deflected by the pull and the weight of the \
                 shorter wire, so the other wires on them can hang lower or nearer than shown",
                s.id
            ))
        })
        .collect()
}

/// The name a reference solve with each section in its own case reports
/// its coupled solve under ([`solve_reference_each_section`]).
pub const EACH_SECTION_CASE: &str = "each section's own case";

/// `line`'s structures solved with each section in its own weather case
/// (`cases`: section id → case name, among `weather` — OHL-Design's
/// display cases, the first of each section) at the reference level
/// ([`reference_level`]), to keep as its reference state (decided
/// 2026-11-29): the structures set up as [`solve_reference`] sets them up,
/// for every different case; the coupled line solved once with every
/// section's wires in its own case ([`ohl_line::solve::LineCases`]; what
/// one solve shares — sections sharing an assembly or a spacer, a jumper
/// solved with its own pull — in its first section's case, said); each
/// flexible structure's own wind and ice of the one case, of those of the
/// sections it holds, that deflects it most (the largest deflection of a
/// point under the structure's own wind and ice at the stringing state's
/// stiffness; equal: the first section's in the line's order) — kept per
/// structure ([`ReferenceState::structure_cases`]) and said where its
/// sections differ. Err: a section without a case (listed: nothing is
/// taken in its place), a case not among `weather`, or the coupled solve
/// did not converge.
///
/// Expected cost: as [`solve_reference`] (one setup, one substitution per
/// different case for the structures' own wind and ice, 2–5 line solves).
#[allow(clippy::too_many_arguments)]
pub fn solve_reference_each_section(
    line: &Line,
    library: &ohl_cables::Library,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    weather: &[WeatherCase],
    cases: &BTreeMap<String, String>,
    budget: &Budget,
    done: Option<&(dyn Fn(usize, usize) + Sync)>,
    cancel: Option<&ohl_core::budget::CancelToken>,
) -> Result<ReferenceSolve, String> {
    let missing: Vec<&str> = line
        .sections
        .iter()
        .filter(|s| !cases.contains_key(&s.id))
        .map(|s| s.id.as_str())
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "no display case for section(s) {} — give each section its own case (Sections \
             table: display cases); no case is taken in its place",
            few(&missing)
        ));
    }
    // Each section's case as shown (the line's sections only).
    let mut own: BTreeMap<String, String> = BTreeMap::new();
    let mut shown: BTreeMap<&str, WeatherCase> = BTreeMap::new();
    for s in &line.sections {
        let name = &cases[&s.id];
        own.insert(s.id.clone(), name.clone());
        if !shown.contains_key(name.as_str()) {
            let w = weather.iter().find(|w| w.name == *name).ok_or_else(|| {
                format!(
                    "no weather case \"{name}\" (section {}'s display case) among the project's \
                     weather cases",
                    s.id
                )
            })?;
            shown.insert(name.as_str(), as_shown(w));
        }
    }
    let ws: Vec<WeatherCase> = shown.values().cloned().collect();
    let drawn = line.as_drawn(ohl_line::solve::flexible::STRUNG);
    let line = &*drawn;
    let started = Instant::now();
    let at = reference_level(line);
    let analyses = std::sync::Arc::new(Analyses::load_for(types, sections, line));
    let level = crate::check_level::prepare_check_level_with(
        line,
        library,
        types,
        sections,
        &ws,
        at,
        budget,
        done,
        cancel,
        Some(analyses.clone()),
    );
    let setup_time = started.elapsed();
    if cancel.is_some_and(ohl_core::budget::CancelToken::is_cancelled) {
        return Err("stopped".into());
    }
    let setup = level
        .setup
        .as_ref()
        .ok_or_else(|| format!("no structure set up at calculation level {}", at.number()))?;
    // As [`crate::check_level::CheckLevel::solve`]: a section solved by
    // another method than its structures were set up for is refused.
    if let Some(why) = level.refuses(line) {
        return Err(why);
    }
    // Each structure's own wind and ice: of its sections' cases, the one
    // deflecting it most.
    let load_case = |name: &str| format!("{}{name}", crate::WEATHER_CASE_PREFIX);
    let mut structure_cases: BTreeMap<String, String> = BTreeMap::new();
    let mut between: Vec<String> = Vec::new();
    for s in &setup.setup.structures.flexible {
        let mut held: Vec<&str> = Vec::new();
        for sec in &line.sections {
            if sec.points.iter().any(|p| p.structure == s.structure) {
                let c = own[&sec.id].as_str();
                if !held.contains(&c) {
                    held.push(c);
                }
            }
        }
        let Some(&first) = held.first() else {
            continue;
        };
        let mut best = (
            first,
            setup.body_deflection(&s.structure, &load_case(first)),
        );
        for &c in &held[1..] {
            let d = setup.body_deflection(&s.structure, &load_case(c));
            if d.unwrap_or(0.0) > best.1.unwrap_or(0.0) {
                best = (c, d);
            }
        }
        if held.len() > 1 {
            between.push(format!(
                "{}: between sections in different cases ({}), its own wind and ice of \"{}\" \
                 (deflecting it most, {:.1} mm)",
                s.structure,
                held.iter()
                    .map(|c| format!("\"{c}\""))
                    .collect::<Vec<_>>()
                    .join(", "),
                best.0,
                best.1.unwrap_or(0.0) * 1e3
            ));
        }
        structure_cases.insert(s.structure.clone(), best.0.to_owned());
    }
    let per_load_case: BTreeMap<String, String> = structure_cases
        .iter()
        .map(|(s, c)| (s.clone(), load_case(c)))
        .collect();
    let structures = setup.structures_each(&per_load_case);
    // One case for all: that case itself (the coupled solve of
    // [`solve_reference`] in it, bit for bit).
    let base = if ws.len() == 1 {
        ws[0].clone()
    } else {
        WeatherCase {
            name: EACH_SECTION_CASE.to_owned(),
            ..ws[0].clone()
        }
    };
    let mut line_cases = ohl_line::solve::LineCases::uniform(base);
    for (k, s) in line.sections.iter().enumerate() {
        line_cases = line_cases.with_section(k, shown[own[&s.id].as_str()].clone());
    }
    let solving = Instant::now();
    let mut flexible = ohl_line::solve::flexible::solve_line_flexible_cases(
        line,
        library,
        &line_cases,
        budget,
        &structures,
        &FlexibleOptions::default(),
    )
    .map_err(|f| f.to_string())?;
    let solve_time = solving.elapsed();
    // A section that lost some of its wire is not drawn as solved.
    flexible.sections = (line.sections.iter().enumerate())
        .zip(std::mem::take(&mut flexible.sections))
        .map(|((k, of), r)| {
            let (shape, case) = (r?, line_cases.of(k));
            crate::implausible::section(line, of, library, case, &shape)
                .map_or(Ok(shape), |why| Err(ohl_line::LineError::Invalid(why)))
        })
        .collect();
    let strung = &setup.setup.reference.forces;
    let points: Vec<ReferencePoint> = flexible
        .points
        .iter()
        .map(|p| ReferencePoint {
            structure: p.structure.clone(),
            label: p.label.clone(),
            displacement: p.displacement,
            force: p.flexible.unwrap_or([0.0; 3]),
            strung: strung
                .get(&(p.structure.clone(), p.label.clone()))
                .copied()
                .unwrap_or([0.0; 3]),
        })
        .collect();
    let rigid = setup
        .setup
        .structures
        .rigid
        .iter()
        .map(|r| ReferenceRigid {
            structure: r.structure.clone(),
            reason: r.reason.clone(),
        })
        .collect();
    let mut notes = flexible.notes.clone();
    notes.extend(lost_notes(line, &flexible.sections));
    notes.push(format!(
        "each section's wires in its own case ({} different case(s) over {} sections); each \
         structure's own wind and ice of the case, of those of the sections it holds, that \
         deflects it most",
        ws.len(),
        line.sections.len()
    ));
    notes.extend(between);
    for (case_of, ids) in line_cases.group_cases(line) {
        notes.push(format!(
            "sections {} solved together (a shared assembly or spacer) in section {case_of}'s \
             case: one solve takes one case",
            ids.join(", ")
        ));
    }
    let fingerprint = fingerprint_each_kept(
        line,
        library,
        types,
        sections,
        &own,
        weather,
        &mut StructuresPart::default(),
    )?;
    let mut state = ReferenceState {
        case: String::new(),
        sections: own,
        structure_cases,
        level: at.number(),
        fingerprint,
        points,
        rigid,
        notes,
        passes: flexible.passes.len(),
        seconds: 0.0,
    };
    let drawing = Instant::now();
    let (bodies, bodies_failed) = bodies_of(
        line,
        types,
        &analyses,
        &state,
        Bodies::Each(&each_weather(&state, weather)),
    );
    let drawing_time = drawing.elapsed();
    state.seconds = (setup_time + solve_time).as_secs_f64();
    // The jumpers between the sections as solved, each in its own end's
    // section's case (the coupled solve's), side by side; the line's
    // lookups opened once, each thread taking them (O17, item 14's
    // question 31, 2026-12-11: a jumper's sections and its cut's key found
    // through them, not searched through the whole line; the same
    // results).
    let jumpers_started = Instant::now();
    let shapes: Vec<ohl_line::solve::SectionShape> = flexible
        .sections
        .iter()
        .filter_map(|r| r.as_ref().ok().cloned())
        .collect();
    // Each under the parameters of the section at its first end, as every
    // weather case draws them (2026-12-28; before, the line's own).
    let mut jumpers = Vec::with_capacity(line.jumpers.len());
    for (under, on) in crate::jumper_sets::drawn(line) {
        let under = &*under;
        let solve = |k: usize| {
            let j = &under.jumpers[k];
            let case = line_cases.jumper(under, j);
            let shape = ohl_line::jumper::solve_one_jumper(under, library, case, &shapes, j);
            (k, (j.id.clone(), shape))
        };
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let solved = ohl_line::lookups::indexed(under, Some(library), || {
            crate::jumper_sets::side_by_side(&on, threads, solve)
        });
        jumpers.extend(solved);
    }
    jumpers.sort_by_key(|(k, _)| *k);
    let jumpers = jumpers.into_iter().map(|(_, j)| j).collect();
    let jumpers_time = jumpers_started.elapsed();
    Ok(ReferenceSolve {
        state,
        bodies,
        bodies_failed,
        setup: setup_time,
        solve: solve_time,
        drawing: drawing_time,
        sections: flexible.sections,
        jumpers,
        jumpers_time,
    })
}

/// Each structure's case of a state with each section in its own case,
/// as shown, by structure id (those found among `weather`).
fn each_weather(state: &ReferenceState, weather: &[WeatherCase]) -> BTreeMap<String, WeatherCase> {
    state
        .structure_cases
        .iter()
        .filter_map(|(s, c)| {
            weather
                .iter()
                .find(|w| w.name == *c)
                .map(|w| (s.clone(), as_shown(w)))
        })
        .collect()
}

/// The structures' own wind and ice a deflected body is drawn in
/// ([`bodies_of`]).
#[derive(Clone, Copy)]
enum Bodies<'a> {
    /// No load: the foot movements alone ([`FEET_LEVEL`]).
    Feet,
    /// One case for every structure.
    One(&'a WeatherCase),
    /// Each structure its own case (by id; one not listed: not drawn).
    Each(&'a BTreeMap<String, WeatherCase>),
}

/// The deflected bodies of `line`'s reference state `state` (a stored
/// one: the forces at the stringing state and in the case at each point,
/// the structures' own wind and ice of the case from `weather`), each
/// flexible structure's ([`BodyDeflection`]; by id), and the structures
/// whose body could not be found, with why. None of it when the case is
/// not among `weather`.
///
/// Expected cost: one reference solve and one factorisation per flexible
/// structure (as one condensation each).
pub fn reference_bodies(
    line: &Line,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    state: &ReferenceState,
    weather: &[WeatherCase],
) -> (BTreeMap<String, BodyDeflection>, Vec<String>) {
    let analyses = Analyses::load_for(&types_moved(line, types, state), sections, line);
    if state.level == FEET_LEVEL {
        return bodies_of(line, types, &analyses, state, Bodies::Feet);
    }
    if state.each_section() {
        return bodies_of(
            line,
            types,
            &analyses,
            state,
            Bodies::Each(&each_weather(state, weather)),
        );
    }
    let Some(w) = weather.iter().find(|w| w.name == state.case) else {
        return (
            BTreeMap::new(),
            vec![format!("weather case \"{}\" not found", state.case)],
        );
    };
    bodies_of(line, types, &analyses, state, Bodies::One(&as_shown(w)))
}

/// The types of the structures `state` moves (those with a point in
/// it), as in `types`: the only models [`bodies_of`] reads (a real
/// library's others are not read; a state moving nothing reads none).
fn types_moved(
    line: &Line,
    types: &ohl_structures::StructureLibrary,
    state: &ReferenceState,
) -> ohl_structures::StructureLibrary {
    let mut needed = ohl_structures::StructureLibrary::default();
    let read = crate::route_types::reading_types(line);
    let line = &*read;
    for p in &state.points {
        if let Some(id) = line
            .structure(&p.structure)
            .and_then(|s| s.structure_type.as_deref())
            && needed.get(id).is_none()
            && let (Some(t), Some(path)) = (types.get(id), types.path(id))
        {
            let _ = needed.insert(path, t.clone());
        }
    }
    needed
}

/// [`reference_bodies`] with the models read; `w` [`Bodies::Feet`]: the
/// foot movements alone ([`FEET_LEVEL`]: no load, the elastic structure).
fn bodies_of(
    line: &Line,
    types: &ohl_structures::StructureLibrary,
    analyses: &Analyses,
    state: &ReferenceState,
    w: Bodies<'_>,
) -> (BTreeMap<String, BodyDeflection>, Vec<String>) {
    let mut by_structure: BTreeMap<&str, Vec<&ReferencePoint>> = BTreeMap::new();
    for p in &state.points {
        by_structure.entry(&p.structure).or_default().push(p);
    }
    let read = crate::route_types::reading_types(line);
    let line = &*read;
    let budget = ohl_structures_fe::default_budget();
    let one = match w {
        Bodies::One(w) => Some((w, LoadCase::from_weather(&w.name))),
        _ => None,
    };
    let items: Vec<(&str, Vec<&ReferencePoint>)> = by_structure.into_iter().collect();
    let answers = crate::flexibility::over_cores(
        &items,
        |(id, points)| -> Result<BodyDeflection, String> {
            let s = line
                .structure(id)
                .ok_or_else(|| format!("{id}: not in the line"))?;
            let t = s
                .structure_type
                .as_deref()
                .and_then(|t| types.get(t))
                .ok_or_else(|| format!("{id}: no structure type in the library"))?;
            let local =
                |f: ohl_line::Point| ohl_line::links::to_structure_axes(s.orientation_deg, f);
            let strung: Vec<(String, [f64; 3])> = points
                .iter()
                .map(|p| (p.label.clone(), local(p.strung)))
                .collect();
            let forces: Vec<(String, [f64; 3])> = points
                .iter()
                .map(|p| (p.label.clone(), local(p.force)))
                .collect();
            let own;
            let (w, case) = match (w, &one) {
                (Bodies::Feet, _) => {
                    // The foot movements alone.
                    return analyses
                        .deflected_body(t, Some(s), &[], &[], None, true, &budget)
                        .map_err(|e| format!("{id}: {e}"));
                }
                (Bodies::Each(each), _) => {
                    let w = each
                        .get(*id)
                        .ok_or_else(|| format!("{id}: its weather case not found"))?;
                    own = LoadCase::from_weather(&w.name);
                    (w, &own)
                }
                (_, Some((w, case))) => (*w, case),
                (Bodies::One(_), None) => unreachable!("one case: its load case made above"),
            };
            let body = case
                .in_structure_axes(w, line, s)
                .unwrap_or_else(|| case.clone());
            analyses
                .deflected_body(
                    t,
                    Some(s),
                    &strung,
                    &forces,
                    Some((&body, w)),
                    false,
                    &budget,
                )
                .map_err(|e| format!("{id}: {e}"))
        },
        None,
        None,
    );
    let mut bodies = BTreeMap::new();
    let mut failed = Vec::new();
    for ((id, _), a) in items.iter().zip(answers) {
        match a {
            Some(Ok(b)) => {
                bodies.insert((*id).to_owned(), b);
            }
            Some(Err(e)) => failed.push(e),
            None => failed.push(format!("{id}: not reached")),
        }
    }
    (bodies, failed)
}

/// The reference state's displacement of each structure's points in its
/// own axes (right of the line, ahead, up; m), and the largest, for
/// reports: (structure, label, local displacement).
pub fn moves_in_structure_axes(
    line: &Line,
    state: &ReferenceState,
) -> Vec<(String, String, [f64; 3])> {
    state
        .points
        .iter()
        .map(|p| {
            let orientation = line
                .structure(&p.structure)
                .map_or(0.0, |s| s.orientation_deg);
            (
                p.structure.clone(),
                p.label.clone(),
                ohl_line::links::to_structure_axes(orientation, p.displacement),
            )
        })
        .collect()
}

/// The level a state of the foot movements alone is said to be solved at
/// ([`solve_feet`]): 0, no calculation level (no wire, no load).
pub const FEET_LEVEL: u8 = 0;

/// The structures of `line` with measured foot movements moved by them
/// alone (decided 2026-11-16; the state used without a reference state,
/// [`ohl_line::reference::FeetState`]): each structure with a model on
/// its elastic model without loads, its supports moved
/// (`ohl_structures_fe::feet::on_supports`; a statically indeterminate one strained);
/// a pole about its base; a structure without a model as one body (its
/// foot `all`). Per attachment point (the placed structure's points and
/// wire points) its move in the line's axes; a structure whose movements
/// cannot be taken listed with why (as drawn: NOT ON THE SAFE SIDE, said).
/// Case empty, level [`FEET_LEVEL`]; its fingerprint the line's, the
/// structures' and the foot movements'.
///
/// Expected cost: one elastic solve (a factorisation) per structure with
/// foot movements; only their types' models read.
pub fn solve_feet(
    line: &Line,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
) -> ReferenceState {
    let started = Instant::now();
    // The models of the types of the structures with foot movements only
    // (a real library's others are not read).
    let mut needed = ohl_structures::StructureLibrary::default();
    let read = crate::route_types::reading_types(line);
    let typed = &*read;
    for s in &typed.structures {
        if s.foot_movements
            .as_ref()
            .is_none_or(ohl_line::feet::FootMovements::is_empty)
        {
            continue;
        }
        if let Some(id) = s.structure_type.as_deref()
            && needed.get(id).is_none()
            && let (Some(t), Some(path)) = (types.get(id), types.path(id))
        {
            let _ = needed.insert(path, t.clone());
        }
    }
    let analyses = Analyses::load_for(&needed, sections, line);
    let budget = ohl_structures_fe::default_budget();
    let mut points = Vec::new();
    let mut rigid = Vec::new();
    let mut notes = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for s in &typed.structures {
        if seen.contains(&s.id.as_str())
            || s.foot_movements
                .as_ref()
                .is_none_or(ohl_line::feet::FootMovements::is_empty)
        {
            continue;
        }
        seen.push(&s.id);
        let Some(t) = s.structure_type.as_deref().and_then(|t| types.get(t)) else {
            match one_body_moves(None, s) {
                Ok(moves) => points.extend(moves),
                Err(e) => rigid.push(ReferenceRigid {
                    structure: s.id.clone(),
                    reason: e,
                }),
            }
            continue;
        };
        match feet_moves(&analyses, t, s, &budget) {
            Ok((moves, n)) => {
                points.extend(moves);
                notes.extend(n.into_iter().map(|x| format!("{}: {x}", s.id)));
            }
            Err(e) => rigid.push(ReferenceRigid {
                structure: s.id.clone(),
                reason: e,
            }),
        }
    }
    let mut fingerprint = ReferenceFingerprint {
        line: line_fingerprint(line),
        feet: feet_fingerprint(line),
        ..ReferenceFingerprint::default()
    };
    fingerprint.structures = fingerprint_structures(&used_types(typed), types, sections);
    ReferenceState {
        case: String::new(),
        sections: BTreeMap::new(),
        structure_cases: BTreeMap::new(),
        level: FEET_LEVEL,
        fingerprint,
        points,
        rigid,
        notes,
        passes: 0,
        seconds: started.elapsed().as_secs_f64(),
    }
}

/// [`solve_feet`] kept by its inputs (the line's, the structures' and the
/// foot movements' fingerprints): made once while they do not change.
fn feet_kept(
    line: &Line,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    part: &mut StructuresPart,
) -> ReferenceState {
    static KEPT: std::sync::Mutex<Option<ReferenceState>> = std::sync::Mutex::new(None);
    let key = ReferenceFingerprint {
        line: line_fingerprint(line),
        feet: feet_fingerprint(line),
        structures: part.of(line, types, sections),
        ..ReferenceFingerprint::default()
    };
    let mut kept = KEPT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(state) = kept.as_ref()
        && state.fingerprint == key
    {
        return state.clone();
    }
    let state = solve_feet(line, types, sections);
    *kept = Some(state.clone());
    state
}

/// The labels of placed structure `s`'s attachment points (its points
/// and wire points, as the wire solve names its holders; the type's when
/// the structure is not resolved).
fn labels_of(s: &ohl_line::Structure, t: Option<&ohl_structures::StructureType>) -> Vec<String> {
    let mut labels: Vec<String> = s
        .points
        .iter()
        .map(|p| p.label.clone())
        .chain(s.wires.iter().map(|w| w.label.clone()))
        .collect();
    if labels.is_empty()
        && let Some(t) = t
    {
        labels = t
            .points
            .iter()
            .map(|p| p.label.clone())
            .chain(t.wires.iter().map(|w| w.label.clone()))
            .collect();
    }
    labels.sort();
    labels.dedup();
    labels
}

/// The moves of `s`'s points (type `t`) by its foot movements alone: on
/// its model (each point at its place, u + θ × r), its pole, or as one
/// body; with what was left out. Err: why they cannot be taken.
fn feet_moves(
    analyses: &Analyses,
    t: &ohl_structures::StructureType,
    s: &ohl_line::Structure,
    budget: &Budget,
) -> Result<(Vec<ReferencePoint>, Vec<String>), String> {
    let labels = labels_of(s, Some(t));
    let to_line = |d: [f64; 3]| ohl_line::links::from_structure_axes(s.orientation_deg, d);
    let point = |label: &str, d: [f64; 3]| ReferencePoint {
        structure: s.id.clone(),
        label: label.to_owned(),
        displacement: to_line(d),
        force: [0.0; 3],
        strung: [0.0; 3],
    };
    let extension = s.extension.as_deref();
    if let Some((model, ..)) = analyses.model_of(t, extension, &s.legs) {
        let model = model
            .as_ref()
            .map_err(|e| format!("its model could not be read: {e}"))?;
        // Its design code's plugin not found: not solved (2026-11-18).
        if let Some(e) = analyses.plugin_error_of(t, extension, &s.legs) {
            return Err(e.clone());
        }
        let feet = crate::feet::on_model(model, Some(s))?.unwrap_or_default();
        let u = ohl_structures_fe::condense::deflect_full(
            model,
            &ohl_structures_fe::condense::Linearisation::Unloaded,
            &[],
            &feet.prescribed,
            budget,
        )
        .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        let mut missing = Vec::new();
        for l in &labels {
            let link = crate::flexibility::placed_link(Some(s), l);
            match model.attachment_place(l, &link) {
                Some((n, offset)) => out.push(point(
                    l,
                    ohl_structures_fe::condense::place_displacement(u[n], offset),
                )),
                None => missing.push(l.clone()),
            }
        }
        let mut notes = feet.notes;
        if !missing.is_empty() {
            notes.push(format!(
                "NOT ON THE SAFE SIDE: point(s) {} on no joint of the model: kept as drawn, \
                 so the lean of the structure there is left out and the wire can come closer \
                 than shown; link the point(s) to a joint",
                missing.join(", ")
            ));
        }
        return Ok((out, notes));
    }
    if analyses.pole_of(&t.id).is_some() {
        let base = crate::feet::on_pole(Some(s))?.unwrap_or([0.0; 6]);
        let foot = ohl_line::feet::FootMovement {
            joint: ohl_line::feet::POLE_BASE.into(),
            translation: [base[0], base[1], base[2]],
            tilt_deg: [base[4].to_degrees(), (-base[3]).to_degrees()],
        };
        let out = labels
            .iter()
            .filter_map(|l| Some(point(l, foot.rigid_at(t.point_local(l, None)?))))
            .collect();
        return Ok((out, Vec::new()));
    }
    Ok((one_body_moves(Some(t), s)?, Vec::new()))
}

/// The moves of `s`'s points (type `t`, none: untyped — its own points)
/// as one body ([`crate::feet::as_one_body`]). Err: why not.
fn one_body_moves(
    t: Option<&ohl_structures::StructureType>,
    s: &ohl_line::Structure,
) -> Result<Vec<ReferencePoint>, String> {
    let Some(foot) = crate::feet::as_one_body(Some(s))? else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for l in labels_of(s, t) {
        let local = match t {
            Some(t) => t.point_local(&l, s.extension.as_deref()),
            None => s
                .point(&l)
                .map(|p| p.position)
                .or_else(|| s.wires.iter().find(|w| w.label == l).map(|w| w.position))
                .map(|p| {
                    let d = [
                        p[0] - s.position[0],
                        p[1] - s.position[1],
                        p[2] - s.position[2],
                    ];
                    ohl_line::links::to_structure_axes(s.orientation_deg, d)
                }),
        };
        let Some(r) = local else { continue };
        out.push(ReferencePoint {
            structure: s.id.clone(),
            label: l,
            displacement: ohl_line::links::from_structure_axes(s.orientation_deg, foot.rigid_at(r)),
            force: [0.0; 3],
            strung: [0.0; 3],
        });
    }
    Ok(out)
}
