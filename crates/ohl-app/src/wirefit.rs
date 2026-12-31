// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Checks › As-built wires: catenaries fitted to the points of the wire
//! classes (roles `conductor`, `shield_wire`), span by span, compared with
//! the model solved in still air at a chosen temperature; and the
//! conductor temperature at the survey from the model's sag–temperature
//! relation ([`ohl_clearance::wirefit`]). On a background thread.

use eframe::egui;
use ohl_clearance::wirefit::{FitParams, SpanFit, WireCollector};
use ohl_clearance::{Wire, wires_of};

use crate::check_help as help;
use crate::check_ui;
use crate::job::Job;
use crate::model::Model;
use crate::run_on::{Reads, RunOn};
use crate::selection::Selection;

/// What its results are computed from ([`crate::revision`]).
pub(crate) const USES: crate::revision::Uses = crate::revision::Uses::LINE_POINTS;

/// The window's page and section of the manual, opened by its **As-built wires:
/// user guide ↗** (help pages' pattern § 1).
pub const HELP: (&str, &str) = ("user-guide/as-built-wires", "as-built-wires");

/// One span's result.
#[derive(Debug, Clone)]
pub struct Row {
    /// The modelled wire.
    pub wire: Wire,
    /// The fit, or why there is none (`None`: too few points).
    pub fit: Option<Result<SpanFit, String>>,
    /// Temperature at the survey, °C.
    pub temperature: Option<f64>,
}

/// Each section of `line` in its own case when its reference state in use
/// was solved so (decided 2026-11-29: the sections' cases it was solved in,
/// as the reference solve takes them, `ohl_loads::reference::as_shown`);
/// none otherwise, or when a case is not among the model's.
pub(crate) fn own_line_cases(
    model: &Model,
    line: &ohl_line::Line,
) -> Option<ohl_line::solve::LineCases> {
    let state = line.reference_in_use().filter(|s| s.each_section())?;
    let case = |name: &str| {
        model
            .cases
            .iter()
            .find(|c| c.case.name == name)
            .map(|c| ohl_loads::reference::as_shown(&c.case))
    };
    let first = case(state.sections.values().next()?)?;
    let mut cases = ohl_line::solve::LineCases::uniform(ohl_weather::WeatherCase {
        name: ohl_loads::reference::EACH_SECTION_CASE.to_owned(),
        ..first
    });
    for (k, s) in line.sections.iter().enumerate() {
        cases = cases.with_section(k, case(state.sections.get(&s.id)?)?);
    }
    Some(cases)
}

/// A run's answer.
#[derive(Default)]
pub struct Fitted {
    /// The spans, fitted or not.
    pub rows: Vec<Row>,
    /// The sections and spans left out of it, with why.
    pub notes: Vec<String>,
    /// What it says of the reference state of the structures.
    pub reference_note: Option<String>,
    /// What it covers ([`RunOn::notes`]).
    pub covers: Vec<String>,
}

/// What a fit compares the points with.
pub(crate) struct Compared {
    on: RunOn,
    /// The line, its reference state set aside when not asked for.
    pub line: ohl_line::Line,
    /// Each section's own case, where the reference state in use was solved
    /// so ([`own_line_cases`]).
    pub own: Option<ohl_line::solve::LineCases>,
    /// What is said of the reference state.
    pub note: Option<String>,
}

impl Compared {
    /// The structures as deflected in the reference case when current
    /// (`reference`, the switch ticked, the default), else as drawn — said.
    /// On the sections of `scope` (each wire's points are its own).
    pub(crate) fn of(model: &Model, scope: &check_ui::Scope, reference: bool) -> Self {
        let on = RunOn::of(model, scope, Reads::Own);
        let line = compared(on.line(&model.line), reference);
        let mut note = line.reference_note();
        // A reference state of each section's own case in use: each span
        // compared with the model in its own section's case (decided
        // 2026-11-29), the model temperature not used — said.
        let own = own_line_cases(model, &line);
        if let Some(cases) = &own {
            let n = {
                let mut v: Vec<&str> = cases.sections.values().map(|c| c.name.as_str()).collect();
                v.sort_unstable();
                v.dedup();
                v.len()
            };
            note = Some(format!(
                "{}; each span compared with the model in its own section's case ({n} different \
                 case(s)) — the model temperature not used",
                note.unwrap_or_default()
            ));
        }
        Self {
            on,
            line,
            own,
            note,
        }
    }
}

/// The line a fit compares with: `line`, its reference state set aside when
/// the switch is unticked ([`WireFitWindow::reference`]). (With a reference
/// state of each section's own case in use, each section is solved in its own
/// case: [`own_line_cases`].)
fn compared(line: &ohl_line::Line, reference: bool) -> ohl_line::Line {
    if reference {
        line.clone()
    } else {
        line.as_drawn(crate::structure_reference::LIDAR_AS_DRAWN)
            .into_owned()
    }
}

