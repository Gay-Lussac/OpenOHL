// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Checks › Structure loads: the loads the wires and strings put on the
//! structures in each load case (the load case file used: the project's,
//! Project › Structures › Load cases…), computed on demand in the background — the
//! model is not changed. One load case shown at a time; factored or not;
//! a click goes to the structure; CSV export. **Usage**: how much of its
//! capacity each structure uses (its type's allowable spans and loads,
//! structure model and pole, [`ohl_loads::capacity`]), the governing load
//! case or one case, worst first. A structure whose loads in a case lack
//! a section or jumper that did not solve there is **incomplete**: its
//! rows are greyed, "not checked: S12 not solved in ice", never a pass.
//! **Colour structures by usage** colours them in the plan and 3D views
//! ([`UsageMark`], with a legend): incomplete ones in a neutral colour,
//! "not checked".

use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

use eframe::egui;
use ohl_document::limit;
use ohl_loads::CaseLoads;
use ohl_loads::capacity::{CaseUsage, StructureUsage, UsageStatus};
// Usage from `ohl_structures_fe::check::NEAR_FULL` is shown as a warning
// (orange): one classification for both applications.
use ohl_structures_fe::check::{UsageClass, classify_usage};

use crate::check_help as help;
use crate::model::Model;

/// What its results are computed from ([`crate::revision`]).
pub(crate) const USES: crate::revision::Uses = crate::revision::Uses::LINE;

/// Its **Use local conditions**: the wind taken, the check's name for
/// the run times, what the wind is for.
const LOCAL: (ohl_line::local::Purpose, &str, &str) = (
    ohl_line::local::Purpose::Strength,
    "structure-loads",
    "every load case as if it said use_local = true: the wires solved with their spans' wind \
     and ice for strength, and the wind on the structures' bodies (wind bands, the members of \
     the usage check, the poles) times each structure's factor, once; a case's own \
     [case.structure] ice = true takes each structure's ice. Kept with the project: the loads \
     sent to OHL-Structure (Open in OHL-Structure…) follow it, so both checks take the same \
     cases",
);

/// What a run computes from (taken on the main thread).
pub struct Inputs {
    /// The line (not localized: the load cases localize it themselves).
    pub line: ohl_line::Line,
    /// Its wires.
    pub library: ohl_cables::Library,
    /// The structure types.
    pub types: ohl_structures::StructureLibrary,
    /// The weather cases.
    pub weather: Vec<ohl_weather::WeatherCase>,
    /// The cross-section library (or why it does not read).
    pub sections: Result<ohl_sections::SectionLibrary, String>,
    /// The load cases of the library, or why there are none.
    pub cases: Result<Vec<ohl_loads::LoadCase>, String>,
    /// The names of every case of the load case library (the groups are
    /// checked against them, not against the cases run).
    pub known: Vec<String>,
    /// **Use local conditions** ticked.
    pub local: bool,
    /// The calculation level ([`LoadsPage::level_for`]): 3 or 4 with
    /// **Structures flexible** ([`ohl_loads::structure_loads_at`]).
    pub level: ohl_line::solve::flexible::CalculationLevel,
    /// Per structure, the load cases it is computed for (the window's
    /// setup and the line's groups, [`crate::loads_plan`]); none: every
    /// structure in every case it takes.
    pub plan: Option<crate::loads_plan::Plan>,
}

/// A load case of the run that was not computed, with why (said in the
/// window, never silently left out).
#[derive(Debug, Clone, PartialEq)]
pub struct NotComputed {
    /// The load case (its name in the library).
    pub case: String,
    /// Why ("load case X: no weather case \"Y\"").
    pub why: String,
    /// The structures that were to be computed in it (not checked in it).
    pub structures: Vec<String>,
}

/// Where a run is (2026-11-15, decision: "a progressbar indicating where we
/// are at. first solve the lines then the structures"): read by the
/// window while the run's threads write it.
#[derive(Debug, Default)]
pub struct Stages {
    /// 0: starting, 1: solving the line in each load case, 2: the
    /// structures, 3: done, 4: the structures' stiffness at their points
    /// (calculation levels 3 and 4, before 1).
    pub stage: std::sync::atomic::AtomicUsize,
    /// Done in the stage.
    pub done: std::sync::atomic::AtomicUsize,
    /// Of.
    pub total: std::sync::atomic::AtomicUsize,
    /// When the stage began, ms after the run's start.
    pub since_ms: std::sync::atomic::AtomicU64,
    /// When the structures began (the line solved), ms after the start.
    pub structures_ms: std::sync::atomic::AtomicU64,
    /// When the run ended, ms after the start.
    pub ended_ms: std::sync::atomic::AtomicU64,
    /// Stops the run (Stop): no answer.
    pub cancel: ohl_core::budget::CancelToken,
    /// At calculation level 4, where the case's loop is (per pass and per
    /// structure; decided 2026-11-15: a progress bar, the structures in
    /// parallel).
    pub loop_at: std::sync::Arc<LoopAt>,
}

/// Where a level-4 case's loop is ([`Stages::loop_at`]).
#[derive(Debug, Default)]
pub struct LoopAt {
    /// The line solves of the case so far (0: none yet at level 4).
    pub pass: std::sync::atomic::AtomicUsize,
    /// The level of the pass (3 or 4).
    pub level: std::sync::atomic::AtomicUsize,
    /// Structures solved in the pass.
    pub done: std::sync::atomic::AtomicUsize,
    /// Of.
    pub of: std::sync::atomic::AtomicUsize,
    /// The largest mismatch of the last pass, µm.
    pub mismatch_um: std::sync::atomic::AtomicU64,
}

impl LoopAt {
    /// In words ("pass 3 at level 4, structure 5 of 12, mismatch 1.2 mm");
    /// none before a level-4 loop.
    fn words(&self) -> Option<String> {
        use std::sync::atomic::Ordering::Relaxed;
        let pass = self.pass.load(Relaxed);
        if pass == 0 {
            return None;
        }
        let (done, of) = (self.done.load(Relaxed), self.of.load(Relaxed));
        let mismatch = self.mismatch_um.load(Relaxed);
        Some(format!(
            "pass {pass} at level {}{}{}",
            self.level.load(Relaxed),
            if done > 0 {
                format!(", structure {done} of {of}")
            } else {
                String::new()
            },
            if mismatch > 0 {
                format!(", mismatch {:.1} mm", mismatch as f64 / 1e3)
            } else {
                String::new()
            }
        ))
    }
}

impl Stages {
    /// Stage `stage` begins with `total` to do, `ms` after the start.
    fn begin(&self, stage: usize, total: usize, ms: u64) {
        use std::sync::atomic::Ordering::Relaxed;
        self.done.store(0, Relaxed);
        self.total.store(total, Relaxed);
        self.since_ms.store(ms, Relaxed);
        self.stage.store(stage, Relaxed);
    }

    /// The footer's bar and words, `elapsed` after the start.
    pub fn progress(&self, elapsed: std::time::Duration) -> crate::check_ui::Progress {
        use std::sync::atomic::Ordering::Relaxed;
        let (stage, done, total) = (
            self.stage.load(Relaxed),
            self.done.load(Relaxed),
            self.total.load(Relaxed),
        );
        let since = std::time::Duration::from_millis(self.since_ms.load(Relaxed));
        let what = match stage {
            1 => format!(
                "Solving the line: case {} of {total}{}",
                (done + 1).min(total),
                self.loop_at
                    .words()
                    .map_or(String::new(), |w| format!(" ({w})"))
            ),
            2 => format!("Structures: {done} of {total}"),
            4 => format!("Structures' stiffness (levels 3 and 4): {done} of {total}"),
            _ => "Starting".to_owned(),
        };
        // The time left in this stage, from its own pace.
        let in_stage = elapsed.saturating_sub(since);
        let p = crate::check_ui::Progress::of(in_stage, done, total);
        crate::check_ui::Progress {
            fraction: p.fraction,
            text: format!(
                "{what} — {:.0} s{}",
                elapsed.as_secs_f64(),
                match p.text.split_once(", about ") {
                    Some((_, left)) => format!(", about {left} in this stage"),
                    None => String::new(),
                }
            ),
        }
    }
}

/// The answer of a run.
#[derive(Debug, Clone)]
pub struct Run {
    /// The loads per load case computed (or why none).
    pub loads: Outcome,
    /// The usage of the structures, per load case computed.
    pub usage: Vec<CaseUsage>,
    /// The load cases not computed, with why.
    pub failed: Vec<NotComputed>,
    /// Per (structure, load case): who gives it the case (its groups, no
    /// group, the case's own list), in words.
    pub given: std::collections::BTreeMap<(String, String), String>,
}

/// The loads and their usage (one rule for the local conditions, decided
/// 2026-11-03): the window's switch sets `use_local` on every case
/// ([`ohl_loads::with_local`]) and the line goes in as it is, so
/// `ohl_loads` solves the localized wires and takes each structure's
/// `wind_static` once on its body wind (bands, members, poles); the
/// structures' ice and snow rows come with
/// [`ohl_loads::add_structure_loads`].
#[cfg(test)]
pub fn compute(i: &Inputs) -> (Outcome, Vec<CaseUsage>) {
    let r = run(i, &Stages::default(), 0).expect("not cancelled");
    (r.loads, r.usage)
}

/// The loads and their usage ([`run_one`]); on a line whose sections take
/// several parameter sets (O17, C3's question 10: the envelope, the safe
/// side), each structure where a section of several sets hangs computed
/// again under each other set of its sections ([`ohl_line::Line::preferring`]:
/// every section whose own routes carry that set under it, the others
/// under their own), and at each the **larger usage kept and named** per
/// load case (with its loads); a case computed under one set but not the
/// other is listed as not computed under it. Where several such sections hang
/// at a structure, also every combination of their sets, from these solves
/// ([`ohl_loads::each_set`]). A line of one set: [`run_one`] alone, as before.
///
/// Expected cost: [`run_one`] once, plus once per other set its line
/// solves (each set on its part of the line) and the structures it holds;
/// and the check of a structure once per combination.
pub fn run(i: &Inputs, stages: &Stages, threads: usize) -> Option<Run> {
    let mut base = run_one(i, stages, threads)?;
    let mut others = Vec::new();
    for (words, variant, at) in ohl_loads::parameter_sets::load_variants(&i.line) {
        let plan = i.plan.as_ref().map(|p| restricted(p, &at));
        if plan.as_ref().is_some_and(|p| p.order.is_empty()) {
            continue;
        }
        let again = Inputs {
            line: variant,
            library: i.library.clone(),
            types: i.types.clone(),
            weather: i.weather.clone(),
            sections: i.sections.clone(),
            cases: i.cases.clone(),
            known: i.known.clone(),
            local: i.local,
            level: i.level,
            plan,
        };
        others.push((run_one(&again, stages, threads)?, at, words));
    }
    // Each section under a set of its own.
    let mixed = match (&base.loads, &i.sections) {
        (Ok(loads), Ok(sections)) if !others.is_empty() => {
            let runs: Vec<ohl_loads::each_set::Run> = (others.iter())
                .map(|(r, at, words)| ohl_loads::each_set::Run {
                    words,
                    at,
                    loads: r.loads.iter().flatten().collect(),
                })
                .collect();
            let own: Vec<&CaseLoads> = loads.iter().collect();
            let states = ohl_loads::each_set::states(&i.line, &own, &runs);
            let usage = if states.loads.is_empty() {
                Vec::new()
            } else {
                usage_of(i, &i.line, sections, &states.loads, stages, threads)?
            };
            Some((states, usage))
        }
        _ => None,
    };
    for (other, at, words) in others {
        kept_larger(&mut base, other, &at, &words);
    }
    if let (Some((states, usage)), Ok(loads)) = (mixed, &mut base.loads) {
        ohl_loads::each_set::keep_worst(loads, &mut base.usage, &states, usage);
    }
    Some(base)
}

/// Stage 2: the structures checked under `loads`, in parallel, `stages`
/// telling where it is (none: cancelled).
fn usage_of(
    i: &Inputs,
    line: &ohl_line::Line,
    sections: &ohl_sections::SectionLibrary,
    loads: &[CaseLoads],
    stages: &Stages,
    threads: usize,
) -> Option<Vec<ohl_loads::capacity::CaseUsage>> {
    use std::sync::atomic::Ordering::Relaxed;
    let report = |n: usize, of: usize| {
        stages.done.store(n, Relaxed);
        stages.total.store(of, Relaxed);
    };
    ohl_loads::capacity::usage_with_progress(
        line,
        &i.types,
        sections,
        &i.library,
        &i.weather,
        loads,
        &ohl_loads::capacity::Progress {
            threads,
            done: Some(&report),
            cancel: Some(&stages.cancel),
        },
    )
}

