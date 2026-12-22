// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl tensions`: the wire tension check ([`ohl_clearance::tension`]) by
//! the `[[tension_rule]]` tables of a rule file — every span of every wire
//! in each weather case of a rule: tension, allowed (factor × RTS, or the
//! rule's tension or catenary constant), usage, pass or fail, the largest
//! usage first; CSV with `--csv`.
//!
//! `--sag-to-limits` (roadmap O22 item 3): first finds, for each section
//! in the blocks, the largest stringing tension the rules allow
//! ([`ohl_clearance::tension::sag_to_limits`]), then checks the line so
//! sagged; `--write` writes the stringings found back to the line or
//! project file.
//!
//! The rule file's `[check] local = true` (**Use local conditions** of
//! Checks › Wire tensions): the line with its structures' local wind for
//! strength and wire ice on their spans, as the window computes it
//! ([`local_conditions`]); the output says whether they were taken.

use std::path::PathBuf;

use clap::Args;
use ohl_clearance::rules::RuleSet;
use ohl_clearance::tension;

use crate::analysis_run::{CaseArgs, ModelArgs, cases, check_level, load_with_structures};

/// `ohl tensions`.
#[derive(Args)]
pub struct TensionsArgs {
    #[command(flatten)]
    pub model: ModelArgs,
    #[command(flatten)]
    pub cases: CaseArgs,
    /// Rule file (.ohlr) with `[[tension_rule]]` tables.
    #[arg(long)]
    pub rules: PathBuf,
    /// Write every row as CSV here.
    #[arg(long)]
    pub csv: Option<PathBuf>,
    /// Sag to the limits before checking: give each section in the blocks
    /// the largest stringing tension (at its stringing temperature and
    /// condition) that keeps every tension rule — the tightest line the
    /// rules allow: the least sag and the highest structure loads, so
    /// check clearances and structures after it. About 40 trial solves
    /// of a section per weather case of the rules (seconds per section).
    /// Nothing is written without --write.
    #[arg(long)]
    pub sag_to_limits: bool,
    /// With --sag-to-limits: only these sections (ids, comma separated;
    /// default: every section in the blocks). The others stay as they are.
    #[arg(long, value_delimiter = ',', requires = "sag_to_limits")]
    pub sections: Vec<String>,
    /// With --sag-to-limits: write the stringings found back to the file
    /// (a line file is rewritten; in a project each is one logged,
    /// undoable change of `--user`). Without it the file is not touched
    /// and the stringings are printed.
    #[arg(long, requires = "sag_to_limits")]
    pub write: bool,
    /// With --write into a project: the user the changes are logged as.
    #[arg(long, default_value = "ohl tensions", requires = "write")]
    pub user: String,
    /// With --sag-to-limits: seconds a section may take; when reached the
    /// tension found so far is given (within the rules, not the tightest)
    /// and said.
    #[arg(long, default_value_t = tension::SAG_TO_LIMITS_SECONDS, requires = "sag_to_limits")]
    pub seconds: u64,
}

/// `--sag-to-limits`: sags the sections of `line` to the rules' limits,
/// prints what was found, writes it back with `--write`; the line so
/// sagged (to be checked).
fn sag_to_limits(
    a: &TensionsArgs,
    line: &ohl_line::Line,
    library: &ohl_cables::Library,
    rules: &[tension::TensionRule],
    cases: &[ohl_weather::WeatherCase],
) -> Result<ohl_line::Line, String> {
    let budget = ohl_core::budget::Budget::new()
        .time_limit(std::time::Duration::from_secs(a.seconds.max(1)));
    let sagged = tension::sag_to_limits(
        line,
        library,
        rules,
        cases,
        &a.sections,
        &Default::default(),
        &budget,
    );
    println!("Sag to limits:");
    for n in &sagged.notes {
        println!("  note: {n}");
    }
    for s in &sagged.sections {
        let Some(ohl_line::Stringing::Tension {
            horizontal_tension,
            temperature,
            condition,
        }) = &s.stringing
        else {
            println!("  {:<12} {}", s.section, s.notes.join("; "));
            continue;
        };
        let governs = s.governing.as_ref().map_or(String::new(), |g| {
            format!(
                "governed by \"{}\" in {}, span {} ({:.2} %)",
                rules[g.rule].name,
                ohl_clearance::calculation::label(&g.case, g.calculation),
                g.span + 1,
                100.0 * g.usage
            )
        });
        println!(
            "  {:<12} {:.3} kN {} at {} °C — {governs}; {} trials",
            s.section,
            horizontal_tension / 1000.0,
            condition.label(),
            temperature,
            s.trials
        );
        for (rule, usage) in &s.usages {
            println!("    {:<24} {:>7.2} %", rules[*rule].name, 100.0 * usage);
        }
        for n in &s.notes {
            println!("    note: {n}");
        }
    }
    // The initial tensions of the values that hold after creep or load.
    for n in ohl_line::solve::final_stringing_notes(
        &sagged.line,
        library,
        &ohl_wirefe::default_fe_budget(),
    ) {
        println!("  stringing: {n}");
    }
    let found: Vec<(&str, &ohl_line::Stringing)> = sagged.stringings().collect();
    if a.write {
        write_back(a, &found)?;
    } else if !found.is_empty() {
        println!("  not written (give --write); the stringings found:");
        for (id, s) in &found {
            println!(
                "    {id}: {}",
                serde_json::to_string(s).map_err(|e| e.to_string())?
            );
        }
    }
    Ok(sagged.line.clone())
}