/// `solved` (a result per section of `line`, each in its case of `cases`)
/// with one that is no real wire, or lost some of it, as not solved
/// ([`ohl_loads::implausible`]).
fn real_ones(
    line: &ohl_line::Line,
    library: &ohl_cables::Library,
    cases: &ohl_line::solve::LineCases,
    solved: Vec<Result<ohl_line::solve::SectionShape, ohl_line::LineError>>,
) -> Vec<Result<ohl_line::solve::SectionShape, ohl_line::LineError>> {
    let strung = ohl_loads::implausible::Strung::of(line);
    (line.sections.iter().zip(solved).enumerate())
        .map(|(k, (section, r))| {
            let shape = r?;
            match strung.section(section, library, cases.of(k), &shape) {
                Some(why) => Err(ohl_line::LineError::Invalid(why)),
                None => Ok(shape),
            }
        })
        .collect()
}

/// The shapes of `solved` (a result per section of `line`) of the sections
/// `on` says, and what of them did not solve, in words.
fn compared_with(
    line: &ohl_line::Line,
    solved: Vec<Result<ohl_line::solve::SectionShape, ohl_line::LineError>>,
    on: &dyn Fn(&str) -> bool,
) -> (Vec<ohl_line::solve::SectionShape>, Vec<String>) {
    let (mut shapes, mut notes) = (Vec::new(), Vec::new());
    for (s, r) in line.sections.iter().zip(solved).filter(|x| on(&x.0.id)) {
        match r {
            Ok(shape) => shapes.push(shape),
            Err(e) => notes.push(format!(
                "NOT ALL COMPARED: section {} not solved, its spans are not in the table: {e}",
                s.id
            )),
        }
    }
    (shapes, notes)
}

/// The Wire fit window.
pub struct WireFitWindow {
    /// Shown.
    pub open: bool,
    /// Model temperature, °C.
    pub temperature: f64,
    /// Which points belong to a span.
    pub params: FitParams,
    /// Estimate the temperature at the survey.
    pub estimate: bool,
    /// Compare with the structures as deflected in the line's reference
    /// case when that state is current (default; plan of 2026-11-15,
    /// phase 5b); unticked: as drawn.
    pub reference: bool,
    /// The circuits, routes and sections fitted (decided 2026-10-28), kept
    /// in the project ([`SETTING`]).
    pub scope: check_ui::Scope,
    kept: check_ui::Kept,
    pub(crate) job: Job<Fitted>,
    /// The time of scan per section (decided 2026-12-08): read from the
    /// files the cloud was imported from.
    pub(crate) scan: Job<ScanTimes>,
    /// The answer of `scan` given to the model (its generation).
    scan_given: u64,
    /// The imports noticed when `scan` was asked for ([`Model::imports`]).
    scan_of: u64,
}

/// What is put before a time of scan read before an import: it may be that
/// of other files than the points now.
const OUT_OF_DATE: &str = "out of date (files imported since): ";

/// Marks a section's time of scan, once.
pub(crate) fn scan_out_of_date(words: &mut String) {
    if !words.starts_with(OUT_OF_DATE) {
        words.insert_str(0, OUT_OF_DATE);
    }
}

/// The time of scan per section, in words, and what was not read.
#[derive(Debug, Clone, Default)]
pub struct ScanTimes {
    /// Section id, the time of its scan in words.
    pub sections: Vec<(String, String)>,
    /// Files not found, mixed GPS times, a cloud without source files.
    pub notes: Vec<String>,
}

/// The project setting the window's scope is kept in, per project line.
pub const SETTING: &str = "app.wirefit";

impl Default for WireFitWindow {
    fn default() -> Self {
        Self {
            open: false,
            temperature: 15.0,
            params: FitParams::default(),
            estimate: true,
            reference: true,
            scope: check_ui::Scope::default(),
            kept: check_ui::Kept::default(),
            job: Job::default(),
            scan: Job::default(),
            scan_given: 0,
            scan_of: 0,
        }
    }
}

