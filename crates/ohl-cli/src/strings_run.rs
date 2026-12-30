// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl strings`: the string check ([`ohl_clearance::strings`]) by the
//! `[[string_rule]]` tables of a rule file — every string in each weather
//! case of a rule: its load against its own maximum load, its swing
//! against its own and the rule's limits, the suspension strings' uplift;
//! failures first; CSV with `--csv`.

use std::path::PathBuf;

use clap::Args;
use ohl_clearance::rules::RuleSet;
use ohl_clearance::strings::{self, Measure};

use crate::analysis_run::{
    CaseArgs, Loaded, ModelArgs, cases, check_level, load_with_structures, not_solved,
};
use crate::verdict::{Verdict, left_out_words};

/// `ohl strings`.
#[derive(Args)]
pub struct StringsArgs {
    #[command(flatten)]
    pub model: ModelArgs,
    #[command(flatten)]
    pub cases: CaseArgs,
    /// Rule file (.ohlr) with `[[string_rule]]` tables.
    #[arg(long)]
    pub rules: PathBuf,
    /// Write every row as CSV here.
    #[arg(long)]
    pub csv: Option<PathBuf>,
}

/// The string check of `l` in the weather cases `chosen` by the rules of
/// `set`, at the line's calculation level, with the number of that level;
/// `local`: what to say of the local conditions.
pub(crate) fn checked(
    l: &Loaded,
    set: &RuleSet,
    chosen: &[ohl_weather::WeatherCase],
    cases: &CaseArgs,
    local: Vec<String>,
) -> Result<(strings::StringReport, u8), String> {
    // The line's calculation level (or --structures-as): at level 3 each
    // case solved rigid and flexible, the worse kept.
    let level = check_level(l, chosen)?;
    let (solved, tally) = crate::analysis_run::solve_for_rules(
        &l.line,
        &l.library,
        chosen,
        &set.string_rules,
        |r, c| r.applies(c),
        |r| r.calculation,
        &level,
    );
    let (line, library) = (&l.line, &l.library);
    // One solve's checks (`flexible`: the level-3 solves'), the fixed
    // posts' loads in the same cases with them (their ratings).
    let check = |flexible: bool| {
        let shapes: Vec<(
            &str,
            ohl_clearance::calculation::Calc,
            &[ohl_line::solve::SectionShape],
        )> = solved
            .iter()
            .filter_map(|s| {
                let shapes = if flexible {
                    s.flexible.as_deref()?
                } else {
                    s.rigid.as_slice()
                };
                Some((s.case.as_str(), s.calc, shapes))
            })
            .collect();
        let posts: Vec<(
            &str,
            ohl_clearance::calculation::Calc,
            Vec<ohl_line::post::PostLoad>,
        )> = shapes
            .iter()
            .filter_map(|(n, c, s)| {
                let case = chosen.iter().find(|w| &w.name == n)?;
                let l = ohl_clearance::calculation::line_for(line, *c);
                Some((
                    *n,
                    *c,
                    ohl_loads::post_sets::post_loads(&l, library, case, s),
                ))
            })
            .collect();
        let post_views: Vec<strings::PostCase> = posts
            .iter()
            .map(|(n, c, p)| (*n, *c, p.as_slice()))
            .collect();
        strings::check(
            line,
            &shapes,
            &post_views,
            &set.string_rules,
            &Default::default(),
        )
    };
    let mut report = check(false);
    let mut change = None;
    if level.setup.is_some() {
        (report, change) = strings::envelope(report, check(true), level.level.number());
    }
    // The jumpers' loads where they are estimated (2026-12-28).
    let estimated = ohl_loads::jumper_notes::estimate_note(line, &|_| true);
    let mut own_pull = ohl_loads::own_pull::OwnPull::default();
    for s in &solved {
        let Some(case) = chosen.iter().find(|w| w.name == s.case) else {
            continue;
        };
        let l = ohl_clearance::calculation::line_for(line, s.calc);
        for shapes in std::iter::once(&s.rigid).chain(&s.flexible) {
            own_pull.add(&l, library, case, &case.name, shapes.iter());
        }
    }
    // The jumpers whose own pull is missing (2026-12-29).
    let of = ohl_loads::own_pull::Of::Strings;
    let missing = ohl_loads::own_pull::notes(line, &own_pull, of, &|_| true);
    report
        .notes
        .splice(0..0, estimated.into_iter().chain(missing));
    report.notes.splice(0..0, level.notes(&tally, change));
    report.notes.splice(0..0, local);
    let gone = crate::analysis_run::cases_gone(cases, &set.string_rules)?;
    report.notes.splice(0..0, gone);
    let rest = crate::analysis_run::check_not_taken(set, line);
    report.notes.splice(0..0, rest);
    report.notes.splice(0..0, not_solved(&solved));
    Ok((report, level.level.number()))
}

