// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The line's reference state of the structures on the command line (plan
//! of 2026-11-15, phase 5b; in active development): `--structure-reference
//! use` (default) checks the stored state against the libraries and the
//! weather cases of the run and, current, every level-2 solve of the run
//! takes the structures as deflected in the reference case; `ignore` sets
//! it aside (the structures as drawn). A state out of date or not
//! checkable is never used — said. `ohl line --solve-reference CASE`
//! solves one (at calculation level 3, or 4 when the line's setting or
//! `--structures-as` is full) for the run, and `--save-reference
//! FILE` writes the line with it. `--solve-reference "each section's own
//! case"` solves the reference of that name (decided 2026-12-06: each
//! section in its own conditions from the Sections table — its first
//! display case, else still air without ice, its conductor temperature
//! replaced by its display temperature; a section with neither refused,
//! listed), and `--keep-reference USER` keeps the state solved in the
//! project (one logged, undoable command as USER), as Solve and keep does
//! in OHL-Design.

use std::path::Path;
use std::sync::Mutex;

use ohl_line::Line;
use ohl_line::reference::{ReferenceStatus, StructureReference};
use ohl_weather::WeatherCase;

/// `--structure-reference`: `use` (true) or `ignore` (false).
pub(crate) fn parse_use(text: &str) -> Result<bool, String> {
    match text.trim() {
        "use" => Ok(true),
        "ignore" => Ok(false),
        other => Err(format!("structure reference \"{other}\": use or ignore")),
    }
}

/// Why a state is set aside by `--structure-reference ignore`.
pub(crate) const IGNORED: &str = "ignored by --structure-reference ignore";

/// What a run checks a reference state against, kept from the reading of
/// the line until its weather cases are read ([`checked`]).
pub(crate) struct Inputs {
    pub library: ohl_cables::Library,
    pub types: ohl_structures::StructureLibrary,
    pub sections: ohl_sections::SectionLibrary,
    pub use_it: bool,
}

/// The inputs of the line read last (one line per run).
static INPUTS: Mutex<Option<Inputs>> = Mutex::new(None);

/// Keeps `inputs` for [`checked`] (a line with a reference case).
pub(crate) fn keep(inputs: Inputs) {
    *INPUTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(inputs);
}

/// Gives `line` the weather of its creep and load cases, and of its routes'
/// own, from `weather` (all the file's); those named and not there are said:
/// without them the wires after creep or load sag less than they should, or
/// do not solve.
pub(crate) fn give_weather(line: &mut Line, weather: &[WeatherCase]) {
    line.set_weather_cases(weather);
    let missing = line.missing_condition_cases();
    if !missing.is_empty() && line.has_final_wires() {
        println!(
            "note: NOT ON THE SAFE SIDE for the wires after creep or load: creep-stretch weather \
             cases not in the weather case file: {}. Left out, the sag can be too small; to be \
             safe, add them to the file or change Criteria \u{203a} Creep-Stretch",
            missing.join(", ")
        );
    }
}

/// `line`'s reference state checked against the inputs kept when it was
/// read ([`keep`]) and the weather cases `weather` (all the file's), the
/// note printed; nothing without a reference case or foot movements.
pub(crate) fn checked(line: &mut Line, weather: &[WeatherCase]) {
    if line.reference.is_none() && !line.has_foot_movements() {
        return;
    }
    let inputs = INPUTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match inputs.as_ref() {
        Some(i) => check(line, &i.library, &i.types, &i.sections, weather, i.use_it),
        None => print_note(line),
    }
}

/// `line`'s reference state checked (`use_it`) or set aside, the note
/// printed; nothing without a reference case.
pub(crate) fn check(
    line: &mut Line,
    library: &ohl_cables::Library,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    weather: &[WeatherCase],
    use_it: bool,
) {
    if line.reference.is_none() && !line.has_foot_movements() {
        return;
    }
    if use_it {
        ohl_loads::reference::check_reference(line, library, types, sections, weather);
    } else {
        if let Some(r) = line.reference.as_mut()
            && r.state.is_some()
        {
            r.status = ReferenceStatus::SetAside(IGNORED.to_owned());
        }
        // The foot movements too: the structures as drawn.
        line.feet_state = ohl_line::reference::FeetState {
            state: None,
            status: ReferenceStatus::SetAside(IGNORED.to_owned()),
        };
    }
    print_note(line);
}