/// The time span of `t` in words: local date and time of this computer
/// (its UTC offset said) for adjusted standard GPS time; the GPS day of
/// the week and time for GPS week time (no date in the file).
pub fn scan_words(t: &ohl_lidar::scan_time::ScanTime) -> String {
    use ohl_lidar::scan_time::{unix_seconds, week_day_time};
    if t.week {
        const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        let hm = |s: f64| {
            let m = (s / 60.0).floor() as u32;
            format!("{:02}:{:02}", m / 60, m % 60)
        };
        let (d0, s0) = week_day_time(t.first);
        let (d1, s1) = week_day_time(t.last);
        let day = |d: u32| DAYS[d as usize % 7];
        return if d0 == d1 {
            format!(
                "{} {}–{} GPS time of week (no date in the files)",
                day(d0),
                hm(s0),
                hm(s1)
            )
        } else {
            format!(
                "{} {} – {} {} GPS time of week (no date in the files)",
                day(d0),
                hm(s0),
                day(d1),
                hm(s1)
            )
        };
    }
    let local = |t: f64| {
        chrono::DateTime::from_timestamp(unix_seconds(t).floor() as i64, 0)
            .map(|d| d.with_timezone(&chrono::Local))
    };
    match (local(t.first), local(t.last)) {
        (Some(a), Some(b)) => {
            let to = if a.date_naive() == b.date_naive() {
                b.format("%H:%M").to_string()
            } else {
                b.format("%Y-%m-%d %H:%M").to_string()
            };
            format!(
                "{}–{to} local time (UTC{})",
                a.format("%Y-%m-%d %H:%M"),
                a.format("%:z")
            )
        }
        _ => "time stamps out of range".to_owned(),
    }
}

/// The plan rectangles round each span of `section` (its structures'
/// positions, `margin` m round them), for [`ohl_lidar::scan_time`].
fn span_areas(line: &ohl_line::Line, section: &ohl_line::Section, margin: f64) -> Vec<[f64; 4]> {
    let at = |p: &ohl_line::SectionPoint| line.structure(&p.structure).map(|s| s.position);
    section
        .points
        .windows(2)
        .filter_map(|w| {
            let (a, b) = (at(&w[0])?, at(&w[1])?);
            Some([
                a[0].min(b[0]) - margin,
                a[1].min(b[1]) - margin,
                a[0].max(b[0]) + margin,
                a[1].max(b[1]) + margin,
            ])
        })
        .collect()
}

impl WireFitWindow {
    /// The last run's answer, and whether one runs.
    #[cfg(test)]
    pub fn result(&self) -> (Option<&Result<Fitted, String>>, bool) {
        (self.job.result.as_ref(), self.job.running())
    }

    /// Reads the scope from the project when not read yet for the line
    /// worked on, and writes it into it when it changed (project setting
    /// `app.wirefit.<line>`, decided 2026-10-28: the setups kept in the
    /// project).
    pub fn keep(&mut self, model: &mut Model, ctx: &egui::Context) {
        check_ui::keep(
            self,
            |w| &mut w.kept,
            (SETTING, "as-built wires scope"),
            model,
            ctx,
            |w, _| serde_json::to_string(&w.scope).unwrap_or_default(),
            |w, _, text| w.scope = check_ui::from_kept(text),
        );
    }

    /// Gives the model the last time of scan read, once (the Sections
    /// table's *scanned*).
    pub fn take_scan_times(&mut self, model: &mut Model) {
        self.scan.poll();
        if self.scan.generation == self.scan_given {
            return;
        }
        self.scan_given = self.scan.generation;
        if let Some(Ok(r)) = &self.scan.result {
            model.scan_times = r.sections.iter().cloned().collect();
            if self.scan_of != model.imports {
                (model.scan_times.values_mut()).for_each(scan_out_of_date);
            }
        }
    }