/// `plan` for the structures `at` only (and the cases they take).
fn restricted(
    plan: &crate::loads_plan::Plan,
    at: &std::collections::BTreeSet<String>,
) -> crate::loads_plan::Plan {
    let mut p = plan.clone();
    p.cases.retain(|s, _| at.contains(s));
    p.order.retain(|s| at.contains(s));
    p.solve
        .retain(|c| p.cases.values().any(|cs| cs.iter().any(|x| x == c)));
    p
}

/// Into `base`, from `other` (the structures `at` computed again under
/// `words`): per load case and structure the worse kept with its loads,
/// named ([`ohl_loads::parameter_sets::keep_worst`]); a case `other` did not
/// compute listed as not computed under `words`.
fn kept_larger(base: &mut Run, other: Run, at: &std::collections::BTreeSet<String>, words: &str) {
    if let (Ok(mine), Ok(theirs)) = (&mut base.loads, &other.loads) {
        ohl_loads::parameter_sets::keep_worst(
            mine,
            &mut base.usage,
            theirs,
            other.usage,
            at,
            words,
        );
    }
    // Cases not computed under `words`: never silently.
    for f in other.failed {
        let structures: Vec<String> = f
            .structures
            .into_iter()
            .filter(|s| at.contains(s))
            .collect();
        if structures.is_empty() {
            continue;
        }
        base.failed.push(NotComputed {
            case: f.case,
            why: format!("under {words}: {}", f.why),
            structures,
        });
    }
}

/// The loads and their usage for one parameter set's way of taking the
/// sections (the line as given).
/// The loads and their usage in two stages, `stages` telling where it is (none:
/// cancelled): **1** the line solved in each load case needed (the cases
/// in parallel, `threads` at once; 0: as many as the cores) — a case that
/// does not compute fails only itself ([`Run::failed`]); **2** the
/// structures checked in parallel, each in every case it is computed for
/// (its member checks once per case, on the solved forces). The answer is
/// the same with one thread or many (each case and each structure is
/// computed on its own).
pub(crate) fn run_one(i: &Inputs, stages: &Stages, threads: usize) -> Option<Run> {
    use std::sync::atomic::Ordering::Relaxed;
    let started = Instant::now();
    let ms = || started.elapsed().as_millis() as u64;
    let line = &i.line;
    let library_cases = match i.cases.clone() {
        Ok(c) => c,
        Err(e) => {
            return Some(Run::refused(e));
        }
    };
    let sections = match i.sections.clone() {
        Ok(s) => s,
        Err(e) => {
            return Some(Run::refused(e));
        }
    };
    // The cases some structure is computed for, as the library has them.
    let cases: Vec<ohl_loads::LoadCase> = library_cases
        .into_iter()
        .filter(|c| i.plan.as_ref().is_none_or(|p| p.solve.contains(&c.name)))
        .collect();
    let cases = ohl_loads::with_local(cases, i.local);
    // A case of several wind directions: one case per direction; some
    // subconductors of a bundle broken: one case per reading.
    let expanded = ohl_loads::expand_cases(&cases, line);
    let threads = match threads {
        0 => std::thread::available_parallelism().map_or(1, |n| n.get()),
        n => n,
    };
    let budget = ohl_loads::default_budget().cancel_token(stages.cancel.clone());
    // Calculation level 3 or 4: first the structures' stiffness at their
    // points and their own wind and ice per case (the structures in
    // parallel; level 4 their full models too), kept for every case.
    let full = i.level == ohl_line::solve::flexible::CalculationLevel::Full;
    let level = if i.level.flexible() {
        stages.begin(4, line.structures.len(), ms());
        let report = |n: usize, of: usize| {
            stages.done.store(n, Relaxed);
            stages.total.store(of, Relaxed);
        };
        let setup = ohl_loads::prepare_structure_loads_at(
            line,
            &i.library,
            &i.types,
            &sections,
            &i.weather,
            &expanded,
            i.level,
            &budget,
            Some(&report),
            Some(&stages.cancel),
        );
        if stages.cancel.is_cancelled() {
            return None;
        }
        // Level 4: the loops tell the bar their pass and structure.
        if let Some(f) = &setup.full {
            let at = stages.loop_at.clone();
            f.on_progress(std::sync::Arc::new(move |p| {
                at.pass.store(p.pass, Relaxed);
                at.level.store(usize::from(p.level), Relaxed);
                at.done.store(p.done, Relaxed);
                at.of.store(p.of, Relaxed);
                at.mismatch_um
                    .store(p.mismatch.map_or(0, |m| (m * 1e6) as u64), Relaxed);
            }));
        }
        Some(setup)
    } else {
        None
    };
    // Stage 1: the line in each case (the cases in parallel; each solve
    // as one after the other would).
    stages.begin(1, expanded.len(), ms());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let solve_one = || {
        let mut mine = Vec::new();
        loop {
            if stages.cancel.is_cancelled() {
                break;
            }
            let k = next.fetch_add(1, Relaxed);
            let Some(case) = expanded.get(k) else { break };
            let r = ohl_loads::structure_loads_at(
                line,
                &i.library,
                &i.weather,
                std::slice::from_ref(case),
                &i.known,
                &budget,
                level.as_ref(),
            )
            .into_iter()
            .next()
            .unwrap_or_else(|| Err(format!("load case {}: not computed", case.name)));
            mine.push((k, r));
            stages.done.fetch_add(1, Relaxed);
        }
        mine
    };
    let mut each: Vec<Option<Result<CaseLoads, String>>> = vec![None; expanded.len()];
    // Level 4: a case at a time, its structures side by side in each pass
    // (the bar says the pass and the structure).
    let workers = if full {
        1
    } else {
        threads.clamp(1, expanded.len().max(1))
    };
    if workers == 1 {
        for (k, r) in solve_one() {
            each[k] = Some(r);
        }
    } else {
        std::thread::scope(|s| {
            let handles: Vec<_> = (0..workers).map(|_| s.spawn(solve_one)).collect();
            for h in handles {
                for (k, r) in h.join().expect("a line solve panicked") {
                    each[k] = Some(r);
                }
            }
        });
    }
    if stages.cancel.is_cancelled() {
        return None;
    }
    let sets = line.case_sets();
    let mut loads = Vec::new();
    let mut failed: Vec<NotComputed> = Vec::new();
    for (case, r) in expanded.iter().zip(each) {
        match r? {
            Ok(l) => loads.push(l),
            Err(why) => {
                let name = case.set_name().to_owned();
                let structures = match &i.plan {
                    Some(p) => p
                        .order
                        .iter()
                        .filter(|s| p.computes(s, &name))
                        .cloned()
                        .collect(),
                    None => sets.takers(&name),
                };
                failed.push(NotComputed {
                    case: name,
                    why,
                    structures,
                });
            }
        }
    }
    // (Each case was computed on its own: said with the largest of all.)
    ohl_loads::own_pull::say(line, loads.iter_mut());
    ohl_loads::add_structure_loads(&mut loads, line, &i.types, &sections, &i.weather);
    // Each structure in the cases it is computed for only.
    if let Some(p) = &i.plan {
        for c in loads.iter_mut() {
            let name = c.case.set_name().to_owned();
            c.loads.retain(|l| p.computes(&l.structure, &name));
            c.missing.retain(|m| p.computes(&m.structure, &name));
            for b in &mut c.broken_each {
                b.loads.retain(|l| p.computes(&l.structure, &name));
            }
        }
    }
    let mut given = std::collections::BTreeMap::new();
    for c in &loads {
        let name = c.case.set_name();
        for l in &c.loads {
            given
                .entry((l.structure.clone(), name.to_owned()))
                .or_insert_with(|| crate::loads_plan::given_by(&sets, &l.structure, name));
        }
    }
    // Stage 2: the structures, in parallel.
    let structures: std::collections::BTreeSet<&str> = loads
        .iter()
        .flat_map(|c| c.loads.iter().map(|l| l.structure.as_str()))
        .collect();
    stages.begin(2, structures.len(), ms());
    stages.structures_ms.store(ms(), Relaxed);
    let usage = usage_of(i, line, &sections, &loads, stages, threads)?;
    stages.begin(3, 0, ms());
    stages.ended_ms.store(ms(), Relaxed);
    Some(Run {
        loads: Ok(loads),
        usage,
        failed,
        given,
    })
}

type Outcome = Result<Vec<CaseLoads>, String>;

impl Run {
    /// No run: why.
    fn refused(why: String) -> Self {
        Self {
            loads: Err(why),
            usage: Vec::new(),
            failed: Vec::new(),
            given: Default::default(),
        }
    }
}

/// A computation's answer: the run (none: stopped) and the notes of the
/// local conditions.
type Finished = (Option<Run>, Vec<String>);

/// Colour of what is not checked because a wire did not solve (grey).
const INCOMPLETE: egui::Color32 = egui::Color32::from_rgb(150, 156, 170);

/// How a structure is coloured by usage in the plan and 3D views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageMark {
    /// Below 90 %.
    Within,
    /// From 90 % to 100 %.
    Near,
    /// Over 100 % (or not allowed).
    Over,
    /// Not checked: a section or jumper at it did not solve (its loads
    /// are incomplete).
    Incomplete,
    /// Approximate: its finite-element check kept tension-only members
    /// active because their set did not settle.
    Approximate,
    /// Within its capacity, but part of a member's check not done (not on
    /// the safe side, 2026-11-08): never shown as a pass.
    NotSafe,
    /// Nothing to check against (no type, no capacity).
    Unchecked,
}

impl UsageMark {
    /// Every mark, in the legend's order.
    pub const ALL: [UsageMark; 7] = [
        UsageMark::Within,
        UsageMark::Near,
        UsageMark::Over,
        UsageMark::NotSafe,
        UsageMark::Incomplete,
        UsageMark::Approximate,
        UsageMark::Unchecked,
    ];

    /// The mark of a structure's usage (in one case, or its governing one).
    pub fn of(s: &StructureUsage) -> Self {
        match s.status() {
            UsageStatus::Incomplete => Self::Incomplete,
            UsageStatus::Approximate => Self::Approximate,
            UsageStatus::NotSafe => Self::NotSafe,
            UsageStatus::NotChecked => Self::Unchecked,
            UsageStatus::Over => Self::Over,
            UsageStatus::Pass => match s.governing() {
                Some(g) if classify_usage(g.usage) == UsageClass::Near => Self::Near,
                _ => Self::Within,
            },
        }
    }

    /// The mark of a structure over every case (2026-12-21): the worst
    /// status of its cases, its usage that of its governing case `s`
    /// (before, that case's own status: a mark in a case using less was
    /// lost).
    pub fn overall(s: &StructureUsage, over: Option<&ohl_loads::capacity::Overall>) -> Self {
        let own = Self::of(s);
        match over.map(|o| o.status) {
            None | Some(UsageStatus::Pass | UsageStatus::Over) => own,
            Some(UsageStatus::Incomplete) => Self::Incomplete,
            Some(UsageStatus::NotSafe) => Self::NotSafe,
            Some(UsageStatus::Approximate) => Self::Approximate,
            Some(UsageStatus::NotChecked) => Self::Unchecked,
        }
    }

    /// Its colour.
    pub fn color(self) -> [u8; 3] {
        match self {
            Self::Within => [110, 200, 120],
            Self::Near => [255, 170, 60],
            Self::Over => [235, 70, 60],
            Self::Incomplete => [150, 156, 170],
            Self::Approximate => [175, 120, 220],
            Self::NotSafe => [215, 110, 200],
            Self::Unchecked => [95, 100, 110],
        }
    }

    /// In the legend.
    pub fn label(self) -> &'static str {
        match self {
            Self::Within => "below 90 %",
            Self::Near => "90 – 100 %",
            Self::Over => "over 100 %",
            Self::Incomplete => "not checked: a wire not solved",
            Self::Approximate => "approximate (tension-only kept)",
            Self::NotSafe => "not all checked (not safe side)",
            Self::Unchecked => "not checked (no capacity, a case)",
        }
    }
}

/// The legend of the colours by usage, at the bottom right of `rect`.
pub fn paint_usage_legend(painter: &egui::Painter, rect: egui::Rect, out_of_date: bool) {
    let font = egui::FontId::proportional(11.0);
    let row = 15.0;
    let width = 190.0;
    let height = row * UsageMark::ALL.len() as f32 + 22.0;
    let at = rect.right_bottom() + egui::vec2(-8.0 - width, -8.0 - height);
    let frame = egui::Rect::from_min_size(at, egui::vec2(width, height));
    painter.rect_filled(frame, 4.0, egui::Color32::from_black_alpha(170));
    painter.text(
        at + egui::vec2(6.0, 4.0),
        egui::Align2::LEFT_TOP,
        if out_of_date {
            "structures by usage: OUT OF DATE"
        } else {
            "structures by usage"
        },
        font.clone(),
        if out_of_date {
            egui::Color32::from_rgb(255, 190, 60)
        } else {
            egui::Color32::WHITE
        },
    );
    for (k, m) in UsageMark::ALL.iter().enumerate() {
        let y = at.y + 20.0 + row * k as f32;
        let [r, g, b] = m.color();
        painter.circle_filled(
            egui::pos2(at.x + 12.0, y + 6.0),
            4.5,
            egui::Color32::from_rgb(r, g, b),
        );
        painter.text(
            egui::pos2(at.x + 22.0, y),
            egui::Align2::LEFT_TOP,
            m.label(),
            font.clone(),
            egui::Color32::WHITE,
        );
    }
}

