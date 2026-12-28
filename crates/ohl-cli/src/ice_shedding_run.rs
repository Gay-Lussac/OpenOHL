// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl ice-shedding`: the conductor jump when the ice drops
//! ([`ohl_clearance::ice_shedding`], roadmap O13) by the
//! `[[ice_shedding_rule]]` tables of a rule file — per iced case of a rule,
//! every span of every wire it names jumps, by the rule's rebound factor ×
//! its static rise or followed over time (`method = "dynamic"`: an estimate
//! of the time before it starts, then how far it has got), against each
//! other wire of its span: the clearance before and after, the required,
//! pass or fail, the smallest margin first; CSV with `--csv`.

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use clap::Args;
use ohl_clearance::ice_shedding::over_time::{self, Progress, SectionJump, time_words};
use ohl_clearance::ice_shedding::{self, IceSheddingReport, IceSheddingRule};
use ohl_clearance::rules::RuleSet;

use crate::analysis_run::{CaseArgs, ModelArgs, cases, load};
use crate::verdict::{Verdict, left_out_words};

/// `ohl ice-shedding`.
#[derive(Args)]
pub struct IceSheddingArgs {
    #[command(flatten)]
    pub model: ModelArgs,
    #[command(flatten)]
    pub cases: CaseArgs,
    /// Rule file (.ohlr) with `[[ice_shedding_rule]]` tables.
    #[arg(long)]
    pub rules: PathBuf,
    /// Write every row as CSV here.
    #[arg(long)]
    pub csv: Option<PathBuf>,
}

/// Runs `ohl ice-shedding`: whether every jumped wire keeps its clearance.
pub fn run(a: &IceSheddingArgs) -> Result<Verdict, String> {
    let set = RuleSet::load(&a.rules)?;
    if set.ice_shedding_rules.is_empty() {
        return Err(format!(
            "{}: no [[ice_shedding_rule]] in the rule file",
            a.rules.display()
        ));
    }
    let (mut line, library) = load(&a.model)?;
    // The rule file's [check], as the window takes it (2026-12-28).
    let asked = set.check.clone().unwrap_or_default();
    let of_file = |e: String| format!("{}: {e}", a.rules.display());
    let keep = asked.sections_of(&line).map_err(of_file)?;
    // The cases checked: those of --case and --tag, else the file's.
    let chosen = cases(&a.cases, &mut line)?;
    let (mut all, checked) = if a.cases.case.is_empty() && a.cases.tag.is_empty() {
        asked.cases_first(chosen)
    } else {
        let n = chosen.len();
        (chosen, n)
    };
    // The bare cases the rules name, from the same file, after them.
    for c in ohl_weather::WeatherCases::load(&a.cases.weather)?.cases {
        if !all.iter().any(|x| x.name == c.name) {
            all.push(c);
        }
    }
    let (line, local) = crate::local::conditions(
        line,
        ohl_line::local::Purpose::Strength,
        &all,
        crate::local::asked(a.cases.local, &set),
        crate::local::TO_TAKE,
    );
    let mut said = asked.taken_notes(&line, all.iter().map(|c| c.name.as_str()));
    if let Some(k) = &keep {
        said.push(format!(
            "covers {} of {} sections, as the rule file's [check] says",
            k.len(),
            line.sections.len()
        ));
    }
    let line = ohl_clearance::check_scope::line_by(&line, asked.method);
    let rules = &set.ice_shedding_rules;
    let (plan, mut notes) = ice_shedding::solves(rules, &all, checked);
    let mut failed = Vec::new();
    let shapes: Vec<Vec<ohl_line::solve::SectionShape>> = plan
        .iter()
        .map(|(case, calc)| {
            let l = ohl_clearance::calculation::line_for(&line, *calc);
            let mut shapes = Vec::new();
            for (section, r) in l
                .sections
                .iter()
                .zip(ohl_line::solve::solve_line(&l, &library, case))
            {
                match r {
                    Ok(s) => shapes.push(s),
                    Err(e) => failed.push(ice_shedding::Failed {
                        label: ohl_clearance::calculation::label(&case.name, *calc),
                        section: section.id.clone(),
                        why: e.to_string(),
                    }),
                }
            }
            shapes
        })
        .collect();
    let solved: Vec<ice_shedding::Solved<'_>> = plan
        .iter()
        .zip(&shapes)
        .map(|((c, k), s)| (c, *k, s.as_slice()))
        .collect();
    let ask = ice_shedding::Ask {
        line: &line,
        library: &library,
        rules,
        cases: &all,
        checked,
        solved: &solved,
        failed: &failed,
        filter: &Default::default(),
        keep: keep.as_ref(),
        targets: None,
    };
    let report = check(&ask)?;
    notes.extend(crate::analysis_run::cases_gone(&a.cases, rules)?);
    notes.extend(local);
    notes.extend(said);
    notes.extend(report.notes.iter().cloned());
    for n in &notes {
        println!("  note: {n}");
    }
    println!(
        "{:<24} {:<16} {:<8} {:>4} {:<8} {:>7} {:>7} {:>8} {:>8} {:>9} status",
        "rule",
        "case",
        "section",
        "span",
        "other",
        "rise m",
        "jump m",
        "before m",
        "after m",
        "required"
    );
    for r in &report.rows {
        let d = ohl_clearance::written::decimals(r.after, r.required, 2);
        println!(
            "{:<24} {:<16} {:<8} {:>4} {:<8} {:>7.2} {:>7.2} {:>8.2} {:>8.d$} {:>9.d$} {}",
            rules[r.rule].name,
            ohl_clearance::calculation::label(&r.case, r.calculation),
            r.section,
            r.span + 1,
            r.other,
            r.rise,
            r.jump,
            r.before,
            r.after,
            r.required,
            match (r.passes(), &r.over_time) {
                (true, None) => "pass".to_owned(),
                (false, None) => "FAIL".to_owned(),
                (pass, Some(w)) => format!(
                    "{} ({} shedding, after {:.1} s)",
                    if pass { "pass" } else { "FAIL" },
                    w.shed.words(),
                    w.time
                ),
            }
        );
    }
    for s in &report.over_time {
        section(s, rules);
    }
    let failed = report.failures().count();
    let left_out = ohl_clearance::not_checked::left_out(&notes);
    println!(
        "{} pairs × cases × rules checked, {failed} below the required clearance after the jump{}",
        report.rows.len(),
        left_out_words(left_out)
    );
    if let Some(path) = &a.csv {
        std::fs::write(path, report.csv(rules, &line))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        println!("written: {}", path.display());
    }
    Ok(Verdict::of(failed, left_out))
}