    /// Reads the time of scan of each section of the scope (decided
    /// 2026-12-08): the time stamps of the points of the wire classes over
    /// its spans, from the files the cloud was imported from, in the
    /// background.
    pub(crate) fn start_scan(&mut self, model: &Model, ctx: &egui::Context) {
        // (A part of the files while they are imported.)
        let waits = model.points_written.map(|w| w.words());
        if let Some(why) = waits.or_else(|| model.points_not_whole()) {
            self.scan.result = Some(Err(why));
            return;
        }
        self.scan_of = model.imports;
        let Some(spec) = model.cloud.clone() else {
            self.scan.result = Some(Err(crate::cloud_choice::no_cloud(model)));
            return;
        };
        let mut classes: Vec<u8> = ["conductor", "shield_wire"]
            .iter()
            .flat_map(|r| model.scheme.codes_with_role(r))
            .collect();
        classes.sort_unstable();
        classes.dedup();
        if classes.is_empty() {
            self.scan.result = Some(Err(format!(
                "no class of \"{}\" has the role conductor or shield_wire",
                model.scheme.name
            )));
            return;
        }
        let keep = self.scope.keeps_on(model);
        let margin = self.params.lateral + 2.0;
        let mut areas: Vec<[f64; 4]> = Vec::new();
        let mut of: Vec<usize> = Vec::new();
        let mut sections: Vec<String> = Vec::new();
        for s in &model.line.sections {
            if keep.as_ref().is_some_and(|k| !k.contains(&s.id)) {
                continue;
            }
            for a in span_areas(&model.line, s, margin) {
                areas.push(a);
                of.push(sections.len());
            }
            sections.push(s.id.clone());
        }
        let covers = crate::run_on::covers(model, &self.scope);
        let cancel = self.scan.cancel_token();
        self.scan.start(ctx, move || {
            let (file, name) = ohl_lidar::cloud_spec(&spec);
            let store = ohl_pointcloud::Store::open(file).map_err(|e| e.to_string())?;
            let cloud = store.cloud(name).map_err(|e| e.to_string())?;
            let tiles = store.sources(&cloud).map_err(|e| e.to_string())?;
            let mut out = ScanTimes {
                notes: covers,
                ..ScanTimes::default()
            };
            if tiles.is_empty() {
                out.notes.push(
                    "the cloud names no files it was imported from (a COPC file or points \
                     imported otherwise): no time stamps to read"
                        .into(),
                );
            }
            // Exit clause: every file read whole, ~1 min per 10⁸ points;
            // 30 min is far beyond a line's files.
            let budget = ohl_core::budget::Budget::new()
                .time_limit(std::time::Duration::from_secs(1800))
                .cancel_token(cancel.clone());
            let read =
                ohl_lidar::scan_time::scan_times(&tiles, &areas, Some(classes.as_slice()), &budget)
                    .map_err(|e| e.to_string())?;
            for (path, why) in &read.unread {
                out.notes.push(format!(
                    "{} not read ({why}): its points' times are missing",
                    path.display()
                ));
            }
            if read.mixed {
                out.notes.push(
                    "files of both kinds of GPS time (standard and week time): a section's \
                     times mix them"
                        .into(),
                );
            }
            out.notes.push(
                "if the cloud was converted from another coordinate system at import, its files \
                 are in that system and their points do not meet the spans (no time stamps)"
                    .into(),
            );
            for (k, id) in sections.iter().enumerate() {
                let mut t: Option<ohl_lidar::scan_time::ScanTime> = None;
                let mut without = 0;
                for (a, _) in of.iter().enumerate().filter(|(_, s)| **s == k) {
                    without += read.without[a];
                    if let Some(x) = read.areas[a] {
                        let y = t.get_or_insert(x);
                        y.first = y.first.min(x.first);
                        y.last = y.last.max(x.last);
                        y.week |= x.week;
                    }
                }
                let words = match t {
                    Some(t) => scan_words(&t),
                    None if without > 0 => format!(
                        "no time stamps ({without} wire points without: LAS point format 0 or 2)"
                    ),
                    None => "no time stamps (no wire point read over its spans)".to_owned(),
                };
                out.sections.push((id.clone(), words));
            }
            Ok(out)
        });
    }

