// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The report of the vegetation and danger trees from the last run of
//! Checks › Vegetation: its findings as they are, in work sites; the
//! cross-sections on the wires as the run solved them (a saved run holds no
//! wires: solved once more).

use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use eframe::egui;
use ohl_clearance::positions::{PositionOptions, Positions, UnbalancedIce};
use ohl_clearance::work_sites::{self, SpanName};
use ohl_line::Line;
use ohl_line::local::Purpose;
use ohl_reports::danger_trees::{self, Questionable};
use ohl_weather::WeatherCase;

use super::{Checks, Kind, Made, ReportsWindow};
use crate::check_ui;
use crate::model::Model;
use crate::run_on::{Reads, RunOn};
use crate::vegetation::{Ice, Report, Settings, VegetationWindow};

/// Where the check is.
pub(super) const MENU: &str = "Checks › Vegetation";

/// The Vegetation window's last run (or the saved run it shows), and what
/// it was run with that its result does not hold.
#[derive(Clone, Copy)]
pub struct VegetationRun<'a> {
    /// The result.
    pub report: &'a Result<Report, String>,
    /// **Use local conditions**.
    pub local: bool,
    /// The circuits, routes and sections.
    pub scope: &'a check_ui::Scope,
    /// The grouping distance of the work sites, m.
    pub distance: f64,
}

impl<'a> VegetationRun<'a> {
    /// The run `w` shows.
    pub fn of(w: &'a VegetationWindow) -> Option<Self> {
        Some(Self {
            report: w.job.result.as_ref()?,
            local: w.local,
            scope: &w.scope,
            distance: w.settings.site_distance,
        })
    }

    /// Which run it is: another count, another run (a saved run opened
    /// has no count of its own).
    pub fn count(w: &VegetationWindow) -> u64 {
        let shown = w.job.result.as_ref().and_then(|r| r.as_ref().ok());
        crate::revision::hash_debug(&(
            w.job.generation,
            shown.map(|r| (&r.saved, r.points, r.grow.len(), r.fall.len())),
        ))
    }

    /// How the run stands, in words.
    pub(super) fn words(&self, r: &Report) -> String {
        let trees = if r.questionable_points > 0 {
            format!(", {} questionable", r.questionable_points)
        } else {
            String::new()
        };
        let head = (r.early.as_ref()).map_or(String::new(), |e| format!("{}; ", e.words()));
        format!(
            "{head}{} growing in, {} falling in{trees} — a cross-section for each work site",
            check_ui::count(r.grow.len(), "point"),
            check_ui::count(r.fall.len(), "point")
        )
    }
}

/// The wires' positions a saved run was made against, solved again: those of
/// `spans` (the sites' worst points were found against them) also with more
/// ice on them where the run had it.
fn positions(
    line: &Line,
    library: &ohl_cables::Library,
    cases: &[WeatherCase],
    settings: &Settings,
    spans: impl Fn(&Positions) -> Vec<usize>,
    budget: &ohl_core::budget::Budget,
) -> Result<Positions, String> {
    let options = PositionOptions {
        swing_arc: settings.arc,
        wind_steps: settings.steps.stepped.then_some(settings.steps),
        jumpers: false,
        band_margin: settings.steps.band_margin,
        band_levels: settings.steps.band_levels,
        ..PositionOptions::default()
    };
    let mut out = ohl_clearance::positions::solve_positions(line, library, cases, options, budget)?;
    let ice = match settings.ice.0 {
        Ice::Off => return Ok(out),
        Ice::OfCase => UnbalancedIce::CaseIce,
        Ice::Thickness => UnbalancedIce::ExtraThickness(settings.ice.1 / 1000.0),
        Ice::Extra => UnbalancedIce::ExtraLoad(settings.ice.1),
        Ice::Concentrated => UnbalancedIce::Concentrated(settings.ice.1),
    };
    let spans = spans(&out);
    ohl_clearance::positions::add_unbalanced_ice(
        &mut out, line, library, cases, ice, &spans, budget,
    )?;
    Ok(out)
}

