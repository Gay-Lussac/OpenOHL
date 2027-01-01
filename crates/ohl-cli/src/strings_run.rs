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
use ohl_clearance::calculation::Calc;
use ohl_clearance::rules::RuleSet;
use ohl_clearance::strings::{self, Measure};
use ohl_document::limit;
use ohl_line::solve::SectionShape;

use crate::analysis_run::{
    CaseArgs, Loaded, ModelArgs, RuleSolve, cases, check_level, check_level_on,
    load_with_structures, not_solved,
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
    let line = &l.line;
    let flexible = level.setup.is_some();
    // The jumpers whose own pull is missing (2026-12-29).
    let mut own_pull = ohl_loads::own_pull::OwnPull::default();
    let mut drawn = Solves::of(l, line, &level, set, chosen, &|_| true);
    for s in drawn.each() {
        let l = ohl_clearance::calculation::line_for(line, s.calc);
        own_pull.add(&l, s.library, s.case, &s.case.name, s.shapes.iter());
        *s.posts = ohl_loads::post_sets::post_loads(&l, s.library, s.case, s.shapes);
    }
    let (report, change) = drawn.check(line, &level, set);
    // The sections on routes of different parameters under each other set.
    let mut others = Vec::new();
    for again in ohl_clearance::parameter_sets::solves_again_of_strings(line, &|_| true, flexible) {
        let level = check_level_on(l, &again.line, chosen)?;
        let theirs = |id: &str| again.takes(id);
        let mut under = Solves::of(l, &again.line, &level, set, chosen, &theirs);
        for s in &mut under.solved {
            again.keep(&mut s.rigid);
            s.flexible.iter_mut().for_each(|f| again.keep(f));
        }
        let mut posts = strings::PostsAgain::of(line, &again);
        for s in under.each() {
            let of = [drawn.shapes(s.case, s.calc, s.flexible), s.shapes];
            *s.posts = posts.loads(s.library, s.case, s.calc, of, &mut own_pull);
        }
        let (mut report, _) = under.check(&again.line, &level, set);
        report.notes.extend(level.notes(&under.tally, None));
        report.notes.extend(not_solved(&under.solved));
        others.push((again.set, report));
    }
    let rules = &set.string_rules;
    let mut report = strings::worst_of_sets(line, report, others, rules, flexible);
    // The jumpers' loads where they are estimated (2026-12-28).
    let estimated = ohl_loads::jumper_notes::estimate_note(line, &|_| true);
    let of = ohl_loads::own_pull::Of::Strings;
    let missing = ohl_loads::own_pull::notes(line, &own_pull, of, &|_| true);
    report
        .notes
        .splice(0..0, estimated.into_iter().chain(missing));
    report.notes.splice(0..0, level.notes(&drawn.tally, change));
    report.notes.splice(0..0, local);
    let gone = crate::analysis_run::cases_gone(cases, &set.string_rules)?;
    report.notes.splice(0..0, gone);
    let rest = crate::analysis_run::check_not_taken(set, line);
    report.notes.splice(0..0, rest);
    report.notes.splice(0..0, not_solved(&drawn.solved));
    Ok((report, level.level.number()))
}

/// The solves of a line, each section under one parameter set.
struct Solves<'a> {
    library: &'a ohl_cables::Library,
    chosen: &'a [ohl_weather::WeatherCase],
    solved: Vec<RuleSolve>,
    /// The fixed posts' loads (their ratings) per solve: rigid, flexible.
    posts: Vec<[Vec<ohl_line::post::PostLoad>; 2]>,
    tally: ohl_loads::LevelTally,
}

/// One weather case of [`Solves`] solved by one calculation, rigid or at the
/// line's calculation level.
struct Solve<'a> {
    library: &'a ohl_cables::Library,
    case: &'a ohl_weather::WeatherCase,
    calc: Calc,
    flexible: bool,
    shapes: &'a [SectionShape],
    posts: &'a mut Vec<ohl_line::post::PostLoad>,
}