/// The loads of case `r` at the structures whose id contains `filter`
/// (lower case; empty: all), in the case's order.
fn loads_shown<'a>(
    r: &'a CaseLoads,
    filter: &'a str,
) -> impl Iterator<Item = &'a ohl_loads::AttachmentLoad> {
    r.loads
        .iter()
        .filter(move |l| filter.is_empty() || l.structure.to_lowercase().contains(filter))
}

/// A row of the loads table: load `l` of case `r`, factored or not;
/// incomplete (a wire's forces missing at its structure) as a violation.
fn load_row(
    r: &CaseLoads,
    l: &ohl_loads::AttachmentLoad,
    unfactored: bool,
    given: &str,
) -> crate::check_ui::Row {
    use crate::check_ui::Cell;
    let missing: Vec<String> = r.missing_at(&l.structure).map(|m| m.short()).collect();
    let v = if unfactored { l.local } else { l.factored };
    let sections = if missing.is_empty() {
        l.sections.join(", ")
    } else {
        format!(
            "{} — incomplete: {}",
            l.sections.join(", "),
            missing.join(", ")
        )
    };
    crate::check_ui::Row::new(
        vec![
            Cell::text(&l.structure).bad(!missing.is_empty()),
            Cell::text(&l.label),
            Cell::text(
                l.sets
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
            Cell::num(Some(v[0] / 1000.0), 2),
            Cell::num(Some(v[1] / 1000.0), 2),
            Cell::num(Some(v[2] / 1000.0), 2),
            Cell::text(sections).bad(!missing.is_empty()),
            Cell::text(given),
        ],
        !missing.is_empty(),
    )
}

/// The window's own page of the user guide (its numbered sections).
pub const GUIDE: &str = "user-guide/structure-loads-window";

/// The sections of [`GUIDE`] the window's **user guide ↗** buttons open
/// (each a heading of the page: tested).
pub mod anchors {
    /// *1 What it checks*.
    pub const WHAT: &str = "1-what-it-checks";
    /// *2 Load cases*.
    pub const CASES: &str = "2-load-cases";
    /// *3 Structure groups*.
    pub const GROUPS: &str = "3-structure-groups";
    /// *4 Structures in no group*.
    pub const ALONE: &str = "4-structures-in-no-group";
    /// *5 Before Run*.
    pub const BEFORE: &str = "5-before-run";
    /// *Results*.
    pub const RESULTS: &str = "results";
}

/// The page and section a **user guide ↗** button opens.
pub fn guide(anchor: &'static str) -> (&'static str, &'static str) {
    (GUIDE, anchor)
}

/// A load case of the library as the window lists it.
#[derive(Debug, Clone, PartialEq)]
struct CaseInfo {
    /// Its name.
    name: String,
    /// Its weather case.
    weather: String,
    /// The project has no weather case of that name: not computable.
    weather_missing: bool,
}

impl CaseInfo {
    /// Its state before Run, in words (none: computable).
    fn problem(&self) -> Option<String> {
        self.weather_missing.then(|| {
            format!(
                "not computable: no weather case \"{}\" in the project",
                self.weather
            )
        })
    }
}

/// What the library was read from: the file, the libraries' revision
/// ([`crate::revision::Revisions::libraries`], counted up when a library
/// page saves) and the file's time — read again when any changes (decided
/// 2026-11-15: "when the load cases in the library are edited and saved,
/// the compute load case doesn't update").
type LibraryKey = (std::path::PathBuf, u64, Option<std::time::SystemTime>);

/// What the plan was made from: the line's version, the libraries'
/// revision, the setup, the route worked on and the case names.
type PlanKey = (
    u64,
    u64,
    crate::loads_plan::Choice,
    Option<std::collections::BTreeSet<String>>,
    Vec<String>,
);

/// The plan and what the setup lists with it.
struct Planned {
    /// Per structure, the cases computed.
    plan: crate::loads_plan::Plan,
    /// The structures on an alignment.
    aligned: std::collections::BTreeSet<String>,
    /// The line's groups resolved.
    sets: ohl_line::CaseSets,
}

/// What a run at level 3 or 4 changed against rigid, in words: the
/// largest move of a point and the largest change of a load (none: a
/// rigid run); at level 4 the cases with a structure failing there.
pub fn effect_words(cases: &[CaseLoads]) -> Option<String> {
    let mut most: Option<(f64, String)> = None;
    let mut moved: Option<(f64, String)> = None;
    for c in cases {
        let Some(l) = &c.level else { continue };
        for m in &l.moves {
            let d = m.local.iter().map(|v| v * v).sum::<f64>().sqrt();
            if moved.as_ref().is_none_or(|x| d > x.0) {
                moved = Some((d, format!("{} {} in {}", m.structure, m.point, c.case.name)));
            }
        }
        let mut structures: Vec<&str> = l.moves.iter().map(|m| m.structure.as_str()).collect();
        structures.dedup();
        for s in structures {
            if let Some((p, k, a, b)) = l.largest_change(s)
                && a.abs() > 1.0
            {
                let r = (b - a) / a.abs();
                if most.as_ref().is_none_or(|x| r.abs() > x.0.abs()) {
                    let axis = ["transverse", "longitudinal", "vertical"][k];
                    most = Some((r, format!("{s} {p} {axis} in {}", c.case.name)));
                }
            }
        }
    }
    let failing: usize = cases
        .iter()
        .filter_map(|c| c.level.as_ref())
        .map(|l| l.full_failed.len())
        .sum();
    let failing = if failing > 0 {
        format!("; {failing} structure(s) failed at level 4 in a case (taken linear there)")
    } else {
        String::new()
    };
    match (moved, most) {
        (Some((d, at)), Some((r, of))) => Some(format!(
            "largest move {:.1} mm at {at}; largest change of a load against rigid {:+.1} % at \
             {of}{failing}",
            d * 1e3,
            r * 100.0
        )),
        (Some((d, at)), None) => Some(format!("largest move {:.1} mm at {at}{failing}", d * 1e3)),
        _ => None,
    }
}

/// The structures a run at level 3 or 4 took rigid, with why (its first
/// case that says).
fn rigid_words(cases: &[CaseLoads]) -> Vec<String> {
    cases
        .iter()
        .find_map(|c| c.level.as_ref())
        .map(|l| {
            l.rigid_structures
                .iter()
                .map(|(s, why)| format!("{s} ({why})"))
                .collect()
        })
        .unwrap_or_default()
}

/// The Structure loads window (a page until 2026-10-27; now docked as a
/// panel or floating like every check window, [`crate::check_help::window`]).
/// It computes only when Run is pressed (decided 2026-11-15: "the compute
/// structure loads starts immediately when the window is opened. i would
/// like to have to click on run to start it").
#[derive(Default)]
pub struct LoadsPage {
    /// Shown.
    pub open: bool,
    /// The last results (or why there are none).
    pub results: Option<Outcome>,
    /// **Use local conditions** (decided 2026-11-03): the loads with the
    /// structures' wind for strength and wire ice on their spans, and their
    /// wind for strength on their own wind bands.
    pub local: bool,
    /// **Structures flexible** (calculation level 3, or 4 when the line's
    /// setting is full structures; kept with the project, [`SETTING`]):
    /// none, as the line's setting ([`LoadsPage::level_for`]); ticked or
    /// unticked here for this window's runs whatever the line says.
    pub level3: Option<bool>,
    /// A computation running: since, its answer, where it is.
    running: Option<(Instant, Receiver<Finished>, std::sync::Arc<Stages>)>,
    /// How much of their capacity the structures use, per load case (with
    /// the last results).
    pub usage: Vec<CaseUsage>,
    /// The usage shown instead of the loads.
    pub show_usage: bool,
    /// How long the last one took.
    pub took: Option<std::time::Duration>,
    /// The last run's notes (Use local conditions, the weather groups no
    /// longer read).
    pub notes: Vec<String>,
    /// What the last run's load cases say of themselves not on the safe side
    /// or not checked, each once with its cases: the usage says it too.
    pub case_warnings: Vec<String>,
    /// On a network's working set (phase 10): the other lines' sections
    /// on shared towers not pulled in here, said with every run; on an
    /// offline working set's file (2026-11-23): the towers shared with
    /// the export's neighbour lines named, or that there is none.
    pub replica_note: Vec<String>,
    /// Working on chosen routes (O17 phase W): what the run computed on,
    /// said first with its results.
    pub worked_note: Option<String>,
    /// On an offline working set's file (2026-11-24): its shared towers
    /// with the export's other lines' sections, by the network's code
    /// (the Shared towers view).
    pub shared: crate::loads_shared::Shared,
    /// The shared towers' answer whose usage on every line's loads is in
    /// [`LoadsPage::usage`] (none: not added yet).
    merged: Option<u64>,
    /// The load case shown.
    pub case: usize,
    /// Structures shown (id contains this text).
    pub filter: String,
    /// Factored loads shown (else unfactored).
    pub unfactored: bool,
    /// The usage's load case: 0 the governing one, k + 1 case k.
    pub usage_case: usize,
    /// The structures coloured by usage in the plan and 3D views (the
    /// usage's load case).
    pub colour_structures: bool,
    /// What the results were computed from ([`crate::revision`]).
    stamp: crate::revision::Stamp,
    /// The setup: the groups run, the cases of the structures in no group,
    /// the structures ticked (kept in the project, [`SETTING`]).
    pub choice: crate::loads_plan::Choice,
    /// The load case library as last read (with what from), or why not.
    library: Option<(LibraryKey, Result<Vec<CaseInfo>, String>)>,
    /// The plan as last made, with what from.
    planned: Option<(PlanKey, std::sync::Arc<Planned>)>,
    /// The plan of the results shown.
    run_plan: Option<crate::loads_plan::Plan>,
    /// The load cases of the results shown that were not computed.
    pub failed: Vec<NotComputed>,
    /// Who gave each structure each case in the results shown.
    given: std::collections::BTreeMap<(String, String), String>,
    /// Counts the answers taken (a new one opens the Results tab).
    generation: u64,
    /// The loads table's rows, by the answers taken, the load case
    /// shown, factored or not and the structure filter.
    rows: crate::check_ui::CachedRows<(u64, usize, bool, String)>,
    /// How much the last run computed (structure × case checks) and the
    /// run under way: its time estimates the next.
    units: (usize, usize),
    /// Its setup kept in the project (2026-11-14: the placed structures
    /// sent to OHL-Structure follow Use local conditions, so it must
    /// outlive the window; [`SETTING`]).
    kept: crate::check_ui::Kept,
    /// **Make these a group…** asked: the structures to select before the
    /// Load cases per group window opens.
    pub make_group: Option<Vec<String>>,
    /// A section of the user guide asked.
    pub guide: Option<&'static str>,
    /// Runs started (a test: opening the window starts none).
    pub runs_started: u64,
}

/// The run's notes, or a load case's, as their box shows them: red (not
/// checked, not on the safe side, a stale export) first, then what may be
/// stale, then the rest, each in its own order.
fn toned(notes: &[String]) -> Vec<(help::Tone, String)> {
    help::toned(notes.iter().flat_map(|n| n.split('\n')), |n| {
        if ohl_document::is_warning(n) || n.contains("STALE") {
            help::Tone::Red
        } else if n.starts_with("They may be stale") {
            help::Tone::Warning
        } else {
            help::Tone::Weak
        }
    })
}

/// What the Structure loads window says on an offline working set's file
/// for the structures computed (`order`): the towers shared with a line
/// of the export (twins) named — computed with their other lines'
/// sections in the Shared towers view (2026-11-24; before, only named,
/// NOT ALL CHECKED) — or that none is; with the export's date, that it
/// may be stale and its gaps.
pub fn offline_notes(
    model: &Model,
    n: &Result<crate::offline_neighbours::Neighbours, String>,
    order: &[String],
) -> Vec<String> {
    let n = match n {
        Ok(n) => n,
        Err(e) => {
            return vec![format!(
                "NOT ALL CHECKED: the offline working set's neighbours could not be read ({e}): \
                 towers shared with other lines not looked for"
            )];
        }
    };
    let twins = n.twins(&model.line, order);
    let mut out = Vec::new();
    if twins.is_empty() {
        out.push(format!(
            "Neighbours from {} read: {} — no structure computed here is shared with another \
             line (none of the same type within {} m): nothing of other lines is missing from \
             these loads.",
            n.export_words(),
            n.read_words(),
            ohl_scope::reach::TWIN_TOLERANCE
        ));
    } else {
        let named: Vec<String> = twins
            .iter()
            .map(|t| format!("{} (line {} {})", t.structure, t.model, t.other))
            .collect();
        out.push(format!(
            "{} structure(s) shared with another line of {}: {} — each computed with every \
             line's sections on it, under each line's cases, the worst kept, by the network's \
             code: the Shared towers view. The Loads and Usage views show this line's own loads \
             on them.",
            twins.len(),
            n.export_words(),
            crate::loads_shared::some(&named)
        ));
        let (_, outside) = crate::loads_shared::twins_of(model, n, order);
        if !outside.is_empty() {
            out.push(format!(
                "NOT ALL CHECKED: structure(s) {} shared with another line lie outside your \
                 working set (read-only in the file): their other lines' sections are not added \
                 — the network computes them for a working set holding them",
                crate::loads_shared::some(&outside)
            ));
        }
    }
    out.push(n.stale_words());
    out.extend(n.gaps());
    out
}

/// The project setting keeping the Structure loads window's setup, per
/// project line: `{"local": true, "groups_off": […], "alone_cases": […],
/// "structures_off": […], "structures_on": […]}`
/// ([`crate::loads_plan::Choice`]).
pub const SETTING: &str = "app.structure_loads";

impl LoadsPage {
    /// Reads the setup from the project when not read yet for the line
    /// worked on, and writes it into it when it changed ([`SETTING`];
    /// called every frame, the window open or not: what OHL-Structure gets
    /// follows Use local conditions).
    pub fn keep(&mut self, model: &mut Model, ctx: &egui::Context) {
        self.choice.local = self.local;
        self.choice.level3 = self.level3;
        crate::check_ui::keep(
            self,
            |w| &mut w.kept,
            (SETTING, "structure loads settings"),
            model,
            ctx,
            |w, _| serde_json::to_string(&w.choice).unwrap_or_default(),
            |w, _, text| {
                w.choice = crate::check_ui::from_kept(text);
                w.local = w.choice.local;
                w.level3 = w.choice.level3;
            },
        );
    }

    /// The calculation level the runs take on `line`: the line's setting
    /// (Project › Criteria › Calculation options), unless the window says
    /// otherwise — **Structures flexible** unticked: rigid (level 2);
    /// ticked: level 3, or 4 when the line's setting is full structures.
    pub fn level_for(&self, line: &ohl_line::Line) -> ohl_line::solve::flexible::CalculationLevel {
        use ohl_line::solve::flexible::CalculationLevel as L;
        let own = line.solver.structures.level();
        match self.level3 {
            Some(false) => L::Rigid,
            Some(true) if own == L::Full => L::Full,
            Some(true) => L::Linear,
            None => own,
        }
    }

    /// Whether a computation runs.
    pub fn running(&self) -> bool {
        self.running.is_some()
    }

    /// The load cases of the results shown that were not computed, with
    /// why.
    #[cfg(test)]
    pub fn not_computed(&self) -> &[NotComputed] {
        &self.failed
    }

    /// The colour of each structure by usage in the usage's load case (the
    /// governing one: incomplete in any case is incomplete; a structure
    /// that was to be computed in a case not computed is not checked, never
    /// a pass), when colouring by usage is on (else none).
    pub fn usage_marks(&self) -> std::collections::BTreeMap<String, UsageMark> {
        let mut out = std::collections::BTreeMap::new();
        if !self.colour_structures {
            return out;
        }
        match self.usage_case {
            0 => {
                for c in &self.usage {
                    for s in &c.structures {
                        out.entry(s.structure.clone())
                            .or_insert(UsageMark::Unchecked);
                    }
                }
                let overall = ohl_loads::capacity::over_the_cases(&self.usage);
                for (_, s) in ohl_loads::capacity::governing(&self.usage) {
                    out.insert(
                        s.structure.clone(),
                        UsageMark::overall(s, overall.get(s.structure.as_str())),
                    );
                }
                for f in &self.failed {
                    for s in &f.structures {
                        let m = out.entry(s.clone()).or_insert(UsageMark::Unchecked);
                        if matches!(m, UsageMark::Within | UsageMark::Near) {
                            *m = UsageMark::Unchecked;
                        }
                    }
                }
                for c in &self.usage {
                    for s in c.structures.iter().filter(|s| s.is_incomplete()) {
                        out.insert(s.structure.clone(), UsageMark::Incomplete);
                    }
                }
            }
            k => {
                if let Some(c) = self.usage.get(k - 1) {
                    for s in &c.structures {
                        out.insert(s.structure.clone(), UsageMark::of(s));
                    }
                }
            }
        }
        out
    }

    /// The load cases not computed that structure `id` was to be computed
    /// in.
    fn failed_at(&self, id: &str) -> Vec<&NotComputed> {
        self.failed
            .iter()
            .filter(|f| f.structures.iter().any(|s| s == id))
            .collect()
    }

    /// The load case library's cases (read again when the library
    /// changed: saved in its page, another file, the file's time), or
    /// why not; none without a file.
    fn library(&mut self, model: &Model) -> Option<&Result<Vec<CaseInfo>, String>> {
        let path = model.sources.load_cases.clone()?;
        let time = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let key: LibraryKey = (path.clone(), model.revisions.libraries, time);
        if self.library.as_ref().is_none_or(|(k, _)| *k != key) {
            let cases = ohl_loads::LoadCases::load(&path).map(|set| {
                set.cases
                    .into_iter()
                    .map(|c| CaseInfo {
                        weather_missing: !model.cases.iter().any(|w| w.case.name == c.weather),
                        name: c.name,
                        weather: c.weather,
                    })
                    .collect()
            });
            self.library = Some((key, cases));
        }
        self.library.as_ref().map(|(_, c)| c)
    }

    /// The library's case names (none: no file, or it does not read).
    fn names(&mut self, model: &Model) -> Vec<String> {
        match self.library(model) {
            Some(Ok(c)) => c.iter().map(|c| c.name.clone()).collect(),
            _ => Vec::new(),
        }
    }

    /// The plan of the setup on the model now (made again when the line,
    /// a library, the setup or the route worked on changed).
    fn planned(&mut self, model: &Model) -> std::sync::Arc<Planned> {
        let names = self.names(model);
        let scope = model.scope().map(|s| s.structures);
        let key: PlanKey = (
            model.line_version,
            model.revisions.libraries,
            self.choice.clone(),
            scope.clone(),
            names.clone(),
        );
        if let Some((k, p)) = &self.planned
            && *k == key
        {
            return p.clone();
        }
        let sets = model.line.case_sets();
        let aligned = crate::loads_plan::on_alignment(&model.line);
        let plan = crate::loads_plan::plan(
            &model.line,
            &sets,
            &names,
            &self.choice,
            scope.as_ref(),
            &aligned,
        );
        let p = std::sync::Arc::new(Planned {
            plan,
            aligned,
            sets,
        });
        self.planned = Some((key, p.clone()));
        p
    }

    /// Computes the loads of the model as it is now (in the background),
    /// for the plan of the setup.
    pub fn start(&mut self, model: &Model, ctx: &egui::Context) {
        self.replica_note = match model.offline_neighbours() {
            Some(n) => offline_notes(model, &n, &self.planned(model).plan.order),
            None => model
                .network_replica()
                .then(|| {
                    ohl_scope::reach::replica_note(
                        "the structure loads",
                        &ohl_scope::reach_of(&ohl_scope::CheckKind::StructureLoads),
                    )
                    .unwrap_or_default()
                })
                .into_iter()
                .collect(),
        };
        let Some(path) = model.sources.load_cases.clone() else {
            self.results = Some(Err(
                "no load case file: Project › Structures › Load cases… (the project's own, or a \
                 .ohllc file next to a line file)"
                    .into(),
            ));
            return;
        };
        // The calculation level: the window's, else the line's.
        let level = self.level_for(&model.line);
        // Its notes and run times (the line itself goes in as it is: the
        // load cases take the local conditions, one rule).
        let local = crate::local_solve::prepare(&model.line, self.local, LOCAL.0);
        let planned = self.planned(model);
        let plan = planned.plan.clone();
        let library = ohl_loads::LoadCases::load(&path);
        let known: Vec<String> = library
            .as_ref()
            .map(|set| set.cases.iter().map(|c| c.name.clone()).collect())
            .unwrap_or_default();
        let cases = library.and_then(|set| {
            if plan.solve.is_empty() {
                return Err(
                    "nothing to compute: tick a group, a structure or a load case \
                            (Setup)"
                        .to_owned(),
                );
            }
            Ok(set.cases)
        });
        // Working on chosen routes (O17 phase W, decision 18): at level 2
        // the part of the line their structures' sections read, every
        // route's sections on them included; said with the results.
        let (part, worked_note) = match (model.work_routes_words(), model.scope()) {
            (Some(words), Some(scope)) => {
                let on: std::collections::BTreeSet<String> = plan
                    .order
                    .iter()
                    .filter(|s| scope.structures.contains(*s))
                    .cloned()
                    .collect();
                let (part, note) = crate::loads_plan::worked_part(&model.line, &on, level, &words);
                (part, Some(note))
            }
            _ => (None, None),
        };
        // Parameters per route (O17, C3): said with the results.
        let parameters_note = ohl_loads::parameter_sets::loads_note(&model.line, level.flexible());
        let made_note = crate::line_cases_window::not_in_structure_loads(model, &plan.order);
        // (One line each: the box shows a note's lines apart.)
        let lost = model.lost_entries_notes(None);
        let notes: Vec<String> = [worked_note, parameters_note, made_note]
            .into_iter()
            .flatten()
            .chain(lost.into_iter().map(|n| n.replace('\n', ". ")))
            .collect();
        self.worked_note = (!notes.is_empty()).then(|| notes.join("\n"));
        let inputs = Inputs {
            line: part.unwrap_or_else(|| ohl_line::Line::clone(&model.line)),
            library: model.library.clone(),
            types: model
                .types
                .as_ref()
                .map(|(t, _)| t.clone())
                .unwrap_or_default(),
            weather: model.cases.iter().map(|c| c.case.clone()).collect(),
            // The structure models' section library (the project's).
            sections: model
                .section_library()
                .map_err(|e| format!("cross-section library: {e}")),
            cases,
            known,
            local: self.local,
            level,
            plan: Some(plan.clone()),
        };
        self.units.1 = plan.pairs();
        // An offline working set's shared towers with the export's other
        // lines, beside (the network's code on the file).
        // Their usage on every line's loads: the window's own check.
        self.shared.start(
            model,
            &plan.order,
            || crate::loads_shared::UsageInputs {
                line: ohl_line::Line::clone(&model.line),
                library: inputs.library.clone(),
                types: inputs.types.clone(),
                sections: inputs.sections.clone(),
                local: inputs.local,
            },
            ctx,
        );
        let (tx, rx) = channel();
        let c = ctx.clone();
        self.stamp.started(model.revision(), self.asked(model));
        let stages = std::sync::Arc::new(Stages::default());
        let progress = stages.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            let r = run(&inputs, &progress, 0);
            local.finish(LOCAL.1, started.elapsed());
            // Its time and effect, for Calculation options (this computer).
            if let Some(Run {
                loads: Ok(cases), ..
            }) = &r
            {
                crate::calc_level::record(
                    inputs.level.number(),
                    crate::calc_level::LevelRun {
                        what: format!("Structure loads, {} load case(s)", cases.len()),
                        line: crate::calc_level::line_size(&inputs.line),
                        seconds: started.elapsed().as_secs_f64(),
                        effect: effect_words(cases),
                        rigid: rigid_words(cases),
                        ..Default::default()
                    },
                );
            }
            // What the wires' solve leaves out: said (the worst over the
            // routes' parameters is kept).
            let mut notes = local.notes();
            notes.extend(ohl_clearance::solve_notes::of(
                local.line(),
                Some(&inputs.library),
                [],
                ohl_clearance::solve_notes::Check {
                    every_set: true,
                    ..ohl_clearance::solve_notes::Check::FORCES
                },
            ));
            let _ = tx.send((r, notes));
            c.request_repaint();
        });
        self.running = Some((Instant::now(), rx, stages));
        self.run_plan = Some(plan);
        self.runs_started += 1;
    }

    /// What the last run at level 3 or 4 changed and took, for the
    /// switch's help (settings explain their effect, measured).
    fn level_effect(&self) -> String {
        let Some(Ok(cases)) = &self.results else {
            return "\n\nNot run at level 3 or 4 yet: its effect and time are shown after a run."
                .into();
        };
        match effect_words(cases) {
            Some(e) => format!(
                "\n\nLast run ({:.1} s): {e} (the larger kept).",
                self.took.map_or(0.0, |t| t.as_secs_f64()),
            ),
            None => "\n\nThe last run was rigid (level 2).".into(),
        }
    }

    /// Stops the run under way (its threads stop between cases and
    /// structures); the previous results stay.
    fn stop(&mut self) {
        if let Some((_, _, stages)) = self.running.take() {
            stages.cancel.cancel();
        }
    }

    /// Takes a finished computation, and the shared towers' usage on
    /// every line's loads into the usage (as cases of their own).
    pub fn poll(&mut self) {
        self.shared.poll();
        self.poll_run();
        self.merge_shared_usage();
    }

    /// Adds the shared towers' usage on every line's loads to the usage
    /// once both have arrived (each case of every line's loads a case of
    /// its own: the governing usage is the larger of this line's own and
    /// every line's, the colours and the CSV take them).
    fn merge_shared_usage(&mut self) {
        if self.running.is_some() || self.merged == Some(self.shared.generation()) {
            return;
        }
        let Some(c) = &self.shared.last else {
            return;
        };
        if self.results.as_ref().is_some_and(|r| r.is_ok()) {
            self.usage.extend(c.usage_cases());
        }
        self.merged = Some(self.shared.generation());
    }

    /// Takes this line's own finished computation.
    fn poll_run(&mut self) {
        let Some((t, rx, _)) = &self.running else {
            return;
        };
        let r = match rx.try_recv() {
            Ok((Some(run), notes)) => {
                self.usage = run.usage;
                self.merged = None;
                self.failed = run.failed;
                self.given = run.given;
                self.notes = notes;
                for n in self.replica_note.iter().rev() {
                    self.notes.insert(0, n.clone());
                }
                if let Some(n) = &self.worked_note {
                    self.notes.insert(0, n.clone());
                }
                Some(run.loads)
            }
            // Stopped: the previous results stay.
            Ok((None, _)) => {
                self.running = None;
                return;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.usage.clear();
                self.failed.clear();
                Some(Err("the computation stopped".into()))
            }
        };
        if let Some(r) = r {
            self.took = Some(t.elapsed());
            self.case_warnings.clear();
            if let Ok(v) = &r {
                self.case_warnings = ohl_reports::structure_loads::case_warnings(v);
                if self.case >= v.len() {
                    self.case = 0;
                }
            }
            self.results = Some(r);
            self.stamp.arrived();
            self.running = None;
            self.generation += 1;
            self.units.0 = self.units.1;
        }
    }

    /// What a run is asked, besides the model
    /// ([`crate::revision::Asked`]). The load case shown, the filter,
    /// factored or not, the usage and the colours are no part of it.
    fn asked(&self, model: &Model) -> crate::revision::Asked {
        let choice = crate::loads_plan::Choice {
            // (Written into it a frame later; the level said below.)
            local: self.local,
            level3: None,
            ..self.choice.clone()
        };
        crate::revision::Asked::nothing()
            .the("the structures and load cases chosen", &choice)
            .the("the calculation level", &self.level_for(&model.line))
    }

    /// Counts the runs whose results came in, and the cases added to them
    /// since: another number, other results.
    pub fn runs(&self) -> u64 {
        self.generation * 10_000 + self.usage.len() as u64
    }

    /// The last run for the usage report (none: no results).
    pub fn last_run(&self) -> Option<crate::reports::LoadsRun<'_>> {
        let usage = match self.results.as_ref()? {
            Ok(_) => Ok(self.usage.as_slice()),
            Err(e) => Err(e.as_str()),
        };
        Some(crate::reports::LoadsRun {
            usage,
            loads: match &self.results {
                Some(Ok(loads)) => loads,
                _ => &[],
            },
            failed: &self.failed,
            notes: &self.notes,
        })
    }

    /// What the results were computed from that changed since, in words
    /// (`None`: nothing, or no results): the line, its cases and files
    /// (the load case library among them, [`crate::revision`]).
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        matches!(self.results, Some(Ok(_)))
            .then(|| self.stamp.out_of_date(model, USES, || self.asked(model)))
            .flatten()
    }

    /// The window: Setup and Results tabs (decided 2026-10-31, the check
    /// pages' guidelines), Run in the footer at the bottom, always
    /// visible; returns a structure to go to. Nothing is computed before
    /// Run.
    pub fn ui(&mut self, ui: &mut egui::Ui, model: &Model) -> Option<String> {
        let mut go = None;
        let planned = self.planned(model);
        let plan = &planned.plan;
        let library_problem = match self.library(model) {
            Some(Err(e)) => Some(format!("the load case file does not read: {e}")),
            _ => None,
        };
        let why = if model.sources.load_cases.is_none() {
            Some(
                "no load case file: add one in the Load cases library (Project › Structures › Load \
                 cases…)"
                    .to_owned(),
            )
        } else if library_problem.is_some() {
            library_problem
        } else if plan.order.is_empty() {
            Some("nothing to compute: tick a group, a structure or a load case (Setup)".to_owned())
        } else {
            None
        };
        let findings = match &self.results {
            Some(Ok(r)) => Some(r.iter().map(|c| c.loads.len()).sum()),
            _ => None,
        };
        let tab = crate::check_ui::tabs(
            ui,
            "loads-page",
            findings,
            self.generation,
            why.is_some() && !self.running(),
        );
        match tab {
            crate::check_ui::Tab::Setup => {
                help::body(ui, "loads-page", |ui| self.setup_ui(ui, model));
            }
            crate::check_ui::Tab::Results => {
                go = crate::check_ui::results_area(ui, "loads-page", |ui| self.body_ui(ui, model));
            }
        }
        let units = plan.pairs();
        let estimate = match self.took {
            Some(t) if self.units.0 > 0 && matches!(self.results, Some(Ok(_))) => format!(
                " — {} (from the last run)",
                crate::check_ui::plan_duration(
                    t.as_secs_f64() * units as f64 / self.units.0 as f64
                )
            ),
            _ => " — time measured on the first run".to_owned(),
        };
        let last = self
            .took
            .map(|t| format!(" · last run {:.1} s", t.as_secs_f64()))
            .unwrap_or_default();
        help::footer(ui, "loads-page", |ui| {
            // The shared Run footer (2026-10-27): Run greyed with its
            // reason, Stop while it runs (the previous results stay); the
            // bar says the stage and where it is (2026-11-15).
            let f = crate::check_ui::RunFooter {
                running: self
                    .running
                    .as_ref()
                    .map(|(t, _, stages)| stages.progress(t.elapsed())),
                why_not: why,
                hover: "Solve the line in every load case needed, then check each structure ticked \
                        in the cases it takes (the structures in parallel)",
                scope: None,
                info: Some(format!(
                    "{} · {}{estimate}{last}",
                    crate::check_ui::count(plan.order.len(), "structure"),
                    crate::check_ui::count(plan.solve.len(), "load case"),
                )),
                stop: None,
            };
            let effect = self.level_effect();
            let local = &mut self.local;
            let level3 = &mut self.level3;
            let line_level = model.line.solver.structures;
            match crate::check_ui::run_footer(ui, f, |ui| {
                crate::local_solve::switch(ui, local, LOCAL.1, LOCAL.0, LOCAL.2, &model.line);
                // As the line's setting unless ticked otherwise here.
                let follows = line_level != ohl_line::StructuresInSolve::Rigid;
                let mut on = level3.unwrap_or(follows);
                let own = match level3 {
                    None => format!(
                        "As the line's setting ({}; Project › Criteria › Calculation options).",
                        line_level.describe()
                    ),
                    Some(_) => format!(
                        "Set here for this window's runs: the line's setting is {} (untick or \
                         tick back to follow it).",
                        line_level.describe()
                    ),
                };
                if ui
                    .checkbox(
                        &mut on,
                        if line_level == ohl_line::StructuresInSolve::Full {
                            "Structures flexible (level 4)"
                        } else {
                            "Structures flexible (level 3)"
                        },
                    )
                    .on_hover_text(format!(
                        "Calculation level 3 (in active development): every load case's line \
                         solved again with each structure that has a model (or a pole with an \
                         elasticity) as a linear stiffness at its attachment points, its own \
                         wind and ice of the case in its deflection, at unfactored loads. The \
                         loads and the usage are the larger of the rigid and the flexible \
                         solve's (never below rigid). Costs one condensation per structure \
                         first, then 2–5 line solves per case. Level 4 when the line's setting \
                         is full structures: from level 3's solution each structure solved in \
                         full in every pass (P-Delta, tension-only members and guys), the \
                         structures side by side, the cases one after the other; a structure \
                         failing at level 4 in a case is taken linear there and its usage \
                         reported failing. {own}{effect}"
                    ))
                    .changed()
                {
                    *level3 = (on != follows).then_some(on);
                }
            }) {
                crate::check_ui::Action::Run => self.start(model, ui.ctx()),
                crate::check_ui::Action::Stop => self.stop(),
                crate::check_ui::Action::None => {}
            }
        });
        go
    }

    /// The Setup tab: 1 What it checks (with its drawing), 2 Load cases
    /// (the library's, each with its state), 3 Structure groups (each run
    /// or not, its structures and cases; the cases' own lists), 4
    /// Structures in no group (the cases run for them, a choice of this
    /// window), 5 Before Run (what a run computes).
    fn setup_ui(&mut self, ui: &mut egui::Ui, model: &Model) {
        use crate::check_ui;
        let mut guide = None;
        guide = guide.or(check_ui::section(
            ui,
            1,
            "What it checks",
            Some(anchors::WHAT),
        ));
        help::explain(
            ui,
            "The loads the wires and strings put on each structure, at every point they hang \
             from, in each load case it takes; and how much of its capacity each structure uses.",
            "Every section is solved in the load case's weather case (finite elements); the \
             forces at its clamps are carried up the strings to the structure points, \
             transverse, longitudinal and vertical in the structure's axes, times the load \
             case's factors; the wind on the structure is added. The usage compares them with \
             the type's allowable spans and loads, its structure model and its pole. A run \
             first solves the line in every load case needed (the cases in parallel), then \
             checks the structures (in parallel), the member checks once per structure and \
             case on the solved forces. The model is not changed.",
        );
        check_ui::how_computed(
            ui,
            "loads-page",
            "Per load case: the weather case's wires solved; at each structure point the sum of \
             its strings' forces, split into T (across the line, the bisector at an angle), L \
             (along it) and V (down); factored by the case's V, T and L factors (unfactored \
             shown on request).",
            help::structure_loads,
        );
        ui.separator();
        guide = guide.or(check_ui::section_help(
            ui,
            2,
            "Load cases",
            Some(anchors::CASES),
            Some((
                "The load case library's cases, each with its state.",
                "The cases of the project's load case library (Project › Structures › Load cases…), \
                 read again whenever the library is saved. A case whose weather case the \
                 project lacks cannot be computed: it is said here and in the results, never \
                 left out silently (add the weather case in Project › Criteria › Weather cases, or \
                 with the library's Add the default cases…). Which structures take which case \
                 is set by the structure groups (3) and, for the structures in no group, here \
                 (4).",
            )),
        ));
        let Some(path) = model.sources.load_cases.clone() else {
            // Expected in a new project: not an error.
            ui.label("No load case file yet: the structure loads are computed for its cases.");
            ui.label(
                egui::RichText::new(
                    "Add one in the Load cases library (Project › Structures › Load cases…): \
                     Browse… for a .ohllc file, New file… from a template, or Add the default \
                     cases….",
                )
                .small()
                .weak(),
            );
            if ui.button("Open the Load cases library").clicked() {
                crate::menu::request_page(
                    ui.ctx(),
                    crate::app::Tab::Library(crate::library::LibraryKind::LoadCases),
                );
            }
            self.guide = guide;
            return;
        };
        ui.horizontal(|ui| {
            ui.label("Load case file");
            ui.label(
                egui::RichText::new(
                    path.file_name()
                        .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
                )
                .strong(),
            );
            if ui.button("Load cases library…").clicked() {
                crate::menu::request_page(
                    ui.ctx(),
                    crate::app::Tab::Library(crate::library::LibraryKind::LoadCases),
                );
            }
        });
        let planned = self.planned(model);
        let (plan, sets, aligned) = (&planned.plan, &planned.sets, &planned.aligned);
        let cases: Vec<CaseInfo> = match self.library(model) {
            Some(Ok(c)) => c.clone(),
            Some(Err(e)) => {
                crate::menu::error_label(ui, e.as_str());
                self.guide = guide;
                return;
            }
            None => Vec::new(),
        };
        let running = self.running();
        ui.label(
            egui::RichText::new(format!(
                "{} in the library; {} computed by the setup below",
                check_ui::count(cases.len(), "load case"),
                plan.solve.len()
            ))
            .small(),
        );
        help::list(
            ui,
            "loads-library-cases",
            150.0,
            egui::ScrollArea::vertical()
                .id_salt("loads-library-cases")
                .auto_shrink([false, true]),
            |ui| {
                egui::Grid::new("loads-library-cases-grid")
                    .striped(true)
                    .spacing(help::GRID_SPACING)
                    .show(ui, |ui| {
                        for h in ["load case", "weather case", "taken by", "state"] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        for c in &cases {
                            ui.label(&c.name);
                            ui.label(&c.weather);
                            let takers = sets.takers(&c.name).len();
                            let computed =
                                plan.cases.values().filter(|v| v.contains(&c.name)).count();
                            ui.label(format!("{takers} structure(s); {computed} computed"));
                            match c.problem() {
                                Some(p) => {
                                    ui.colored_label(ui.visuals().error_fg_color, p);
                                }
                                None if takers == 0 => {
                                    ui.label(
                                        egui::RichText::new(
                                            "taken by no structure (the groups, its own list)",
                                        )
                                        .weak(),
                                    );
                                }
                                None if computed == 0 => {
                                    ui.label(
                                        egui::RichText::new("not computed (the setup below)")
                                            .weak(),
                                    );
                                }
                                None => {
                                    ui.label("computed on Run");
                                }
                            }
                            ui.end_row();
                        }
                    });
            },
        );
        ui.separator();
        // 3 Structure groups.
        let groups: Vec<(usize, &ohl_line::StructureGroup)> = model
            .line
            .structure_groups
            .iter()
            .enumerate()
            .filter(|(_, g)| !g.is_own_list())
            .collect();
        guide = guide.or(check_ui::section_help(
            ui,
            3,
            "Structure groups",
            Some(anchors::GROUPS),
            Some((
                "Each group run or not: its structures computed in the cases it gives.",
                "The groups of Project › Structures › Load cases per group: a structure takes the \
                 load cases of every group it is in (both groups' when in two); a load case's \
                 own list adds its case to the structures it picks (or whose ground its rule \
                 holds for) and takes it from those it excludes. Untick a group: its \
                 structures are not computed in this run; a structure also in a group run is \
                 computed for the cases of the groups run only (said in 5). The line's groups \
                 are not changed here. The structures on no alignment are at the bottom of \
                 each list, left out unless ticked.",
            )),
        ));
        if groups.is_empty() {
            ui.label(
                egui::RichText::new(
                    "The line has no structure groups: every structure takes every case (4). \
                     Groups are made in Project › Structures › Load cases per group….",
                )
                .small()
                .weak(),
            );
        }
        let mut choice = self.choice.clone();
        ui.add_enabled_ui(!running, |ui| {
            for (k, g) in &groups {
                let members = sets.members(*k);
                let mut on = choice.runs_group(&g.name);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .checkbox(&mut on, egui::RichText::new(&g.name).strong())
                        .on_hover_text("Run this group: its structures computed in its cases")
                        .changed()
                    {
                        choice.groups_off.retain(|x| x != &g.name);
                        if !on {
                            choice.groups_off.push(g.name.clone());
                        }
                    }
                    let computed = members
                        .iter()
                        .filter(|s| plan.cases.contains_key(*s))
                        .count();
                    ui.label(
                        egui::RichText::new(format!(
                            "{} ({computed} computed) — gives {}",
                            check_ui::count(members.len(), "structure"),
                            if g.load_cases.is_empty() {
                                "no load case (its structures take none from it)".to_owned()
                            } else {
                                g.load_cases.join(", ")
                            }
                        ))
                        .small(),
                    );
                });
                egui::CollapsingHeader::new(format!("{}: its structures", g.name))
                    .id_salt(("loads-group", k))
                    .show(ui, |ui| {
                        structure_ticks(
                            ui,
                            ("loads-group-ticks", *k),
                            members,
                            aligned,
                            &mut choice,
                            model,
                        );
                    });
            }
            // The cases' own lists: who takes a case beyond the groups.
            let own: Vec<(usize, &ohl_line::StructureGroup)> = model
                .line
                .structure_groups
                .iter()
                .enumerate()
                .filter(|(_, g)| g.is_own_list())
                .collect();
            if !own.is_empty() {
                ui.label(egui::RichText::new("Load cases' own lists").strong())
                    .on_hover_text(
                        "Set in Load cases… › Applies to: a case's own list adds the case to the \
                         structures it picks (or whose ground its rule holds for) on top of their \
                         groups' cases, and takes it from those it excludes. Not run or unrun \
                         here: they decide who takes their case.",
                    );
                for (k, g) in own {
                    let case = g.load_case.as_deref().unwrap_or_default();
                    let mut parts = Vec::new();
                    if !g.structures.is_empty() {
                        parts.push(format!("picks {}", g.structures.join(", ")));
                    }
                    if !g.rules.is_empty() {
                        parts.push(format!("rule: {}", g.rules.words(str::to_owned)));
                    }
                    if !sets.excluded(k).is_empty() {
                        parts.push(format!("excludes {}", sets.excluded(k).join(", ")));
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "{} — {} — taken by {} structure(s)",
                            g.label(),
                            if parts.is_empty() {
                                "no pick, no rule".to_owned()
                            } else {
                                parts.join("; ")
                            },
                            sets.takers(case).len()
                        ))
                        .small(),
                    );
                }
            }
        });
        ui.separator();
        // 4 Structures in no group.
        guide = guide.or(check_ui::section_help(
            ui,
            4,
            "Structures in no group",
            Some(anchors::ALONE),
            Some((
                "Every case of the library by the groups' rule: tick the cases run for them.",
                "A structure in no group takes every case of the library (less the cases whose \
                 own list excludes it). The cases ticked here are those computed for them in \
                 this run: a choice of this window, kept with its setup in the project; the \
                 line's groups are not changed (to give them cases for good, make them a group: \
                 Make these a group…). The structures on no alignment are at the bottom, left \
                 out unless ticked.",
            )),
        ));
        let alone: Vec<String> = sets.in_no_group().to_vec();
        if alone.is_empty() {
            ui.label(
                egui::RichText::new("Every structure is in a group.")
                    .small()
                    .weak(),
            );
        } else {
            ui.label(
                egui::RichText::new(format!(
                    "{} in no group: they take every case of the library{}",
                    check_ui::count(alone.len(), "structure"),
                    {
                        let out: Vec<String> = alone
                            .iter()
                            .filter_map(|id| match sets.of(id) {
                                ohl_line::CaseSet::EveryBut(c) => {
                                    Some(format!("{id} not {}", c.join(", ")))
                                }
                                _ => None,
                            })
                            .collect();
                        if out.is_empty() {
                            String::new()
                        } else {
                            format!(" (their own lists exclude: {})", out.join("; "))
                        }
                    }
                ))
                .small(),
            );
            ui.add_enabled_ui(!running, |ui| {
                ui.columns(2, |cols| {
                    cols[0].strong("Load cases run for them");
                    let items: Vec<crate::tick_list::Item> = cases
                        .iter()
                        .map(|c| {
                            crate::tick_list::Item::new(
                                &c.name,
                                match c.problem() {
                                    Some(p) => format!("{} — {p}", c.name),
                                    None => c.name.clone(),
                                },
                            )
                        })
                        .collect();
                    crate::tick_list::tick_list(
                        &mut cols[0],
                        "loads-alone-cases",
                        &items,
                        &mut choice.alone_cases,
                        160.0,
                    );
                    cols[1].strong("Structures");
                    structure_ticks(
                        &mut cols[1],
                        "loads-alone-structures",
                        &alone,
                        aligned,
                        &mut choice,
                        model,
                    );
                });
                if ui
                    .button("Make these a group…")
                    .on_hover_text(
                        "Selects the structures in no group that are ticked and opens Load cases \
                         per group, where New group and Add the selected make them a group that \
                         ticks its own cases (optional)",
                    )
                    .clicked()
                {
                    self.make_group = Some(
                        alone
                            .iter()
                            .filter(|id| choice.ticks(id, aligned.contains(*id)))
                            .cloned()
                            .collect(),
                    );
                }
            });
        }
        if choice != self.choice {
            self.choice = choice;
        }
        ui.separator();
        // 5 Before Run.
        guide = guide.or(check_ui::section_help(
            ui,
            5,
            "Before Run",
            Some(anchors::BEFORE),
            Some((
                "What Run computes, and what it leaves out (said, never silent).",
                "Run solves the line in each load case listed (the cases in parallel), then \
                 checks each structure computed in the cases it takes (the structures in \
                 parallel). Nothing is computed before Run; the results of an earlier run stay \
                 shown, marked out of date when the line or a library changed since.",
            )),
        ));
        let planned = self.planned(model);
        let plan = &planned.plan;
        let unknown: Vec<String> = cases
            .iter()
            .filter(|c| plan.solve.contains(&c.name) && c.weather_missing)
            .map(|c| c.name.clone())
            .collect();
        ui.label(format!(
            "{} computed · {} solved · {} structure checks",
            check_ui::count(plan.order.len(), "structure"),
            check_ui::count(plan.solve.len(), "load case"),
            plan.pairs()
        ));
        // (True: a structure is not checked in a case it should be.)
        let mut lines: Vec<(bool, String)> = Vec::new();
        if !unknown.is_empty() {
            lines.push((
                true,
                format!(
                    "not computable (no weather case of their name in the project): {} — the \
                     structures taking them are not checked in them",
                    unknown.join(", ")
                ),
            ));
        }
        for (id, off) in &plan.partly {
            lines.push((
                false,
                format!(
                    "{id}: in a group run and in {} not run — computed for the cases of the \
                     groups run only",
                    off.join(", ")
                ),
            ));
        }
        let mut why_count: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
        for (id, why) in &plan.skipped {
            why_count.entry(why.as_str()).or_default().push(id);
        }
        for (why, ids) in why_count {
            lines.push((
                false,
                format!("not computed ({why}): {} — {}", ids.len(), ids.join(", ")),
            ));
        }
        if !plan.none.is_empty() {
            lines.push((
                true,
                format!(
                    "{}: {} — no loads, not checked",
                    ohl_loads::TAKES_NO_LOAD_CASE,
                    plan.none.join(", ")
                ),
            ));
        }
        if !lines.is_empty() {
            let mut list: Vec<(help::Tone, String)> = lines
                .into_iter()
                .map(|(bad, l)| match bad {
                    true => (help::Tone::Red, l),
                    false => (help::Tone::Plain, l),
                })
                .collect();
            list.sort_by_key(|(tone, _)| *tone);
            help::notes(ui, "loads-before-run", 120.0, &list);
        }
        self.guide = guide;
    }

    /// The load cases of the results not computed (with why and the
    /// structures not checked in them) and the structures the run left
    /// out (with why), in a box of its own height.
    fn not_computed_ui(&self, ui: &mut egui::Ui) {
        let skipped = self.run_plan.as_ref().map_or(&[][..], |p| &p.skipped[..]);
        if self.failed.is_empty() && skipped.is_empty() {
            return;
        }
        let mut list: Vec<(help::Tone, String)> = (self.failed.iter())
            .map(|f| {
                let left_out = match f.structures.is_empty() {
                    true => String::new(),
                    false => format!(" — not checked in it: {}", f.structures.join(", ")),
                };
                let words = format!("not computed: {} — {}{left_out}", f.case, f.why);
                (help::Tone::Red, words)
            })
            .collect();
        let mut by: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
        for (id, why) in skipped {
            by.entry(why.as_str()).or_default().push(id);
        }
        list.extend(by.into_iter().map(|(why, ids)| {
            let words = format!("not computed ({why}): {}", ids.join(", "));
            (help::Tone::Plain, words)
        }));
        help::notes(ui, "loads-not-computed", 110.0, &list);
    }

    /// The Results tab.
    pub(crate) fn body_ui(&mut self, ui: &mut egui::Ui, model: &Model) -> Option<String> {
        let mut go = None;
        if model.sources.load_cases.is_none() {
            ui.label("No load case file yet (Setup › 2 Load cases).");
            return None;
        }
        let results = match &self.results {
            None => {
                ui.label(
                    "The loads the wires and strings put on the structures, at every \
                     attachment, in each load case. Run to see them.",
                );
                return None;
            }
            Some(Err(e)) => {
                crate::menu::error_label(ui, e);
                return None;
            }
            Some(Ok(r)) => r,
        };
        if let Some(a) = help::heading(ui, "Results", anchors::RESULTS) {
            self.guide = Some(a);
        }
        if let Some(what) = self.out_of_date(model)
            && crate::revision::banner(ui, &what, !self.running())
        {
            self.start(model, ui.ctx());
            return None;
        }
        // What the run did not compute, with why (never silently missing).
        self.not_computed_ui(ui);
        if results.is_empty() {
            if self.failed.is_empty() {
                ui.label("No load case was computed (Setup › 5 Before Run).");
            }
            return None;
        }
        // In a box that scrolls: the views and their table stay in sight.
        if !self.notes.is_empty() {
            help::notes(ui, "loads-notes", 80.0, &toned(&self.notes));
        }
        // The shared towers' own reasons, once computed (beside the run).
        if let Some(c) = &self.shared.last {
            let n = c.not_all_checked();
            if !n.is_empty() {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    egui::RichText::new(format!(
                        "NOT ALL CHECKED: the shared towers with the export's other lines — {} \
                         reason(s): the Shared towers view",
                        n.len()
                    ))
                    .small(),
                );
            }
        }
        let has_shared = self.shared.has_view();
        if !has_shared {
            self.shared.show = false;
        }
        ui.horizontal(|ui| {
            if ui
                .selectable_label(!self.show_usage && !self.shared.show, "Loads")
                .clicked()
            {
                self.show_usage = false;
                self.shared.show = false;
            }
            if ui
                .selectable_label(self.show_usage && !self.shared.show, "Usage")
                .on_hover_text(
                    "How much of its capacity each structure uses: its type's allowable spans \
                     (Method 1), allowable loads (Method 2), structure model (fe) and pole",
                )
                .clicked()
            {
                self.show_usage = true;
                self.shared.show = false;
            }
            if has_shared
                && ui
                    .selectable_label(
                        self.shared.show,
                        if self.shared.running() {
                            "Shared towers (computing…)"
                        } else {
                            "Shared towers"
                        },
                    )
                    .on_hover_text(
                        "Offline working set: the towers shared with another line of the \
                         export, with every line's sections on them under each line's cases, \
                         the worst kept (the network's code)",
                    )
                    .clicked()
            {
                self.shared.show = true;
            }
        });
        if self.shared.show {
            return self.shared.ui(ui);
        }
        if self.show_usage {
            for (w, red) in self.shared.usage_words() {
                if red {
                    ui.colored_label(ui.visuals().error_fg_color, egui::RichText::new(w).small());
                } else {
                    ui.label(egui::RichText::new(w).small());
                }
            }
            // What the load cases of the usage shown say in red (2026-12-28;
            // before, in the Loads view alone).
            let said: Vec<(help::Tone, String)> = match self.usage_case {
                0 => toned(&self.case_warnings),
                k => (results.get(k - 1))
                    .map_or_else(Vec::new, |r| toned(&r.notes))
                    .into_iter()
                    .filter(|(tone, _)| *tone == help::Tone::Red)
                    .collect(),
            };
            if !said.is_empty() {
                help::notes(ui, "usage-case-notes", 60.0, &said);
            }
            // This line's cases, then every line's on the shared towers.
            let names: Vec<String> = self.usage.iter().map(|c| c.case.clone()).collect();
            // A case with sections not solved misses their loads: said so.
            let incomplete: Vec<String> = results
                .iter()
                .filter(|r| !r.failed.is_empty())
                .map(|r| {
                    let mut at: Vec<&str> =
                        r.missing.iter().map(|m| m.structure.as_str()).collect();
                    at.dedup();
                    format!(
                        "{} ({} sections or jumpers; incomplete at {} structures)",
                        r.case.name,
                        r.failed.len(),
                        at.len()
                    )
                })
                .collect();
            if !incomplete.is_empty() {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    format!(
                        "not solved in: {} — the structures they hang on are not checked there \
                         (grey); see Loads",
                        incomplete.join(", ")
                    ),
                );
            }
            return self.usage_ui(ui, &names);
        }
        ui.horizontal(|ui| {
            let names: Vec<&str> = results.iter().map(|r| r.case.name.as_str()).collect();
            // Labels before their controls (the desktop app's rule).
            ui.label("Load case");
            egui::ComboBox::from_id_salt("structure-loads-case")
                .selected_text(names[self.case.min(names.len() - 1)])
                .width(220.0)
                .show_ui(ui, |ui| {
                    for (k, n) in names.iter().enumerate() {
                        ui.selectable_value(&mut self.case, k, *n);
                    }
                });
            ui.label("Structure");
            ui.add(egui::TextEdit::singleline(&mut self.filter).desired_width(100.0));
            ui.checkbox(&mut self.unfactored, "unfactored");
            // The table's Export CSV… writes the case shown; this one
            // every case (named apart, check pages' guidelines §4).
            if ui
                .button("Export every case (CSV)…")
                .on_hover_text(
                    "Every load case, every attachment, as one CSV file (the table's Export \
                     CSV… writes the case shown)",
                )
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("CSV", &["csv"])
                    .set_file_name("structure-loads.csv")
                    .save_file()
                && let Err(e) = std::fs::write(&path, ohl_loads::to_csv(results))
            {
                log::warn!("{}: {e}", path.display());
            }
        });
        let r = &results[self.case.min(results.len() - 1)];
        let c = &r.case;
        ui.label(
            egui::RichText::new(format!(
                "{} — weather {}, wires {}, factors V {} T {} L {}, strength {}{}",
                if c.description.is_empty() {
                    &c.name
                } else {
                    &c.description
                },
                c.weather,
                c.condition.as_str(),
                c.vertical,
                c.transverse,
                c.longitudinal,
                c.strength,
                if c.tags.is_empty() {
                    String::new()
                } else {
                    format!(" — {}", c.tags.join(", "))
                }
            ))
            .small(),
        );
        // The structure groups: only the structures whose groups give
        // this case (2026-11-15).
        if model.line.has_load_case_sets() {
            let sets = model.line.case_sets();
            let (with, without): (Vec<&ohl_line::Structure>, Vec<&ohl_line::Structure>) = model
                .line
                .structures
                .iter()
                .partition(|s| sets.takes(&s.id, &c.name));
            let none = sets.without_load_cases();
            ui.label(
                egui::RichText::new(format!(
                    "taken by {} of {} structures (their groups); not by: {}{}",
                    with.len(),
                    model.line.structures.len(),
                    if without.is_empty() {
                        "—".to_owned()
                    } else {
                        without
                            .iter()
                            .map(|s| s.id.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    },
                    if none.is_empty() {
                        String::new()
                    } else {
                        format!(
                            " — of them {}: {} (not checked)",
                            ohl_loads::TAKES_NO_LOAD_CASE,
                            none.join(", ")
                        )
                    }
                ))
                .small()
                .weak(),
            )
            .on_hover_text(
                "Each structure takes the load cases of its structure groups (Project › Structures \
                 › Load cases per group; both groups' when it is in two; in no group, every \
                 case). A structure not taking this case has no loads in it; one whose groups \
                 tick no case has no loads in any and is not checked — listed as such, never as \
                 passing.",
            );
        }
        // The settings of Loads for structures of before 2026-11-15: said
        // once, kept as read and no longer used.
        if let Some(note) = model.line.unused_structure_loads_note() {
            ui.label(egui::RichText::new(note).small().weak());
        }
        // What the case assumed (wind side, local conditions, removed and
        // broken wires, ice and snow on the structures), in a box of its
        // own height.
        if !r.notes.is_empty() {
            let mut list = toned(&r.notes);
            for (tone, n) in &mut list {
                *tone = (*tone).min(help::Tone::Plain);
                n.insert_str(0, "• ");
            }
            help::notes(ui, "loads-case-notes", 90.0, &list);
        }
        if !r.failed.is_empty() {
            // In a box of its own height, scrolled: a long list stays small.
            let mut list: Vec<(help::Tone, String)> = (r.failed.iter())
                .map(|f| (help::Tone::Red, format!("not solved: {f}")))
                .collect();
            // The structures whose loads lack them.
            let mut by: std::collections::BTreeMap<&str, Vec<String>> = Default::default();
            for m in &r.missing {
                by.entry(m.structure.as_str()).or_default().push(m.short());
            }
            list.extend(by.into_iter().map(|(s, wires)| {
                let words = format!(
                    "{s}: incomplete — not checked: {} in {}",
                    wires.join(", "),
                    r.case.name
                );
                (help::Tone::Red, words)
            }));
            help::notes(ui, "loads-not-solved", 130.0, &list);
        }
        // The shared results table (decided 2026-10-28): sortable, units in
        // the headers, searched, grouped by structure, CSV; a row clicked
        // goes to its structure; incomplete loads in the warning colour.
        // Built once per answer, load case shown, structure filter and
        // factored or not; not every frame.
        let filter = self.filter.trim().to_lowercase();
        use crate::check_ui::Col;
        let (case, unfactored) = (self.case.min(results.len() - 1), self.unfactored);
        let key = (self.generation, case, unfactored, filter.clone());
        let given = &self.given;
        let rows = self.rows.get_or_build(key, || {
            loads_shown(r, &filter)
                .map(|l| {
                    let by = given
                        .get(&(l.structure.clone(), r.case.set_name().to_owned()))
                        .map_or("", String::as_str);
                    load_row(r, l, unfactored, by)
                })
                .collect()
        });
        if let Some(k) = crate::check_ui::ResultTable::new(
            "structure-loads-rows",
            vec![
                Col::text("Structure"),
                Col::text("Point"),
                Col::text("Sets"),
                Col::num("Transverse [kN]"),
                Col::num("Longitudinal [kN]"),
                Col::num("Vertical [kN]"),
                Col::text("Sections"),
                Col::text("Given by"),
            ],
        )
        .rows_kept(rows)
        .no_filter()
        .group_by(&[0])
        .csv("structure-loads-table.csv")
        .ui(ui)
        {
            go = loads_shown(r, &filter).nth(k).map(|l| l.structure.clone());
        }
        go
    }

    /// The usage view; returns a structure to go to.
    fn usage_ui(&mut self, ui: &mut egui::Ui, names: &[String]) -> Option<String> {
        let mut go = None;
        // Load case: 0 = the governing one of each structure, k + 1 = case k.
        ui.horizontal_wrapped(|ui| {
            let shown = match self.usage_case {
                0 => "governing (every case)".to_owned(),
                k => names.get(k - 1).cloned().unwrap_or_default(),
            };
            ui.label("Load case");
            egui::ComboBox::from_id_salt("structure-usage-case")
                .selected_text(shown)
                .width(220.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.usage_case, 0, "governing (every case)");
                    for (k, n) in names.iter().enumerate() {
                        ui.selectable_value(&mut self.usage_case, k + 1, n);
                    }
                });
            ui.label("Structure");
            ui.add(egui::TextEdit::singleline(&mut self.filter).desired_width(100.0));
            if ui
                .button("Export CSV…")
                .on_hover_text("Every load case, every structure")
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("CSV", &["csv"])
                    .set_file_name("structure-usage.csv")
                    .save_file()
                && let Err(e) = std::fs::write(&path, ohl_loads::capacity::usage_csv(&self.usage))
            {
                log::warn!("{}: {e}", path.display());
            }
            ui.checkbox(&mut self.colour_structures, "Colour structures by usage")
                .on_hover_text(
                    "The structures coloured in the plan and 3D views by their usage in the \
                     load case chosen here (a legend in the views); those not checked because a \
                     wire at them did not solve in a neutral colour",
                );
        });
        let rows: Vec<(&str, &StructureUsage)> = match self.usage_case {
            0 => ohl_loads::capacity::governing(&self.usage),
            k => self.usage.get(k - 1).map_or_else(Vec::new, |c| {
                let mut v: Vec<(&str, &StructureUsage)> =
                    c.structures.iter().map(|s| (c.case.as_str(), s)).collect();
                v.sort_by(|a, b| {
                    let u = |s: &StructureUsage| s.governing().map_or(-1.0, |g| g.usage);
                    u(b.1).total_cmp(&u(a.1))
                });
                v
            }),
        };
        // Incomplete: in the case shown, or (governing) in any case — with
        // the cases and the wires not solved.
        let not_checked = |s: &StructureUsage| -> Option<String> {
            match self.usage_case {
                0 => {
                    let cases = ohl_loads::capacity::incomplete_cases(&self.usage, &s.structure);
                    (!cases.is_empty()).then(|| {
                        let mut wires: Vec<String> = Vec::new();
                        for (_, u) in &cases {
                            for m in &u.missing {
                                let w = m.short();
                                if !wires.contains(&w) {
                                    wires.push(w);
                                }
                            }
                        }
                        format!(
                            "not checked: {} in {}",
                            wires.join(", "),
                            cases.iter().map(|c| c.0).collect::<Vec<_>>().join(", ")
                        )
                    })
                }
                k if s.is_incomplete() => Some(format!(
                    "{} in {}",
                    s.not_checked_text(),
                    names.get(k - 1).map_or("", String::as_str)
                )),
                _ => None,
            }
            // A case of its set not in the library (2026-11-14): not
            // checked in it, never a pass.
            .or_else(|| (!s.unknown_cases.is_empty()).then(|| s.not_checked_text()))
            // A case it was to be computed in that was not computed
            // (2026-11-15): the governing usage misses it, never a pass.
            .or_else(|| {
                let failed = self.failed_at(&s.structure);
                (self.usage_case == 0 && !failed.is_empty()).then(|| {
                    format!(
                        "not checked in {}: not computed",
                        failed
                            .iter()
                            .map(|f| f.case.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })
            })
        };
        let checked = rows
            .iter()
            .filter(|r| r.1.governing().is_some() && not_checked(r.1).is_none())
            .count();
        // What each comes to over every case (the governing view), and how
        // many are no plain pass for something not checked (2026-12-21).
        let overall = match self.usage_case {
            0 => ohl_loads::capacity::over_the_cases(&self.usage),
            _ => Default::default(),
        };
        let mark_of = |s: &StructureUsage| match self.usage_case {
            0 => UsageMark::overall(s, overall.get(s.structure.as_str())),
            _ => UsageMark::of(s),
        };
        let not_safe = rows
            .iter()
            .filter(|r| mark_of(r.1) == UsageMark::NotSafe)
            .count();
        let over = rows
            .iter()
            .filter(|r| {
                r.1.governing()
                    .is_some_and(|g| classify_usage(g.usage) == UsageClass::Over)
            })
            .count();
        let incomplete: Vec<&StructureUsage> = match self.usage_case {
            0 => {
                let mut seen = std::collections::BTreeSet::new();
                self.usage
                    .iter()
                    .flat_map(|c| c.structures.iter())
                    .filter(|s| s.is_incomplete() && seen.insert(s.structure.clone()))
                    .collect()
            }
            k => self.usage.get(k - 1).map_or_else(Vec::new, |c| {
                c.structures.iter().filter(|s| s.is_incomplete()).collect()
            }),
        };
        ui.label(
            egui::RichText::new(format!(
                "{checked} structures checked, {over} over 100 %, {}{} not checked (a wire not \
                 solved){}{}",
                if not_safe > 0 {
                    format!("{not_safe} not all checked (NOT ON THE SAFE SIDE: hover why), ")
                } else {
                    String::new()
                },
                incomplete.len(),
                {
                    // A case of its set not in the library (2026-11-14).
                    let mut seen = std::collections::BTreeSet::new();
                    for c in &self.usage {
                        for s in c.structures.iter().filter(|s| !s.unknown_cases.is_empty()) {
                            seen.insert(s.structure.as_str());
                        }
                    }
                    if seen.is_empty() {
                        String::new()
                    } else {
                        format!(
                            ", {} not checked (a load case of its groups not in the library: {})",
                            seen.len(),
                            seen.into_iter().collect::<Vec<_>>().join(", ")
                        )
                    }
                },
                if checked == 0 {
                    " — give the structure types a [capacity] (allowable spans, \
                     allowable loads) to check them"
                } else {
                    ""
                }
            ))
            .small(),
        );
        // Not checked: at the end, with why.
        let unchecked: Vec<&StructureUsage> = match self.usage_case {
            0 => self
                .usage
                .first()
                .map(|c| {
                    c.structures
                        .iter()
                        .filter(|s| s.governing().is_none())
                        .collect()
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let filter = self.filter.trim().to_lowercase();
        let (error, ok) = (ui.visuals().error_fg_color, crate::menu::ok_color(ui));
        let pct = |c: Option<&ohl_loads::capacity::Check>| match c {
            None => egui::RichText::new("—").weak(),
            Some(c) => {
                let text = if c.usage.is_finite() {
                    format!("{} %", limit::percent(c.usage, 0))
                } else {
                    "not allowed".into()
                };
                let colour = match classify_usage(c.usage) {
                    UsageClass::Over => error,
                    _ if c.not_safe > 0 => {
                        let [r, g, b] = UsageMark::NotSafe.color();
                        egui::Color32::from_rgb(r, g, b)
                    }
                    UsageClass::Near => egui::Color32::from_rgb(255, 170, 60),
                    UsageClass::Pass | UsageClass::NotSafe => ok,
                };
                egui::RichText::new(text).monospace().color(colour)
            }
        };
        // Both ways: its many columns scroll sideways in the window's
        // 860 px rather than widening it.
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("structure-usage")
                    .striped(true)
                    .spacing(help::GRID_SPACING)
                    .show(ui, |ui| {
                        for h in [
                            "structure",
                            "type",
                            "usage",
                            "spans",
                            "loads",
                            "fe",
                            "pole",
                            "governs",
                            "load case",
                            "angle °",
                            "wind span m",
                            "weight span m",
                        ] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        let listed: std::collections::BTreeSet<&str> = rows
                            .iter()
                            .filter(|r| r.1.governing().is_some())
                            .map(|r| r.1.structure.as_str())
                            .chain(unchecked.iter().map(|s| s.structure.as_str()))
                            .collect();
                        // Incomplete without any check: listed too.
                        let extra: Vec<(&str, &StructureUsage)> = incomplete
                            .iter()
                            .filter(|s| !listed.contains(s.structure.as_str()))
                            .map(|s| ("", *s))
                            .collect();
                        let shown = rows
                            .iter()
                            .filter(|r| r.1.governing().is_some())
                            .chain(
                                unchecked
                                    .iter()
                                    .map(|s| ("", *s))
                                    .collect::<Vec<_>>()
                                    .iter(),
                            )
                            .chain(extra.iter())
                            .filter(|r| {
                                filter.is_empty() || r.1.structure.to_lowercase().contains(&filter)
                            })
                            .take(5000)
                            .cloned()
                            .collect::<Vec<_>>();
                        for (case, s) in shown {
                            let not = not_checked(s);
                            // Incomplete: grey, "not checked", the usage
                            // of the loads there are only on hover.
                            let grey = |t: egui::RichText| {
                                if not.is_some() {
                                    t.color(INCOMPLETE).italics()
                                } else {
                                    t
                                }
                            };
                            if ui
                                .link(grey(egui::RichText::new(&s.structure)))
                                .on_hover_text("Go to this structure")
                                .clicked()
                            {
                                go = Some(s.structure.clone());
                            }
                            ui.label(grey(egui::RichText::new(
                                s.structure_type.as_deref().unwrap_or("—"),
                            )));
                            let g = s.governing();
                            if not.is_some() {
                                let r = ui.label(
                                    egui::RichText::new("not checked")
                                        .color(INCOMPLETE)
                                        .italics(),
                                );
                                if let Some(g) = g {
                                    r.on_hover_text(format!(
                                        "{} % from the loads there are (a wire is missing)",
                                        limit::percent(g.usage, 0)
                                    ));
                                }
                                for c in [&s.spans, &s.loads, &s.fe, &s.pole] {
                                    ui.label(
                                        egui::RichText::new(if c.is_some() { "?" } else { "—" })
                                            .color(INCOMPLETE),
                                    );
                                }
                            } else {
                                // Violet with anything not checked in any
                                // of the cases shown, with why.
                                let r = ui.label(match (g, mark_of(s)) {
                                    (Some(g), UsageMark::NotSafe) => {
                                        let [r, gr, b] = UsageMark::NotSafe.color();
                                        egui::RichText::new(format!(
                                            "{} %",
                                            limit::percent(g.usage, 0)
                                        ))
                                        .monospace()
                                        .color(egui::Color32::from_rgb(r, gr, b))
                                    }
                                    _ => pct(g),
                                });
                                if mark_of(s) == UsageMark::NotSafe {
                                    r.on_hover_ui(|ui| {
                                        for line in not_safe_lines(
                                            s,
                                            overall.get(s.structure.as_str()),
                                            &self.usage,
                                        ) {
                                            ui.label(line);
                                        }
                                    });
                                }
                                ui.label(pct(s.spans.as_ref()));
                                ui.label(pct(s.loads.as_ref()));
                                ui.label(pct(s.fe.as_ref()));
                                ui.label(pct(s.pole.as_ref()));
                            }
                            match (&not, g) {
                                (Some(text), _) => ui.colored_label(INCOMPLETE, text),
                                (None, Some(g)) => ui.label(&g.governs),
                                (None, None) => {
                                    ui.label(egui::RichText::new(s.notes.join("; ")).weak())
                                }
                            };
                            ui.label(case);
                            ui.label(format!("{:.1}", s.line_angle_deg));
                            ui.label(format!("{:.0}", s.wind_span));
                            ui.label(s.weight_span.map_or(String::new(), |[lo, hi]| {
                                if (hi - lo).abs() < 0.5 {
                                    format!("{hi:.0}")
                                } else {
                                    format!("{lo:.0} – {hi:.0}")
                                }
                            }));
                            ui.end_row();
                        }
                    });
            });
        go
    }
}

/// Why structure `s` is no plain pass, one line a reason (hover text): of
/// the case shown, or over every case the first of those marked.
fn not_safe_lines(
    s: &StructureUsage,
    over: Option<&ohl_loads::capacity::Overall>,
    usage: &[ohl_loads::capacity::CaseUsage],
) -> Vec<String> {
    let mut lines = vec![
        "Not all checked, NOT ON THE SAFE SIDE: its usage can be higher than shown.".to_owned(),
    ];
    let marked = over.and_then(|o| {
        let case = o.cases.first()?;
        let u = usage.iter().find(|c| c.case == *case)?;
        let u = u.structures.iter().find(|x| x.structure == s.structure)?;
        lines.push(format!("In {}:", o.cases.join(", ")));
        Some(u)
    });
    let u = marked.unwrap_or(s);
    if u.not_safe() > 0 {
        lines.push(format!(
            "{} check(s) with a part not done (what governs says which)",
            u.not_safe()
        ));
    }
    lines.extend(u.left_out().map(str::to_owned));
    lines
}

/// The structures of a tick list and its rows.
type StructurePart = (Vec<String>, crate::object_list::Rows);

/// The structures `ids` on an alignment, and those on none, to list: made
/// once for these and the routes worked on.
fn structure_parts(
    ctx: &egui::Context,
    id: egui::Id,
    ids: &[String],
    aligned: &std::collections::BTreeSet<String>,
    model: &Model,
) -> std::sync::Arc<[StructurePart; 2]> {
    use crate::object_list::{Division, Entry};
    let key = (ids.to_vec(), aligned.clone());
    crate::object_list::kept_for(ctx, id, model, &key, || {
        let types: std::collections::HashMap<&str, &str> = model
            .line
            .structures
            .iter()
            .filter_map(|s| Some((s.id.as_str(), s.structure_type.as_deref()?)))
            .collect();
        let routes = model.routes_of();
        let (on, off): (Vec<String>, Vec<String>) =
            ids.iter().cloned().partition(|s| aligned.contains(s));
        [on, off].map(|list| {
            let entries = list
                .iter()
                .map(|s| {
                    let label = match types.get(s.as_str()) {
                        Some(t) => format!("{s} — {t}"),
                        None => s.clone(),
                    };
                    Entry::new(s, label, routes.structures.get(s))
                })
                .collect();
            let rows = model.divided(entries, Division::Routes);
            (list, rows)
        })
    })
}

/// The tick lists of structures `ids`: those on an alignment, then those
/// on none under their own heading, left out unless ticked (decided
/// 2026-11-15); the ticks go into `choice` (one state per structure, the
/// same in every list it is in).
fn structure_ticks(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    ids: &[String],
    aligned: &std::collections::BTreeSet<String>,
    choice: &mut crate::loads_plan::Choice,
    model: &Model,
) {
    let parts = structure_parts(ui.ctx(), egui::Id::new(id), ids, aligned, model);
    for (part, on_alignment) in [(0, true), (1, false)] {
        let (list, rows) = &parts[part];
        if list.is_empty() {
            continue;
        }
        if !on_alignment {
            ui.label(
                egui::RichText::new("Not on an alignment (not computed unless ticked)")
                    .small()
                    .strong(),
            );
        }
        let named: std::collections::HashSet<&String> = if on_alignment {
            choice.structures_off.iter().collect()
        } else {
            choice.structures_on.iter().collect()
        };
        let mut chosen = Some(
            list.iter()
                .filter(|s| named.contains(s) != on_alignment)
                .cloned()
                .collect::<Vec<_>>(),
        );
        drop(named);
        let how = crate::tick_list::How::default();
        if crate::tick_list::object_ticks(ui, (id, part), rows, how, &mut chosen, 140.0) {
            let on: Option<std::collections::HashSet<String>> =
                chosen.map(|c| c.into_iter().collect());
            choice.tick_all(list, on_alignment, |s| {
                on.as_ref().is_none_or(|on| on.contains(s))
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable as _};

    /// With more notes than the box holds, the red ones come first and are
    /// seen, whatever order they came in; then what may be stale.
    #[test]
    fn the_red_notes_of_a_run_come_first() {
        let mut notes: Vec<String> = (0..20).map(|k| format!("note {k}")).collect();
        notes.push("They may be stale: x".into());
        notes.push("NOT ALL CHECKED: a\nNOT ON THE SAFE SIDE: b".into());
        notes.push("The export is STALE".into());
        let list = toned(&notes);
        let words: Vec<&str> = list.iter().take(6).map(|(_, n)| n.as_str()).collect();
        assert_eq!(
            words,
            [
                "NOT ALL CHECKED: a",
                "NOT ON THE SAFE SIDE: b",
                "The export is STALE",
                "They may be stale: x",
                "note 0",
                "note 1"
            ]
        );
        let mut h = Harness::new_ui(move |ui| help::notes(ui, "notes-test", 80.0, &list));
        h.run();
        let edge = h.get_by_label(ohl_ui::notes::LIST_HANDLE).rect().top();
        for red in [
            "⏵ Errors (1)",
            "⏵ Not checked (1)",
            "⏵ Not on the safe side (1)",
        ] {
            assert!(h.get_by_label(red).rect().bottom() <= edge, "{red}");
        }
        assert!(h.query_by_label("⏵ Warnings (1)").is_some());
        assert!(h.query_by_label("⏵ Notes (20)").is_some());
    }
}