    pub(crate) fn start(&mut self, model: &Model, ctx: &egui::Context) {
        // (What it says of the withheld points of the wires is known then.)
        if self.job.must_wait(model) {
            return;
        }
        let Some(spec) = model.cloud.clone() else {
            self.job.result = Some(Err(crate::cloud_choice::no_cloud(model)));
            return;
        };
        let mut classes: Vec<u8> = ["conductor", "shield_wire"]
            .iter()
            .flat_map(|r| model.scheme.codes_with_role(r))
            .collect();
        classes.sort_unstable();
        classes.dedup();
        if classes.is_empty() {
            self.job.result = Some(Err(format!(
                "no class of \"{}\" has the role conductor or shield_wire",
                model.scheme.name
            )));
            return;
        }
        // (What it runs on worked out with the job, off the window's thread.)
        let copy = model.shared_copy();
        let (scope, reference) = (self.scope.clone(), self.reference);
        let library = model.library.clone();
        let params = self.params.clone();
        let (t, estimate) = (self.temperature, self.estimate);
        let cancel = self.job.cancel_token();
        let asked = self.asked();
        self.job.start_at(ctx, model.revision(), asked, move || {
            let Compared {
                on,
                line,
                own,
                note,
            } = Compared::of(&copy, &scope, reference);
            drop(copy);
            let case = ohl_weather::WeatherCase::still(
                "model",
                ohl_core::units::Temperature::from_celsius(t),
            );
            let solved = match &own {
                Some(cases) => ohl_line::solve::solve_line_cases(
                    &line,
                    &library,
                    cases,
                    &ohl_loads::default_budget().cancel_token(cancel.clone()),
                ),
                None => ohl_line::solve::solve_line(&line, &library, &case),
            };
            let cases = own.unwrap_or_else(|| ohl_line::solve::LineCases::uniform(case));
            let solved = real_ones(&line, &library, &cases, solved);
            let (shapes, mut notes) = compared_with(&line, solved, &|id| on.checks(id));
            let mut c = WireCollector::new(wires_of(&line, &shapes, &[]), &classes, params.clone());
            let (file, name) = ohl_lidar::cloud_spec(&spec);
            let source = ohl_pointcloud::CloudSource::open_whole(file, name)?;
            notes.extend(ohl_pointcloud::PointSource::missing(&source));
            let corridor = ohl_lidar::Corridor::along_spans(&on.along(&line), params.lateral + 2.0);
            // Exit clause: ~1 s per 10⁷ points decoded; 10 min is far beyond.
            let budget = ohl_core::budget::Budget::new()
                .time_limit(std::time::Duration::from_secs(600))
                .cancel_token(cancel.clone());
            ohl_pointcloud::PointSource::visit(
                &source,
                Some(&corridor),
                Some(&classes),
                &budget,
                &mut |x, y, z, k| c.visit(x, y, z, k),
            )?;
            let fits = c.fit(
                &ohl_core::budget::Budget::new()
                    .max_iterations(500)
                    .cancel_token(cancel.clone()),
            );
            let mut rows = Vec::new();
            let wires = ohl_construction::pick::wires_of(&line);
            for (w, fit) in c.wires().iter().zip(fits) {
                let mut temperature = None;
                if estimate
                    && let Some(Ok(f)) = &fit
                    && let Some(section) = line.sections.iter().find(|s| s.id == w.section)
                    && let Some(id) = wires.get(section.id.as_str())
                    && let Some(cable) = library.get(id)
                {
                    // Exit clause: about 6 section solves are usual.
                    let budget = ohl_core::budget::Budget::new()
                        .max_iterations(60)
                        .cancel_token(cancel.clone());
                    temperature = ohl_clearance::wirefit::estimate_temperature(
                        &line,
                        section,
                        cable,
                        w.span,
                        f.sag,
                        (-30.0, 120.0),
                        &budget,
                    )
                    .unwrap_or_else(|e| {
                        notes.push(format!(
                            "section {} span {}: no temperature at the survey: {e}",
                            w.section,
                            w.span + 1
                        ));
                        None
                    });
                }
                rows.push(Row {
                    wire: w.clone(),
                    fit,
                    temperature,
                });
            }
            Ok(Fitted {
                rows,
                notes,
                reference_note: note,
                covers: on.notes(),
            })
        });
    }

    /// What a run is asked, besides the model
    /// ([`crate::revision::Asked`]).
    fn asked(&self) -> crate::revision::Asked {
        crate::revision::Asked::nothing()
            .the("the scope", &self.scope)
            .the("the model temperature", &self.temperature)
            .the("which points belong to a span", &self.params)
            .the("the estimate of the temperature", &self.estimate)
            .the("the reference state asked", &self.reference)
    }