impl<'a> Solves<'a> {
    /// The sections `on` says of `line`, that of `l` with each section under
    /// one set, solved in the cases `chosen` the rules of `set` ask.
    fn of(
        l: &'a Loaded,
        line: &ohl_line::Line,
        level: &ohl_loads::CheckLevel,
        set: &RuleSet,
        chosen: &'a [ohl_weather::WeatherCase],
        on: &dyn Fn(&str) -> bool,
    ) -> Self {
        let (mut solved, tally) = crate::analysis_run::solve_for_rules(
            line,
            &l.library,
            chosen,
            &set.string_rules,
            |r, c| r.applies(c),
            |r| r.calculation,
            level,
        );
        solved.iter_mut().for_each(|s| s.keep(on));
        Self {
            library: &l.library,
            chosen,
            posts: solved.iter().map(|_| Default::default()).collect(),
            solved,
            tally,
        }
    }

    /// Each of them.
    fn each(&mut self) -> impl Iterator<Item = Solve<'_>> {
        let (library, chosen) = (self.library, self.chosen);
        (self.solved.iter().zip(&mut self.posts)).flat_map(move |(s, [rigid, flexible])| {
            let case = chosen.iter().find(|w| w.name == s.case);
            let of = [
                (false, Some(s.rigid.as_slice()), rigid),
                (true, s.flexible.as_deref(), flexible),
            ];
            of.into_iter().filter_map(move |(flexible, shapes, posts)| {
                Some(Solve {
                    library,
                    case: case?,
                    calc: s.calc,
                    flexible,
                    shapes: shapes?,
                    posts,
                })
            })
        })
    }

    /// The sections solved in `case` by `calc`, rigid or not.
    fn shapes(
        &self,
        case: &ohl_weather::WeatherCase,
        calc: Calc,
        flexible: bool,
    ) -> &[SectionShape] {
        let same = |s: &&RuleSolve| s.case == case.name && s.calc == calc;
        let found = self.solved.iter().find(same);
        let shapes = found.and_then(|s| match flexible {
            true => s.flexible.as_deref(),
            false => Some(s.rigid.as_slice()),
        });
        shapes.unwrap_or_default()
    }

    /// The check of `line` by them, at calculation level 3 or 4 the worse of
    /// the rigid and the flexible; with the largest change between the two.
    fn check(
        &self,
        line: &ohl_line::Line,
        level: &ohl_loads::CheckLevel,
        set: &RuleSet,
    ) -> (strings::StringReport, Option<String>) {
        let check = |flexible: bool| {
            let of = || {
                (self.solved.iter().zip(&self.posts)).filter_map(move |(s, posts)| {
                    let shapes = if flexible {
                        s.flexible.as_deref()?
                    } else {
                        s.rigid.as_slice()
                    };
                    let posts = posts[usize::from(flexible)].as_slice();
                    Some((s.case.as_str(), s.calc, shapes, posts))
                })
            };
            let shapes: Vec<(&str, Calc, &[SectionShape])> =
                of().map(|(n, c, s, _)| (n, c, s)).collect();
            let posts: Vec<strings::PostCase> = of().map(|(n, c, _, p)| (n, c, p)).collect();
            let rules = &set.string_rules;
            strings::check_one_set(line, &shapes, &posts, rules, &Default::default())
        };
        let (mut report, mut change) = (check(false), None);
        if level.setup.is_some() {
            (report, change) = strings::envelope(report, check(true), level.level.number());
        }
        (report, change)
    }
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
            Measure::Load | Measure::Cantilever | Measure::Compression => {
                let of = limit::pair(r.value / 1000.0, r.limit / 1000.0, 2);
                of.map(|t| t + " kN").into()
            }
            Measure::Uplift => (format!("{:.2} kN", r.value / 1000.0), "hangs".into()),
            _ => limit::pair(r.value, r.limit, 1).map(|t| t + "°").into(),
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
            "{:<20} {:<16} {:<16} {:<8} {:>12} {:>12} {:>8} {}{both}{}",
            set.string_rules[r.rule].name,
            ohl_clearance::calculation::label(&r.case, r.calculation),
            format!("{} {}", r.structure, r.string),
            r.measure.short(),
            value,
            limit,
            limit::percent(r.usage, 1),
            if r.pass { "pass" } else { "FAIL" },
            r.under_words()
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
