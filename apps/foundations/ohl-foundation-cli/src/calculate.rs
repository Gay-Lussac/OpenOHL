// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl-foundation calculate`: a foundation in its ground under a
//! structure's loads, and what norm plugins say of it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use clap::Args;
use ohl_core::budget::Budget;
use ohl_foundation_calc::feet::Places;
use ohl_foundation_calc::report::LoadCases;
use ohl_foundation_calc::report::{NO_DESIGN_CODE, summary};
use ohl_foundation_calc::{Input, Results, RotationLimit, calculate, slope, within};
use ohl_foundation_link::check::{Checked, Inside, Norm, check, lines};
use ohl_foundation_link::check_report::{Head, report_headed, today, typed};
use ohl_foundation_link::stands::strength_known;
use ohl_foundation_link::{Giving, OnGiving, steel};
use ohl_foundation_model::inside::Profiles;
use ohl_foundation_model::loads::SupportLoads;
use serde::Serialize;

use crate::files;
use crate::loads::SolveArgs;

#[derive(Args)]
pub struct CalculateArgs {
    /// Foundation (.ohlfo).
    #[arg(short, long)]
    foundation: PathBuf,
    /// Ground (.ohlgr).
    #[arg(short, long)]
    ground: PathBuf,
    /// Loads (.json, as `ohl-foundation loads` writes them).
    #[arg(short, long, required_unless_present = "structure")]
    loads: Option<PathBuf>,
    /// The structure itself (.ohls) in place of its loads, solved as `loads`
    /// does. With made load cases it is solved again under every factor a
    /// norm puts on them, because one that bends gives its foundation more
    /// than in proportion.
    #[arg(long, conflicts_with = "loads")]
    structure: Option<PathBuf>,
    #[command(flatten)]
    parts: files::PartsArgs,
    #[command(flatten)]
    how: SolveArgs,
    /// The feet give: every load case is solved on this foundation in this
    /// ground too, until structure and ground agree. The loads on feet that
    /// do not move are always calculated and checked beside it.
    #[arg(long, requires = "structure")]
    feet_give: bool,
    /// The slope as a whole too: the body of ground that slides first with the
    /// foundation on it, under every load case, and F, how many times stronger
    /// the ground is than it needs. Seconds to minutes. No limit is put on F.
    #[arg(long)]
    slope: bool,
    /// The longest one search for that body takes, min; without it four times
    /// the estimate, and 5 min at least. Over it there is no F as a result, only
    /// the lowest found so far. A norm that judges the slope has it searched
    /// again in its situations, each with a limit of its own.
    #[arg(long, requires = "slope", value_parser = clap::value_parser!(u32).range(1..))]
    slope_minutes: Option<u32>,
    /// The largest rotation (its tangent) the project or its norm allows:
    /// rotations get a ratio to it. There is no default.
    #[arg(long)]
    rotation_limit: Option<f64>,
    /// Where that value is from, in words, for the report.
    #[arg(long, requires = "rotation_limit", default_value = "given by the user")]
    rotation_limit_source: String,
    /// Check it by a norm plugin, `plugin` or `plugin/method`, looked for in
    /// `Plugins` beside the foundation file, then in the user's plugin
    /// folder. More than once: each on its own.
    #[arg(long = "norm")]
    norms: Vec<String>,
    /// Write the results (.json).
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Write the report, one printable page (.html).
    #[arg(short, long)]
    report: Option<PathBuf>,
    /// In the report, of each method only the load case that governs, and
    /// those above the limit or without an answer. (Calculated are all.)
    #[arg(long, requires = "report")]
    governing_only: bool,
}

/// The results file: the calculation, and beside it the checks asked for.
#[derive(Serialize)]
struct Written<'a> {
    #[serde(flatten)]
    results: &'a Results,
    #[serde(skip_serializing_if = "<[Checked]>::is_empty")]
    checks: &'a [Checked],
}

/// Seconds in words.
fn in_words(seconds: f64) -> String {
    match seconds < 90.0 {
        true => format!("{:.0} s", seconds.ceil()),
        false => format!("{:.0} min", (seconds / 60.0).ceil()),
    }
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("→ {}", path.display());
    Ok(())
}