/// Checks, and tells on the way how far the jumps over time have got: before
/// the first how many there are and about how long they take.
fn check(ask: &ice_shedding::Ask<'_>) -> Result<IceSheddingReport, String> {
    // Exit clause: a few seconds for a long line with the simplified method;
    // over time, some times what is expected.
    let mut limit = std::time::Duration::from_secs(600);
    if let Some(p) = over_time::planned(ask) {
        limit = p.time_limit();
        eprintln!(
            "{}; stops after {}",
            p.words(),
            time_words(limit.as_secs_f64())
        );
    }
    let budget = ohl_core::budget::Budget::new().time_limit(limit);
    let progress = Progress::default();
    let ended = AtomicBool::new(false);
    std::thread::scope(|s| {
        let teller = s.spawn(|| {
            let mut told = std::time::Instant::now();
            while !ended.load(Ordering::Acquire) {
                std::thread::park_timeout(std::time::Duration::from_millis(200));
                if told.elapsed() >= TELL_EVERY
                    && let Some(now) = progress.now()
                {
                    eprintln!("progress: {}", now.words());
                    told = std::time::Instant::now();
                }
            }
        });
        let report = catch_unwind(AssertUnwindSafe(|| {
            ice_shedding::check_told(ask, &progress, &budget)
        }));
        ended.store(true, Ordering::Release);
        teller.thread().unpark();
        report.unwrap_or_else(|e| resume_unwind(e))
    })
}

/// How often it is told how far the jumps over time have got.
const TELL_EVERY: std::time::Duration = std::time::Duration::from_secs(5);

/// The heights and pulls of a section followed over time.
fn section(s: &SectionJump, rules: &[IceSheddingRule]) {
    if s.spans.is_empty() {
        return;
    }
    println!(
        "\n{} followed over time, \"{}\", {}: the largest of {} jumps",
        s.section,
        rules[s.rule].name,
        s.case,
        s.calculated
            .iter()
            .filter(|c| c.no_result.is_none())
            .count()
    );
    let kn = |n: f64| format!("{:.1} kN", n / 1000.0);
    let shed = |m: &over_time::Most| {
        format!(
            "{} shedding, after {:.1} s",
            m.when.shed.words(),
            m.when.time
        )
    };
    for m in &s.spans {
        println!(
            "  span {}: up to {:.2} m higher ({}), {:.2} m aside; pull {} with the ice, {}",
            m.span + 1,
            m.rise.value,
            shed(&m.rise),
            m.sideways.value,
            kn(m.pull_iced),
            match &m.pull {
                Some(p) => format!("up to {} ({})", kn(p.value), shed(p)),
                None => "no largest pull shown".into(),
            }
        );
    }
    for m in &s.strings {
        println!(
            "  string {} {}{}: {} with the ice, {}",
            m.structure,
            m.label,
            if m.dead_end { " (dead end)" } else { "" },
            kn(m.iced),
            match (&m.pull, m.force) {
                (Some(p), Some(f)) => format!(
                    "up to {} ({}): {}, {}, {} east, north, up on the structure",
                    kn(p.value),
                    shed(p),
                    kn(f[0]),
                    kn(f[1]),
                    kn(f[2])
                ),
                _ => "no largest pull shown".into(),
            }
        );
    }
}