/// Writes the stringings found back: a line file is read again as stored
/// (its structure types unresolved), changed and rewritten; a project
/// takes one logged change per section.
fn write_back(a: &TensionsArgs, found: &[(&str, &ohl_line::Stringing)]) -> Result<(), String> {
    let file = &a.model.file;
    if found.is_empty() {
        println!("  nothing to write");
        return Ok(());
    }
    if crate::project::is_project(file) {
        let mut session = ohl_session::Session::open(file).map_err(|e| e.to_string())?;
        for (id, s) in found {
            session
                .apply(
                    &a.user,
                    ohl_session::Command::SetStringing {
                        section: (*id).to_owned(),
                        stringing: (*s).clone(),
                    },
                )
                .map_err(|e| format!("section {id}: {e}"))?;
        }
    } else {
        let mut stored = ohl_line::Line::load(file).map_err(|e| e.to_string())?;
        for (id, s) in found {
            let section = stored
                .sections
                .iter_mut()
                .find(|x| x.id == *id)
                .ok_or_else(|| format!("no section {id} in {}", file.display()))?;
            section.stringing = (*s).clone();
        }
        std::fs::write(file, stored.to_json()).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    println!(
        "  written: {} stringing{} in {}",
        found.len(),
        if found.len() == 1 { "" } else { "s" },
        file.display()
    );
    Ok(())
}

/// The line the check computes on: with `ticked` (the rule file's
/// `[check] local`) its structures' local wind for strength and wire ice
/// on their spans ([`ohl_line::local::localized`], as the window), else
/// as it is; and what to say about it. A span's own local wind and ice
/// always count.
fn local_conditions(line: ohl_line::Line, ticked: bool) -> (ohl_line::Line, Vec<String>) {
    let n = line
        .structures
        .iter()
        .filter(|s| !s.local.is_empty())
        .count();
    let own: usize = line
        .sections
        .iter()
        .map(|s| {
            let spans = s.wind_factors.iter().chain(&s.ice_factors).map(|f| f.span);
            spans.collect::<std::collections::BTreeSet<_>>().len()
        })
        .sum();
    // What counts without any structure's.
    let rest = if own == 0 {
        "the weather cases as written".to_owned()
    } else {
        format!("only the own local wind and ice of {own} span(s) taken, as always")
    };
    let (line, note) = match (ticked, n) {
        (true, 0) => (
            line,
            format!("local conditions asked by the rule file: no structure gives any — {rest}"),
        ),
        (true, _) => {
            let note = format!(
                "local conditions taken (wind for strength, wire ice): {n} structure(s), spans {}",
                line.solver.local_spans.as_str()
            );
            let line = ohl_line::local::localized(&line, ohl_line::local::Purpose::Strength);
            (line, note)
        }
        (false, 0) => (
            line,
            format!("local conditions: no structure gives any — {rest}"),
        ),
        (false, _) => {
            let more = line.structures.iter().any(|s| {
                [s.local.wind_static, s.local.wire_ice]
                    .iter()
                    .any(|f| f.is_some_and(|f| f > 1.0))
            });
            let safe = if more {
                "NOT ON THE SAFE SIDE (local conditions not taken): a structure's local wind or \
                 ice factor is above 1, its spans carry more than the weather cases as written. "
            } else {
                ""
            };
            (
                line,
                format!(
                    "{safe}local conditions not taken, {n} structure(s) give some. To take them, \
                     give `local = true` under [check] in the rule file (Use local conditions in \
                     Checks › Wire tensions)"
                ),
            )
        }
    };
    let mut notes = vec![note];
    // The spans the line computed on gives less than the case.
    for (what, load, pick) in [("wind", "wind", 0), ("ice", "ice or snow on the wires", 1)] {
        let factors = line
            .sections
            .iter()
            .flat_map(|s| [&s.wind_factors, &s.ice_factors][pick].iter())
            .map(|f| f.factor)
            .filter(|f| *f < 1.0);
        let (n, least) = factors.fold((0, 1.0_f64), |(n, l), f| (n + 1, l.min(f)));
        if n > 0 {
            notes.push(format!(
                "NOT ON THE SAFE SIDE (local {what}): a factor below 1 on {n} span(s), the \
                 smallest {least}: they take less than the weather case's {load}. Unsafe if the \
                 shelter is not there for every direction and season, or is lost, or if the \
                 design code allows no less than the case. Safe where a study of the site gives \
                 the factor and the code allows it"
            ));
        }
    }
    (line, notes)
}

/// Runs `ohl tensions`: whether every span is within its allowed tension.
pub fn run(a: &TensionsArgs) -> Result<bool, String> {
    let set = RuleSet::load(&a.rules)?;
    if set.tension_rules.is_empty() {
        return Err(format!(
            "{}: no [[tension_rule]] in the rule file",
            a.rules.display()
        ));
    }
    let mut l = load_with_structures(&a.model)?;
    let chosen = cases(&a.cases, &mut l.line)?;
    let (line, notes) = local_conditions(l.line, set.check.as_ref().is_some_and(|c| c.local));
    l.line = line;
    for n in &notes {
        println!("note: {n}");
    }
    if a.sag_to_limits {
        if !l.line.solver.structures.is_default() {
            println!(
                "note: --sag-to-limits finds the stringings on the rigid solve (calculation \
                 level 2); the check after it takes the line's level"
            );
        }
        l.line = sag_to_limits(a, &l.line, &l.library, &set.tension_rules, &chosen)?;
    }
    // The line's calculation level (or --structures-as): at level 3 each
    // case solved rigid and flexible, the worse kept.
    let level = check_level(&l, &chosen)?;
    let (solved, tally) = crate::analysis_run::solve_for_rules(
        &l.line,
        &l.library,
        &chosen,
        &set.tension_rules,
        |r, c| r.applies(c),
        |r| r.calculation,
        &level,
    );
    let (line, library) = (&l.line, &l.library);
    let views: Vec<(
        &str,
        ohl_clearance::calculation::Calc,
        &[ohl_line::solve::SectionShape],
    )> = solved
        .iter()
        .map(|s| (s.case.as_str(), s.calc, s.rigid.as_slice()))
        .collect();
    let mut report = tension::check(
        line,
        library,
        &views,
        &set.tension_rules,
        &Default::default(),
    );
    let mut change = None;
    if level.setup.is_some() {
        let flexible: Vec<(
            &str,
            ohl_clearance::calculation::Calc,
            &[ohl_line::solve::SectionShape],
        )> = solved
            .iter()
            .filter_map(|s| Some((s.case.as_str(), s.calc, s.flexible.as_deref()?)))
            .collect();
        let at_level = tension::check(
            line,
            library,
            &flexible,
            &set.tension_rules,
            &Default::default(),
        );
        (report, change) = tension::envelope(report, at_level, level.level.number());
    }
    report.notes.splice(0..0, level.notes(&tally, change));
    for n in &report.notes {
        println!("  note: {n}");
    }
    println!(
        "{:<24} {:<16} {:<12} {:>4} {:>11} {:>11} {:>8} status",
        "rule", "case", "section", "span", "tension kN", "allowed kN", "usage %"
    );
    for r in &report.rows {
        // At level 3 or 4: both solves' tensions, the larger checked.
        let n = level.level.number();
        let both = r.levels.map_or(String::new(), |[a, b]| {
            format!(
                "  (rigid {:.2} / level {n} {:.2} kN)",
                a / 1000.0,
                b / 1000.0
            )
        });
        println!(
            "{:<24} {:<16} {:<12} {:>4} {:>11.2} {:>11.2} {:>8.1} {}{both}",
            set.tension_rules[r.rule].name,
            ohl_clearance::calculation::label(&r.case, r.calculation),
            r.section,
            r.span + 1,
            r.tension / 1000.0,
            r.allowed / 1000.0,
            100.0 * r.usage,
            if r.passes() { "pass" } else { "FAIL" }
        );
    }
    let failed = report.failures().count();
    println!(
        "{} spans × cases × rules checked, {failed} above the allowed tension",
        report.rows.len()
    );
    if let Some(path) = &a.csv {
        std::fs::write(path, report.csv(&set.tension_rules, line))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        println!("written: {}", path.display());
    }
    Ok(failed == 0)
}