pub fn run(args: &CalculateArgs) -> Result<(), String> {
    let foundation = args.parts.foundation(&args.foundation)?;
    let ground = args.how.ground(&args.ground)?;
    let read = (args.structure.as_ref())
        .map(|file| args.how.read(file))
        .transpose()?;
    let giving = args.feet_give.then_some(Giving {
        foundation: &foundation,
        ground: &ground,
        progress: None,
    });
    let structure = read.as_ref().map(|r| r.structure(giving));
    let (mut loads, giving) = match (&args.loads, &read, &structure) {
        (Some(file), ..) => (files::read(file, SupportLoads::parse)?, None),
        (None, Some(read), Some(structure)) => read.solve(structure)?,
        _ => return Err("give --loads or --structure".into()),
    };
    strength_known(&mut loads, &ground);
    let limit = args.rotation_limit.map(|tan| RotationLimit {
        tan,
        source: args.rotation_limit_source.clone(),
    });
    let input = Input {
        foundation: &foundation,
        ground: &ground,
        loads: &loads,
        rotation_limit: limit.as_ref(),
        software: &crate::software(),
    };
    // (A plugin that is not there is said before anything is calculated.)
    let beside = args.foundation.parent().unwrap_or(Path::new("."));
    let norms = (args.norms.iter())
        .map(|n| Norm::find(n, beside))
        .collect::<Result<Vec<_>, _>>()?;
    let mut results = calculate(&input)?;
    let feet: Vec<[f64; 3]> = loads.feet.iter().map(|f| f.position).collect();
    let profiles = (read.as_ref()).map_or_else(Profiles::default, |r| r.profiles(&feet));
    let at_limit = giving.as_ref().map_or(&[][..], |g| &g.at_limit);
    within::add(&mut results, &input, &profiles, at_limit);
    let own = (args.slope_minutes).map(|m| Duration::from_secs(60 * u64::from(m)));
    let budget = own.map_or_else(Budget::new, |limit| Budget::new().time_limit(limit));
    let told = AtomicUsize::new(0);
    let started = Instant::now();
    let progress = |done: usize, of: usize| {
        // (Every tenth part of it, once.)
        let tenth = 10 * done / of.max(1);
        if tenth > told.fetch_max(tenth, Ordering::Relaxed) {
            let so_far = started.elapsed().as_secs();
            eprintln!("the slope as a whole: {done} of {of} searches, {so_far} s so far");
        }
    };
    let search = args.slope.then_some(slope::Run {
        budget: &budget,
        slower: own.is_none().then_some(1.0),
        progress: &progress,
    });
    if let Some(run) = search {
        let seconds = slope::seconds(slope::size_of(&input));
        let limit = own.unwrap_or_else(|| slope::allowed(seconds));
        eprintln!(
            "the slope as a whole: {} load cases, about {}, at most {}; Ctrl-C ends the run without \
             a result",
            loads.cases.len(),
            in_words(seconds),
            in_words(limit.as_secs_f64())
        );
        results.with_slope(slope::calculate(&input, run), &input)?;
        told.store(0, Ordering::Relaxed);
    }
    let places = Places::on(&foundation, &ground, &loads);
    let own = summary(&results).into_iter();
    for line in own.chain(giving.iter().flat_map(OnGiving::lines)) {
        println!("{}", places.said(&line));
    }
    if let Some(s) = &results.slope {
        println!("{}.", places.said(&s.in_short(&loads)));
        if let Some((_, _, b)) = s.lowest() {
            println!("{}", places.said(&b.words()));
        }
        s.notes.iter().for_each(|n| println!("{}", places.said(n)));
    }
    for line in results.notes.iter().chain(&results.not_calculated) {
        println!("{}", places.said(line));
    }
    for line in files::taken(&foundation.taken) {
        println!("{line}");
    }
    for line in &results.to_confirm {
        println!("to confirm: {line}");
    }
    let inside = Inside {
        profiles: &profiles,
        at_limit,
        slope: search,
    };
    let checks: Vec<Checked> = (norms.iter())
        .map(|n| check(n, &input, &results, structure.as_ref(), inside))
        .collect();
    if checks.is_empty() {
        println!("{NO_DESIGN_CODE}");
    }
    for c in &checks {
        let places = places.clone().keeping(&c.verdicts);
        lines(c).iter().for_each(|l| println!("{}", places.said(l)));
    }
    if let Some(p) = &args.output {
        let text = serde_json::to_string_pretty(&Written {
            results: &results,
            checks: &checks,
        })
        .map_err(|e| e.to_string())?;
        write(p, &(text + "\n"))?;
    }
    if let Some(p) = &args.report {
        let head = Head {
            giving: giving.as_ref(),
            cases: match args.governing_only {
                true => LoadCases::Governing,
                false => LoadCases::All,
            },
            ..Head::default()
        };
        let mut doc = report_headed(&input, &results, &checks, &today(), &head);
        steel::in_report(&mut doc, &foundation, &feet, &ground, &profiles);
        doc.take_marks_out(|| typed(&input, structure.as_ref(), &norms));
        write(p, &doc.html())?;
    }
    Ok(())
}
