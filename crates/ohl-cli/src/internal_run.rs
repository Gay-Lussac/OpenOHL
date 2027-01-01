// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl internal`: the internal clearances ([`ohl_clearance::internal`])
//! by the `[[internal_rule]]` tables of a rule file — at every structure
//! with a body (levels 2 and 3), the conductors near it, its jumpers, its
//! strings' wire points and the electrified volumes on its strings (the
//! insulator library's shapes, the strings' own) as solved in each weather
//! case of a rule, against every member of the body and the grounded
//! volumes; the worst first; CSV with `--csv`.

use std::path::PathBuf;

use clap::Args;
use ohl_clearance::internal;
use ohl_clearance::rules::RuleSet;

use crate::analysis_run::{CaseArgs, ModelArgs, cases};
use crate::verdict::{Verdict, left_out_words};

/// `ohl internal`.
#[derive(Args)]
pub struct InternalArgs {
    #[command(flatten)]
    pub model: ModelArgs,
    #[command(flatten)]
    pub cases: CaseArgs,
    /// Rule file (.ohlr) with `[[internal_rule]]` tables.
    #[arg(long)]
    pub rules: PathBuf,
    /// Cross-section library (the members' profiles: their surfaces;
    /// default: the project's, else the `Sections` folder next to the
    /// line, else the shipped one).
    #[arg(long)]
    pub sections: Option<PathBuf>,
    /// Write every row as CSV here.
    #[arg(long)]
    pub csv: Option<PathBuf>,
    /// Stop after this many seconds (the exit clause).
    #[arg(long, default_value_t = 600)]
    pub time_limit: u64,
}

/// The check's result, and what it was made from.
pub struct Checked {
    /// The line (as drawn: its structures rigid).
    pub line: ohl_line::Line,
    /// The rows, the structures not checked, the notes.
    pub report: internal::InternalReport,
    /// The views at its worst rows and each rule's lowest (the internal
    /// clearance report, O34 part 3), made while the cases are solved.
    pub views: Vec<ohl_clearance::internal_view::InternalView>,
    /// The rules.
    pub rules: Vec<internal::InternalRule>,
    /// The wire library (its notes).
    pub library: ohl_cables::Library,
}

/// Runs `ohl internal`: whether every part keeps its distance.
pub fn run(a: &InternalArgs) -> Result<Verdict, String> {
    let Checked {
        line,
        report,
        rules,
        library,
        ..
    } = check(a)?;
    for (s, why) in &report.not_checked {
        println!("  {}: {s}: {why}", ohl_clearance::not_checked::MARK);
    }
    for n in report
        .notes
        .iter()
        .chain(&ohl_line::bimetallic_notes(&line, &library))
    {
        println!("  note: {n}");
    }
    println!(
        "{:<20} {:<16} {:<10} {:<28} {:<28} {:>10} {:>10} {:<12} status",
        "rule", "case", "structure", "part", "member or shape", "distance", "required", "to"
    );
    for r in &report.rows {
        let d = ohl_clearance::written::decimals(r.distance, r.required, 3);
        println!(
            "{:<20} {:<16} {:<10} {:<28} {:<28} {:>8.d$} m {:>8.d$} m {:<12} {}",
            rules[r.rule].label(),
            r.case_words(),
            r.structure,
            r.part.to_string(),
            Some(r.against())
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| "-".into()),
            r.distance,
            r.required,
            if r.to_surface {
                "surface"
            } else {
                "centre line"
            },
            if r.pass() { "pass" } else { "FAIL" }
        );
    }
    let failed = report.failures().count();
    let left_out = report.left_out();
    println!(
        "{} parts × structures × cases checked, {failed} too near{}",
        report.rows.len(),
        left_out_words(left_out)
    );
    if let Some(path) = &a.csv {
        std::fs::write(path, report.csv(&rules)).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("written: {}", path.display());
    }
    Ok(Verdict::of(failed, left_out))
}