    /// What the last fit was computed from that changed since, in words
    /// (`None`: nothing, or no fit): the line, the LiDAR points
    /// ([`crate::revision`]).
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        self.job.out_of_date(model, USES, || self.asked())
    }

    /// The window; returns a span to go to.
    pub fn ui(&mut self, ctx: &egui::Context, model: &Model) -> Option<Selection> {
        self.job.poll();
        // Closed: nothing made of the line (as the galloping window).
        if !self.open {
            return None;
        }
        let mut go = None;
        let mut again = false;
        let stale = self.out_of_date(model);
        let mut open = self.open;
        let why = model
            .cloud
            .is_none()
            .then(|| crate::cloud_choice::no_cloud(model))
            .or_else(|| self.scope.why_not_on(model));
        let scope_words = check_ui::run_words(ctx, WINDOW, model, &self.scope, true, true);
        // About six section solves a span, each read against the cloud.
        let (sections, spans) = self.scope.counts_on(model);
        let plan = check_ui::Plan::new(
            format!(
                "{} ({}) fitted to the point cloud",
                check_ui::count(sections, "section"),
                check_ui::count(spans, "span")
            ),
            spans,
        );
        let findings = match &self.job.result {
            Some(Ok(r)) => {
                let fitted = r.rows.iter().filter(|r| matches!(r.fit, Some(Ok(_))));
                Some(fitted.count())
            }
            _ => None,
        };
        help::window(
            ctx,
            crate::dockable::Panel::AsBuiltWires,
            "As-built wires",
            [860.0, 760.0],
            &mut open,
            |ui| {
                if let Some(what) = &stale {
                    again = crate::revision::banner(ui, what, !self.job.running());
                }
                // Two tabs (decided 2026-10-27): the setup scrolls, the
                // results fill theirs; Run in the footer, always visible.
                let tab = check_ui::tabs(
                    ui,
                    WINDOW,
                    findings,
                    self.job.generation,
                    why.is_some() && !self.job.running(),
                );
                match tab {
                    check_ui::Tab::Setup => help::body(ui, WINDOW, |ui| {
                        crate::help::guide_button(ui, "As-built wires", HELP);
                        check_ui::section(ui, 1, "What it checks", None);
                        help::explain(
                            ui,
                            "Catenaries fitted to the LiDAR points of the wire classes, span by \
                             span, against the model in still air.",
                            "The conductor temperature at the survey from the model's sags; \
                             the difference of the sag and of the mid-span height between the \
                             fitted wire and the model.",
                        );
                        check_ui::how_computed(
                            ui,
                            "wirefit-window",
                            "Per span, a catenary fitted to the points of the wire classes near it (least squares, outliers dropped); the model searched for the temperature at which it hangs the same.",
                            help::wire_fit,
                        );
                        ui.separator();
                        check_ui::section(ui, 2, "Scope", None);
                        check_ui::ScopePicker::new(WINDOW, &model.line)
                            .route_of(model, check_ui::Others::Ticked)
                            .wires(&mut self.scope, true)
                            .ui(ui);
                        ui.separator();
                        // The modelling settings, folded (check pages'
                        // guidelines), a labelled row each.
                        check_ui::model_section(ui, WINDOW, 3, |ui| self.settings_ui(ui));
                        ui.separator();
                        // The time of scan (decided 2026-12-08).
                        check_ui::section(ui, 4, "Time of scan", None);
                        self.scan_ui(ui, model, ctx);
                    }),
                    check_ui::Tab::Results => check_ui::results_area(ui, WINDOW, |ui| {
                        let Some(Fitted {
                            rows,
                            notes,
                            reference_note,
                            covers,
                        }) = check_ui::found(ui, &self.job.result)
                        else {
                            return;
                        };
                        check_ui::notes_in_sight(ui, "wirefit-covers", covers);
                        let warning = crate::check_help::Tone::Warning;
                        crate::check_help::told(ui, "wirefit-notes", 160.0, notes, warning);
                        if let Some(n) = reference_note {
                            ui.label(egui::RichText::new(n).small());
                        }
                        // Withheld points of the wire classes (O41): said.
                        let wire: Vec<u8> = ["conductor", "shield_wire"]
                            .iter()
                            .flat_map(|r| model.scheme.codes_with_role(r))
                            .collect();
                        let withheld = match &model.counts_wait {
                            Some(w) => Some(format!(
                                "how many points are withheld is not known: {}",
                                w.words()
                            )),
                            None => crate::lidar_edit::withheld_note(&model.withheld_counts, |c| {
                                wire.contains(&c)
                            }),
                        };
                        if let Some(n) = withheld {
                            ui.label(egui::RichText::new(n).small());
                        }
                        let fitted = rows.iter().filter(|r| matches!(r.fit, Some(Ok(_)))).count();
                        let temps: Vec<f64> = rows.iter().filter_map(|r| r.temperature).collect();
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!(
                                "fitted {fitted} of {} spans{}",
                                rows.len(),
                                if temps.is_empty() {
                                    String::new()
                                } else {
                                    format!(
                                        "; survey temperature: mean {:.1} °C",
                                        temps.iter().sum::<f64>() / temps.len() as f64
                                    )
                                }
                            ));
                        });
                        use check_ui::{Cell, Col};
                        let table: Vec<check_ui::Row> = rows
                            .iter()
                            .map(|r| {
                                let span = Cell::span(&r.wire.section, r.wire.span);
                                let cells = match &r.fit {
                                    None => vec![span, Cell::text("too few points")],
                                    Some(Err(e)) => vec![span, Cell::text(e).bad(true)],
                                    Some(Ok(f)) => vec![
                                        span,
                                        Cell::sorted(f.fit.points.to_string(), f.fit.points as f64),
                                        Cell::num(Some(f.fit.rms), 3),
                                        Cell::num(Some(f.sag), 3),
                                        Cell::num(Some(f.model_sag), 3),
                                        Cell::num(Some(f.sag - f.model_sag), 3),
                                        Cell::num(Some(f.mid_difference), 3),
                                        Cell::num(r.temperature, 1),
                                    ],
                                };
                                check_ui::Row::new(cells, false).export(
                                    model.line.span_structures(&r.wire.section, r.wire.span),
                                )
                            })
                            .collect();
                        if let Some(k) = check_ui::ResultTable::new(
                            "wirefit-rows",
                            vec![
                                Col::text("Span"),
                                Col::num("Points"),
                                Col::num("rms [m]"),
                                Col::num("Sag [m]"),
                                Col::num("Model sag [m]"),
                                Col::num("Δsag [m]"),
                                Col::num("Δmid [m]"),
                                Col::num("Temperature [°C]"),
                            ],
                        )
                        .rows(table)
                        .no_filter()
                        .span_structures(0)
                        .csv("as-built-table.csv")
                        .ui(ui)
                        {
                            let r = &rows[k];
                            go = Some(Selection::Span {
                                section: r.wire.section.clone(),
                                span: r.wire.span,
                            });
                        }
                    }),
                }
                help::footer(ui, WINDOW, |ui| {
                    again |= check_ui::job_footer(
                        ui,
                        &mut self.job,
                        why.clone(),
                        "Read the wire points and fit a catenary in every span",
                        Some(scope_words),
                        Some(plan),
                        |_| {},
                    );
                });
            },
        );
        self.open = open;
        if again && why.is_none() {
            self.start(model, ctx);
        }
        go
    }
}