/// Whether `case` names the reference of each section's own case
/// (`"each section's own case"`, any letter case; the name of the window's
/// choice too).
pub(crate) fn is_each_section(case: &str) -> bool {
    let c = case.trim().to_lowercase();
    c == ohl_loads::reference::EACH_SECTION_CASE || c == "each section's own case (sections table)"
}

/// Prints the line's reference note.
fn print_note(line: &Line) {
    if let Some(n) = line.reference_note() {
        println!("note: {n}");
    }
}

/// `--solve-reference CASE`: `line`'s structures solved in weather case
/// `case` (among `weather`) at calculation level 3 (4 when the line's
/// setting is full structures) and kept as its
/// reference state for this run (checked current, so the run's level-2
/// solves take it unless `use_it` is false), the points' largest moves
/// and the times printed; written with the line to `save` when given.
#[allow(clippy::too_many_arguments)]
pub(crate) fn solve(
    line: &mut Line,
    library: &ohl_cables::Library,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    weather: &[WeatherCase],
    case: &str,
    use_it: bool,
    save: Option<&Path>,
    keep: Option<(&Path, &str)>,
) -> Result<(), String> {
    let each = is_each_section(case);
    let mut weather = weather.to_vec();
    let solved = if each {
        // Each section in its own conditions (the Sections table's, saved
        // with the line): no line's case for the sections without — they
        // are refused, listed.
        let own = ohl_loads::reference::section_conditions(line, &weather, None);
        for note in own.notes() {
            println!("note: {note}");
        }
        weather.clone_from(&own.weather);
        ohl_loads::reference::solve_reference_each_section(
            line,
            library,
            types,
            sections,
            &own.weather,
            &own.own,
            &ohl_wirefe::default_fe_budget(),
            None,
            None,
        )
    } else {
        ohl_loads::reference::solve_reference(
            line,
            library,
            types,
            sections,
            &weather,
            case,
            &ohl_wirefe::default_fe_budget(),
            None,
            None,
        )
    }
    .map_err(|e| format!("reference case \"{case}\": {e}"))?;
    let weather = &weather[..];
    let s = &solved.state;
    println!(
        "reference {} solved at calculation level {} in {:.1?} (structures set up \
         {:.1?}, coupled solve {:.1?} in {} passes; deflected bodies {:.1?}): {} points of {} \
         structures moved, {} structures as drawn",
        s.named(),
        s.level,
        solved.setup + solved.solve + solved.drawing,
        solved.setup,
        solved.solve,
        s.passes,
        solved.drawing,
        s.points.len(),
        solved.bodies.len(),
        s.rigid.len()
    );
    let mut largest: std::collections::BTreeMap<&str, (f64, [f64; 3], String)> = Default::default();
    let local = ohl_loads::reference::moves_in_structure_axes(line, s);
    for (structure, label, u) in &local {
        let d = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
        let e = largest
            .entry(structure.as_str())
            .or_insert((0.0, [0.0; 3], String::new()));
        if d >= e.0 {
            *e = (d, *u, label.clone());
        }
    }
    for (structure, (d, u, label)) in &largest {
        println!(
            "  {structure}: largest move {:.1} mm at {label} (transverse {:+.1}, longitudinal \
             {:+.1}, vertical {:+.1} mm)",
            d * 1e3,
            u[0] * 1e3,
            u[1] * 1e3,
            u[2] * 1e3
        );
    }
    for r in &s.rigid {
        println!("  {} as drawn: {}", r.structure, r.reason);
    }
    for f in &solved.bodies_failed {
        println!("  body not drawn deflected: {f}");
    }
    let mut reference = if each {
        StructureReference::each_section()
    } else {
        StructureReference::new(case)
    };
    reference.state = Some(solved.state);
    if let Some((project, user)) = keep {
        let mut session = ohl_session::Session::open(project)
            .map_err(|e| format!("{}: {e}", project.display()))?;
        let command = session.reference_command(Some(reference.clone()));
        let applied = session
            .apply(user, command)
            .map_err(|e| format!("{}: {e}", project.display()))?;
        println!(
            "reference state kept in {} (log entry {}, as {user}; undo it like any edit)",
            project.display(),
            applied.seq
        );
    }
    line.reference = Some(reference);
    if let Some(path) = save {
        ohl_files::write_whole(path, line.to_json().as_bytes())
            .map_err(|e| format!("{}: {e}", path.display()))?;
        println!(
            "line with its reference state written to {}",
            path.display()
        );
    }
    check(line, library, types, sections, weather, use_it);
    Ok(())
}