/// Runs `ohl strings`: whether every string is within its limits.
pub fn run(a: &StringsArgs) -> Result<Verdict, String> {
    let set = RuleSet::load(&a.rules)?;
    if set.string_rules.is_empty() {
        return Err(format!(
            "{}: no [[string_rule]] in the rule file",
            a.rules.display()
        ));
    }
    let mut l = load_with_structures(&a.model)?;
    let chosen = cases(&a.cases, &mut l.line)?;
    let (taken, local) = crate::local::conditions(
        l.line,
        ohl_line::local::Purpose::Strength,
        &chosen,
        crate::local::asked(a.cases.local, &set),
        crate::local::TO_TAKE,
    );
    l.line = taken;
    let (report, level) = checked(&l, &set, &chosen, &a.cases, local)?;
    // No strength factor (decided 2026-12-06): said before the notes.
    if let Some(w) = report.strength_warning(&set.string_rules) {
        println!("  warning: {w}");
    }
    for n in &report.notes {
        println!("  note: {n}");
    }
    println!(
        "{:<20} {:<16} {:<16} {:<8} {:>12} {:>12} {:>8} status",
        "rule", "case", "string", "check", "value", "limit", "usage %"
    );
    for r in &report.rows {
        let (value, limit) = match r.measure {
            Measure::Load | Measure::Cantilever | Measure::Compression => (
                format!("{:.2} kN", r.value / 1000.0),
                format!("{:.2} kN", r.limit / 1000.0),
            ),
            Measure::Uplift => (format!("{:.2} kN", r.value / 1000.0), "hangs".into()),
            _ => (format!("{:.1}°", r.value), format!("{:.1}°", r.limit)),
        };
        // At level 3 or 4: both solves' values, the worse checked.
        let both = r.levels.map_or(String::new(), |[a, b]| {
            if r.measure.is_force() {
                format!(
                    "  (rigid {:.2} / level {level} {:.2} kN)",
                    a / 1000.0,
                    b / 1000.0
                )
            } else {
                format!("  (rigid {a:.1}° / level {level} {b:.1}°)")
            }
        });
        println!(
            "{:<20} {:<16} {:<16} {:<8} {:>12} {:>12} {:>8.1} {}{both}",
            set.string_rules[r.rule].name,
            ohl_clearance::calculation::label(&r.case, r.calculation),
            format!("{} {}", r.structure, r.string),
            r.measure.short(),
            value,
            limit,
            100.0 * r.usage,
            if r.pass { "pass" } else { "FAIL" }
        );
    }
    let failed = report.failures().count();
    let left_out = ohl_clearance::not_checked::left_out(&report.notes);
    println!(
        "{} limits × strings × cases checked, {failed} beyond{}",
        report.rows.len(),
        left_out_words(left_out)
    );
    if let Some(path) = &a.csv {
        std::fs::write(path, report.csv(&set.string_rules))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        println!("written: {}", path.display());
    }
    Ok(Verdict::of(failed, left_out))
}