/// The id of the window's body, tabs and footer.
const WINDOW: &str = "wirefit-window";

impl WireFitWindow {
    /// *4 Time of scan*: a button reading it, then a line per section
    /// (also in the Sections table's *scanned*).
    fn scan_ui(&mut self, ui: &mut egui::Ui, model: &Model, ctx: &egui::Context) {
        self.scan.poll();
        help::explain(
            ui,
            "When each section's wires were scanned: the first and last time stamp of the \
             points of the wire classes over its spans.",
            "Read from the LAS/LAZ files the cloud was imported from (the point store keeps no \
             time stamps), where they still are: each file read whole (about 1 min per 10⁸ \
             points). Adjusted standard GPS time is shown as a date and time in this \
             computer's local time, the leap seconds taken off; GPS week time as a day of the \
             week and a time (the files hold no date). No weather case is made: type the \
             section's display °C for the scan's condition (Sections table).",
        );
        ui.horizontal(|ui| {
            let running = self.scan.running();
            if ui
                .add_enabled(
                    !running && model.cloud.is_some(),
                    egui::Button::new("Read the time of scan"),
                )
                .on_hover_text(
                    "Reads the time stamps of the wire points over each section's spans of the \
                     scope, in the background",
                )
                .clicked()
            {
                self.start_scan(model, ctx);
            }
            if running {
                ui.spinner();
                ui.label("reading the files…");
            }
        });
        match &self.scan.result {
            None => {}
            Some(Err(e)) => {
                crate::menu::error_label(ui, e);
            }
            Some(Ok(r)) => {
                if self.scan_of != model.imports {
                    crate::menu::message(
                        ui,
                        "Out of date: files were imported since these times were read. A \
                         section's points may be of another day than said here: read the time \
                         of scan again.",
                        Some(ui.visuals().warn_fg_color),
                    );
                }
                egui::Grid::new("wirefit-scan-times")
                    .num_columns(2)
                    .show(ui, |ui| {
                        for (id, words) in &r.sections {
                            ui.label(id);
                            ui.label(words);
                            ui.end_row();
                        }
                    });
                for n in &r.notes {
                    ui.label(egui::RichText::new(n).small().weak());
                }
            }
        }
    }

    /// *3 Model*: the model's temperature, which points belong to a wire,
    /// the temperature at the survey — a labelled row each, what it
    /// changes under it.
    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("wirefit-settings")
            .num_columns(2)
            .spacing(help::GRID_SPACING)
            .show(ui, |ui| {
                ui.label("Model temperature");
                crate::style::field(
                    ui,
                    egui::DragValue::new(&mut self.temperature)
                        .speed(0.5)
                        .suffix(" °C"),
                );
                ui.end_row();
                ui.label("Points across");
                crate::style::field(
                    ui,
                    egui::DragValue::new(&mut self.params.lateral)
                        .speed(0.05)
                        .range(0.05..=10.0)
                        .suffix(" m"),
                );
                ui.end_row();
                ui.label("Points up or down");
                crate::style::field(
                    ui,
                    egui::DragValue::new(&mut self.params.vertical)
                        .speed(0.1)
                        .range(0.1..=30.0)
                        .suffix(" m"),
                );
                ui.end_row();
                ui.label("Survey temperature");
                ui.checkbox(&mut self.estimate, "estimate it");
                ui.end_row();
                ui.label("Structures");
                ui.checkbox(
                    &mut self.reference,
                    "as deflected in the reference case (when current)",
                );
                ui.end_row();
            });
        help::explain(
            ui,
            "Structures: the model compared with the structures as deflected in the line's \
             reference case (Project › Criteria › Calculation options), else as drawn.",
            "Ticked (the default): while the line's reference state is current, the model's \
             attachment points are those of the structures solved in the reference case — the \
             survey day's weather makes the model match the scan; unticked, or no current \
             reference state: the structures as drawn. The results say which. With the \
             reference of each section's own case in use, each span is compared with the model \
             in its own section's case (its display case when solved: the survey's weather \
             there), not in still air at the model temperature. Time: none — the same solves.",
        );
        help::explain(
            ui,
            "Model temperature: the model is solved in still air at it, for the sags and \
             heights compared.",
            "The fitted wires are compared with the model solved in still air at this conductor \
             temperature: the difference of the sag and of the mid-span height. It does not \
             change the fit itself.",
        );
        help::explain(
            ui,
            "Points across, up or down: how far from the modelled wire a LiDAR point of the wire \
             classes may lie to be fitted to it.",
            "Across: the largest distance in plan from the span's vertical plane; up or down: the \
             largest height difference from the modelled wire. Larger takes in points of a \
             neighbouring wire or of vegetation; smaller leaves out a wire that hangs far from \
             the model.",
        );
        help::explain(
            ui,
            "Survey temperature: the conductor temperature at the survey, from the model's sag \
             at each temperature.",
            "Per span fitted, the temperature at which the model's sag equals the fitted sag \
             (searched from -30 to 120 °C, about six section solves a span): longer runs when \
             ticked.",
        );
    }
}