/// The check of `ohl internal` (and `ohl report internal`): the rule
/// file's internal rules on the line's structures with a body, in each
/// case of the rules; the views at its rows while the cases are solved.
pub fn check(a: &InternalArgs) -> Result<Checked, String> {
    let set = RuleSet::load(&a.rules)?;
    if set.internal_rules.is_empty() {
        return Err(format!(
            "{}: no [[internal_rule]] in the rule file",
            a.rules.display()
        ));
    }
    let libs = crate::project::Libraries::resolve(
        &a.model.file,
        crate::project::GivenLibraries {
            cables: a.model.library.as_deref(),
            structures: a.model.structures.as_deref(),
            insulators: a.model.insulators.as_deref(),
            sections: a.sections.as_deref(),
        },
    )?;
    let mut line = crate::project::load_line(&a.model.file)?;
    let mut bodies = ohl_structures_fe::drawn::Bodies::default();
    let mut types = ohl_structures::StructureLibrary::default();
    // The insulator library: the volumes on the strings.
    let insulators =
        ohl_structures::InsulatorLibrary::load_dir(&libs.insulators).map_err(|e| e.to_string())?;
    if line.structures.iter().any(|s| s.structure_type.is_some()) {
        let structures = ohl_structures::StructureLibrary::load_dir(&libs.structures)
            .map_err(|e| e.to_string())?;
        line = line
            .resolve(&structures, &insulators)
            .map_err(|e| e.to_string())?;
        let sections = match libs
            .sections
            .clone()
            .or_else(|| Some(ohl_core::files::shipped_library("sections")).filter(|p| p.is_dir()))
        {
            Some(p) => ohl_sections::SectionLibrary::load(&p).unwrap_or_else(|e| {
                println!(
                    "  note: cross-section library not read ({e}): the members to their centre lines"
                );
                Default::default()
            }),
            None => Default::default(),
        };
        bodies = crate::project::bodies_with_legs(
            ohl_structures_fe::drawn::Bodies::load(&structures, &sections),
            &line,
            &structures,
            &sections,
        );
        types = structures;
    } else if ohl_session::libraries::needed(&line) {
        line = line
            .resolve(&Default::default(), &insulators)
            .map_err(|e| e.to_string())?;
    }
    let library = crate::wires::load(&libs.cables)?;
    let chosen = cases(&a.cases, &mut line)?;
    // The structures and their strings as drawn: the body is not
    // deflected in the check (a reference state set aside, said).
    let line = line
        .as_drawn(
            "internal clearances keep the structures and their strings as drawn: the structure \
             body is not deflected in the check",
        )
        .into_owned();
    if let Some(n) = line.reference_note() {
        println!("note: {n}");
    }
    let (line, mut local) = crate::local::conditions(
        line,
        ohl_line::local::Purpose::Clearance,
        &chosen,
        crate::local::asked(a.cases.local, &set),
        crate::local::TO_TAKE,
    );
    let mut solved = Vec::new();
    let mut not_solved: Vec<String> = Vec::new();
    for case in &chosen {
        if !set.internal_rules.iter().any(|r| r.applies(&case.name)) {
            continue;
        }
        let mut shapes = Vec::new();
        for (section, r) in line
            .sections
            .iter()
            .zip(ohl_line::solve::solve_line(&line, &library, case))
        {
            match ohl_clearance::implausible::real_section(&line, section, &library, case, r) {
                Ok(s) => shapes.push(s),
                Err(e) => not_solved.push(format!(
                    "{}: \"{}\": section {} not solved: {e}",
                    ohl_clearance::not_checked::MARK,
                    case.name,
                    section.id
                )),
            }
        }
        let mut jumpers = Vec::new();
        for (j, r) in line
            .jumpers
            .iter()
            .zip(ohl_loads::jumper_sets::solve_jumpers(
                &line, &library, case, &shapes,
            ))
        {
            match ohl_clearance::implausible::real_jumper(r) {
                Ok(s) => jumpers.push(s),
                Err(e) => not_solved.push(format!(
                    "{}: \"{}\": jumper {} not solved: {e}",
                    ohl_clearance::not_checked::MARK,
                    case.name,
                    j.id
                )),
            }
        }
        solved.push((case, shapes, jumpers));
    }
    let reading = ohl_loads::route_types::reading_types(&line);
    let mut placed = internal::structure_bodies(&reading, &bodies);
    // Strings that lost the shapes their type gives them (2026-12-27).
    let with_body: std::collections::HashSet<&str> =
        placed.iter().map(|b| b.structure.as_str()).collect();
    let lost = ohl_clearance::internal_shapes::lost(&reading, &types, &insulators, |id| {
        with_body.contains(id)
    });
    local.extend(lost.iter().map(ohl_clearance::internal_shapes::Lost::note));
    drop(with_body);
    // The equipment on them, measured to as the members (2026-12-28).
    local.extend(ohl_clearance::internal_equipment::place(
        &mut placed,
        &reading,
        &types,
    ));
    drop(reading);
    let fits = internal::string_fits(&line, &insulators);
    // The sections and jumpers on routes of several parameter sets under each
    // other one (2027-01-01).
    let with_body = placed.iter().map(|b| b.structure.as_str()).collect();
    let sets = ohl_clearance::internal_sets::Sets::of(&line, &insulators, &with_body);
    drop(with_body);
    let of_sets = match &sets {
        Some(sets) => {
            let solved: Vec<_> = (solved.iter().map(|(c, s, j)| (*c, &**s, &**j))).collect();
            sets.solve(&line, &library, &solved, &|| false)?
        }
        None => Vec::new(),
    };
    not_solved.extend(of_sets.iter().flat_map(|s| s.not_solved.iter().cloned()));
    let views: Vec<internal::SolvedCase> = solved
        .iter()
        .enumerate()
        .map(|(k, (c, s, j))| internal::SolvedCase {
            name: &c.name,
            wind: c.wind_pressure.si() > 0.0,
            sections: s,
            jumpers: j,
            sets: of_sets.get(k),
        })
        .collect();
    let budget = ohl_core::budget::Budget::new()
        .time_limit(std::time::Duration::from_secs(a.time_limit.max(1)));
    let mut report = internal::check(
        &line,
        &views,
        &placed,
        &fits,
        &set.internal_rules,
        &Default::default(),
        &budget,
    )?;
    local.extend(wind_study_note(&line, &chosen));
    report.notes.splice(0..0, local);
    let gone = crate::analysis_run::cases_gone(&a.cases, &set.internal_rules)?;
    report.notes.splice(0..0, gone);
    let rest = crate::analysis_run::check_not_taken(&set, &line);
    report.notes.splice(0..0, rest);
    report.notes.splice(0..0, not_solved);
    let views = ohl_clearance::internal_view::views(&report, &views, &placed);
    Ok(Checked {
        line,
        report,
        views,
        rules: set.internal_rules,
        library,
    })
}

/// What the check says of the structures' **wind study** (the pressure a
/// study gives at a structure, 2026-11-04), which it does not take: NOT ON
/// THE SAFE SIDE where one is above a case with wind of `cases`.
fn wind_study_note(line: &ohl_line::Line, cases: &[ohl_weather::WeatherCase]) -> Option<String> {
    let studies: Vec<f64> = line
        .structures
        .iter()
        .filter_map(|s| s.local.wind_study)
        .collect();
    let most = studies.iter().copied().reduce(f64::max)?;
    let least = cases
        .iter()
        .map(|c| c.wind_pressure.si())
        .filter(|p| *p > 0.0)
        .reduce(f64::min)?;
    let safe = if most > least {
        format!(
            "NOT ON THE SAFE SIDE (wind study not taken): it gives up to {most} Pa, more than a \
             weather case's {least} Pa, and the wires swing nearer to the structure than \
             checked. "
        )
    } else {
        String::new()
    };
    Some(format!(
        "{safe}wind study of {} structure(s) not taken. Checks › Internal clearances in \
         OHL-Design takes it (Use local conditions)",
        studies.len()
    ))
}