impl ReportsWindow {
    /// The report of the last vegetation run, in the background.
    ///
    /// Expected cost: a check of one point per work site (no points are
    /// read); of a saved run its solves first. Out of date: no solve, no
    /// cross-sections (the line is another).
    pub(super) fn start_danger_trees(
        &mut self,
        model: &Model,
        ctx: &egui::Context,
        checks: &Checks<'_>,
    ) {
        let Some((run, stale)) = checks.vegetation else {
            return;
        };
        let Ok(report) = run.report else { return };
        let report = report.clone();
        let stale = stale.map(str::to_owned);
        let cases: Vec<WeatherCase> = (report.cases.iter())
            .filter_map(|n| model.cases.iter().find(|c| &c.case.name == n))
            .map(|c| c.case.clone())
            .collect();
        // (What it runs on worked out with the job, off the window's thread.)
        let copy = model.shared_copy();
        let (scope, ticked) = (run.scope.clone(), run.local);
        let distance = run.distance;
        let (line, library) = (model.line.clone(), model.library.clone());
        let ground = model.ground_for_checks();
        let classes: Vec<(u8, String)> = (model.scheme.classes.iter())
            .map(|c| (c.code, c.name.clone()))
            .collect();
        self.done = Arc::new(AtomicUsize::new(0));
        self.total = 1;
        self.job.run_units = 1;
        let asked = self.asked(model, Kind::DangerTrees, checks);
        let budget = ohl_core::budget::Budget::new()
            .time_limit(std::time::Duration::from_secs(3600))
            .cancel_token(self.job.cancel_token());
        self.job.start_at(ctx, model.revision(), asked, move || {
            let on = RunOn::of(&copy, &scope, Reads::Own);
            let local =
                crate::local_solve::prepare(on.line(&copy.line), ticked, Purpose::Clearance);
            drop(copy);
            let solved =
                ohl_clearance::calculation::line_for(local.line(), report.settings.calculation)
                    .into_owned();
            let findings = Arc::new(report.findings());
            let sites = Arc::new(work_sites::work_sites(&*findings, distance));
            let names = Arc::new(report.span_names(&line));
            let mut params = report.settings.params();
            params.structures = solved.solver.structures;
            let mut notes = report.notes.clone();
            let mut drawn = Vec::new();
            if stale.is_some() {
                notes.push("No cross-sections: the run is out of date.".into());
            } else if !sites.sites.is_empty() {
                let at = match &report.wires {
                    Some(w) => Ok(Arc::clone(w)),
                    None => positions(
                        &solved,
                        &library,
                        &cases,
                        &report.settings,
                        |p| danger_trees::spans_drawn(&*findings, &sites, &names, p),
                        &budget,
                    )
                    .map(Arc::new),
                };
                match at {
                    Ok(p) => {
                        drawn = danger_trees::drawn(
                            &*findings,
                            &sites,
                            &names,
                            &p,
                            &params,
                            ground.as_deref(),
                        );
                    }
                    Err(e) => notes.push(format!("Cross-sections not drawn: {e}")),
                }
            }
            let questionable: Vec<Questionable> = (report.questionable.iter())
                .map(|q| Questionable {
                    point: q.point,
                    class: q.class,
                    near: near(&report, q.place, &line),
                    distance: q.distance,
                    why: report.why(q),
                })
                .collect();
            let early = report.early.as_ref();
            let unchecked =
                ohl_reports::gis::Unchecked::of(&line, early.map_or(&[], |e| &e.not_checked));
            let inp = danger_trees::Inputs {
                line: &line,
                findings: &*findings,
                sites: &sites,
                names: &names,
                drawn: &drawn,
                questionable: &questionable,
                questionable_points: report.questionable_points,
                params: &params,
                has_ground: ground.is_some(),
                points: report.points,
                cases: &report.cases,
                classes: &classes,
                notes: &notes,
                source: MENU,
                stale: stale.as_deref(),
                unchecked: &unchecked,
                sections: early.map_or(0, |e| e.sections),
            };
            let title = ohl_reports::title_of(&line, "Line");
            let made = danger_trees::report(&inp, &title, &ohl_drawing::today());
            // (Written from the run's own list when they are asked for.)
            let kept = danger_trees::Kept {
                findings: Arc::clone(&findings) as _,
                sites: Arc::clone(&sites),
                names: Arc::clone(&names),
                classes: classes.clone(),
                unchecked: unchecked.clone(),
            };
            let made = made.with_points(kept, &questionable);
            Ok(Made::of(Kind::DangerTrees, &line.crs, made))
        });
    }
}

/// The span a questionable point is near, by its place in the run's list.
fn near(report: &Report, place: u32, line: &Line) -> SpanName {
    (report.questionable_spans.get(place as usize)).map_or_else(Default::default, |(s, k)| {
        SpanName {
            section: s.clone(),
            span: *k,
            structures: line.span_structures(s, *k),
        }
    })
}