#[cfg(test)]
mod scan_tests {
    use super::*;
    use ohl_lidar::scan_time::ScanTime;

    /// The time of scan in words (decided 2026-12-08): GPS week time as a
    /// day and time without a date; standard GPS time as a local date and
    /// time with its UTC offset said.
    #[test]
    fn the_time_of_scan_in_words() {
        // Tuesday 10:41 to 11:05 of a GPS week.
        let day = 86_400.0;
        let week = ScanTime {
            first: 2.0 * day + 10.0 * 3600.0 + 41.0 * 60.0,
            last: 2.0 * day + 11.0 * 3600.0 + 5.0 * 60.0,
            points: 10,
            week: true,
        };
        assert_eq!(
            scan_words(&week),
            "Tue 10:41–11:05 GPS time of week (no date in the files)"
        );
        // Adjusted standard GPS time of 2026-05-12 10:41 UTC.
        let unix = 1_778_582_460.0;
        let t = unix - 315_964_800.0 - 1e9 + 18.0;
        let standard = ScanTime {
            first: t,
            last: t + 1440.0,
            points: 10,
            week: false,
        };
        let words = scan_words(&standard);
        assert!(words.contains("local time (UTC"), "{words}");
        assert!(words.starts_with("2026-05-1"), "{words}");
    }

    /// Each span's rectangle holds its two structures with the margin.
    #[test]
    fn span_areas_hold_the_structures() {
        let line = crate::tests::synthetic().line;
        let section = &line.sections[0];
        let areas = span_areas(&line, section, 5.0);
        assert_eq!(areas.len(), section.points.len() - 1);
        for (w, a) in section.points.windows(2).zip(&areas) {
            for p in w {
                let q = line.structure(&p.structure).unwrap().position;
                assert!(q[0] >= a[0] + 5.0 - 1e-9 && q[0] <= a[2] - 5.0 + 1e-9);
                assert!(q[1] >= a[1] + 5.0 - 1e-9 && q[1] <= a[3] - 5.0 + 1e-9);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A section not solved is not compared, and said; one not asked for is
    /// neither.
    #[test]
    fn a_section_not_solved_is_said() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let file = root.join("examples/synthetic-line/synthetic-line.ohl.json");
        let line = ohl_line::Line::load(&file).unwrap();
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let case = ohl_weather::WeatherCase::still(
            "model",
            ohl_core::units::Temperature::from_celsius(10.0),
        );
        let solved = || {
            let mut r = ohl_line::solve::solve_line(&line, &library, &case);
            r[0] = Err(ohl_line::LineError::Invalid("no balance".into()));
            r
        };
        let first = line.sections[0].id.clone();
        let (shapes, notes) = compared_with(&line, solved(), &|_| true);
        assert_eq!(shapes.len(), line.sections.len() - 1);
        assert_eq!(notes.len(), 1);
        assert!(
            notes[0].contains(&first) && notes[0].contains("no balance"),
            "{notes:?}"
        );
        let (_, notes) = compared_with(&line, solved(), &|id| id != first);
        assert!(notes.is_empty());
        // One that lost some of its wire (2026-12-30: compared with the
        // points), in one case and in its own.
        let mut slack = line.clone();
        slack.sections[0].stringing = ohl_line::Stringing::tension(2000.0, 15.0);
        let one = ohl_line::solve::LineCases::uniform(case.clone());
        for cases in [one.clone(), one.with_section(0, case.clone())] {
            let budget = ohl_loads::default_budget();
            let solved = ohl_line::solve::solve_line_cases(&slack, &library, &cases, &budget);
            let solved = real_ones(&slack, &library, &cases, solved);
            let (shapes, notes) = compared_with(&slack, solved, &|_| true);
            assert_eq!(shapes.len(), line.sections.len() - 1);
            assert!(notes[0].contains(" of wire are missing in it"), "{notes:?}");
        }
    }
}
