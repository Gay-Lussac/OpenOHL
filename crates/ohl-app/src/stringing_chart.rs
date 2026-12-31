// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Project › Sections › Stringing chart… (roadmap O30.1): the stringing
//! chart of chosen sections over a range of temperatures
//! ([`ohl_construction::chart`]) — per span the sag, the horizontal
//! tension, the catenary constant and two return-wave times, each
//! section's ruling span — in the states asked (initial in the blocks as
//! the section window's Sagging panel; initial and final as the line is
//! solved). Built as the check windows (Setup and Results, Run in the
//! footer with what it computes and about how long, a progress bar while
//! it runs); CSV and a printable HTML page. The line is not changed.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use eframe::egui;
use ohl_construction::chart::{Chart, ChartOptions, ChartState, Run, chart, temperatures};

use crate::check_help as help;
use crate::check_ui::{self, Cell, Col};
use crate::job::Job;
use crate::model::Model;
use crate::run_on::{Reads, RunOn};

/// What its results are computed from ([`crate::revision`]).
pub(crate) const USES: crate::revision::Uses = crate::revision::Uses::LINE;

/// Its page of the user guide.
pub const GUIDE: &str = "user-guide/stringing-charts";

/// The sections of [`GUIDE`] its **user guide ↗** buttons open (each a
/// heading of the page: tested).
pub mod anchors {
    /// *1 What it gives*.
    pub const WHAT: &str = "1-what-it-gives";
    /// *2 Sections*.
    pub const SECTIONS: &str = "2-sections";
    /// *3 Temperatures and states*.
    pub const STATES: &str = "3-temperatures-and-states";
    /// The Results tab.
    pub const RESULTS: &str = "the-chart";
}

/// The window's id (its tabs, its lists).
const WINDOW: &str = "stringing-chart";

/// About how long one section takes at one temperature on one thread, s:
/// in the blocks, and in a state as solved (measured on the synthetic
/// country, 12 000 pylons, 2026-12-12: 1.5 ms and 33 ms,
/// docs/development/performance.md, rounded up): the estimate before the
/// first run (on a smaller line it is less).
pub const SECONDS_PER_SOLVE: [f64; 2] = [0.002, 0.035];

/// *1 What it gives*' (?).
const WHAT_HELP: (&str, &str) = (
    "For each section chosen, at each temperature: per span the sag, the horizontal tension, \
     the catenary constant and the return times of two numbers of waves; its ruling span.",
    "What the stringing crew sags the wire to, over the temperatures the wire may have on the \
     day. Bare wire, still air, per wire of a bundle. Sag: the largest vertical distance below \
     the chord between the clamps. C = H / w, w the bare wire's weight per metre as strung. \
     Return waves: a pulse struck at one clamp seen back n times, t = 2n ∫ ds / c along the \
     wire (about 2n √(8 D / g) on a taut level span). Ruling span: √(Σ S³ / Σ S) of the spans \
     between the clamps as they hang at stringing. The numbers are the solve's as they are: \
     in the blocks the section window's Sagging panel's at each temperature, the other \
     states the line's solve in still air at each temperature.",
);

/// *2 Sections*' (?).
const SECTIONS_HELP: (&str, &str) = (
    "The sections of the chart: by circuit, route, alignment or one by one, and if given only \
     those strung over a range of structures.",
    "Circuits, routes and alignments, sections: as in the checks (none ticked: the whole \
     line). Structures from … to …: only the sections with a span between two structures of \
     the run from the first to the second, along an alignment holding both (either order). \
     The time goes with the sections: about the same for each.",
);

/// *3 Temperatures and states*' (?).
const STATES_HELP: (&str, &str) = (
    "The temperatures (from, to, every), the states the wire is taken in, and the two numbers \
     of waves timed.",
    "Initial, in the blocks: the wire as the crew sags it before clipping in — the section \
     window's Sagging panel at each temperature (over frictionless sheaves, or one horizontal \
     tension, as Criteria › Calculation options say). Initial, as solved; Final after creep; \
     Final after load: the section as the line is solved (its method, in the blocks or \
     clipped in as it is), its condition set to the state; the final states need their \
     weather cases (Criteria › Creep-Stretch). Each state and temperature is one solve of \
     each section: the time goes with sections × temperatures × states.",
);

/// Which table of the results is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    /// One row per section.
    #[default]
    Sections,
    /// The chart of the section shown.
    Chart,
}

/// A run's answer.
pub(crate) struct Charted {
    pub chart: Chart,
    /// What it covers ([`RunOn::notes`]).
    pub covers: Vec<String>,
}

/// The Stringing chart window.
pub struct StringingChartWindow {
    /// Shown.
    pub open: bool,
    /// The circuits, routes and sections.
    pub scope: check_ui::Scope,
    /// Structures from … to … (both empty: no range).
    pub range: [String; 2],
    /// Temperatures: from, to, every, °C.
    pub temperatures: [f64; 3],
    /// The states, as [`ChartState::ALL`].
    pub states: [bool; 4],
    /// The two numbers of waves.
    pub waves: [u32; 2],
    pub(crate) job: Job<Charted>,
    /// Sections done in the run under way.
    done: Arc<AtomicUsize>,
    /// Sections in the run under way.
    total: usize,
    tab: Tab,
    /// The section shown in the Chart tab (index in the chart's).
    shown: usize,
    rows: check_ui::CachedRows<(u64, Tab, usize)>,
    /// What a guide button or a file did.
    status: Option<(String, bool)>,
}

impl Default for StringingChartWindow {
    fn default() -> Self {
        Self {
            open: false,
            scope: check_ui::Scope::default(),
            range: Default::default(),
            temperatures: [-20.0, 80.0, 5.0],
            states: [true, false, false, false],
            waves: [3, 5],
            job: Job::default(),
            done: Arc::default(),
            total: 0,
            tab: Tab::default(),
            shown: 0,
            rows: Default::default(),
            status: None,
        }
    }
}

impl StringingChartWindow {
    /// The options as set (or why they cannot be run).
    pub fn options(&self) -> Result<ChartOptions, String> {
        let [from, to, step] = self.temperatures;
        let states: Vec<ChartState> = ChartState::ALL
            .into_iter()
            .zip(self.states)
            .filter(|(_, on)| *on)
            .map(|(s, _)| s)
            .collect();
        if states.is_empty() {
            return Err("tick a state (3 Temperatures and states)".into());
        }
        Ok(ChartOptions {
            temperatures: temperatures(from, to, step)?,
            states,
            waves: self.waves.map(|n| n.max(1)),
        })
    }

    /// The sections taken, in the line's order (or why none).
    pub fn sections(&self, model: &Model) -> Result<Vec<String>, String> {
        let line = &model.line;
        let ids = self.scope.sections_on(model);
        let range = match (self.range[0].trim(), self.range[1].trim()) {
            ("", "") => None,
            (a, b) if !a.is_empty() && !b.is_empty() => Some(
                ohl_construction::pick::sections_between(line, a, b)
                    .map_err(|e| format!("structures: {e}"))?,
            ),
            _ => return Err("give both structures of the range, or neither".into()),
        };
        let out: Vec<String> = line
            .sections
            .iter()
            .filter(|s| ids.contains(&s.id))
            .filter(|s| range.as_ref().is_none_or(|r| r.contains(&s.id)))
            .map(|s| s.id.clone())
            .collect();
        if out.is_empty() {
            return Err("no section taken (2 Sections)".into());
        }
        Ok(out)
    }

    /// Opens the window.
    pub fn show(&mut self) {
        self.open = true;
    }

    /// What a run is asked, besides the model
    /// ([`crate::revision::Asked`]).
    /// The tab and the section shown are no part of it.
    fn asked(&self) -> crate::revision::Asked {
        crate::revision::Asked::nothing()
            .the(
                "the sections",
                &(&self.scope, self.range.each_ref().map(|r| r.trim())),
            )
            .the("the temperatures", &self.temperatures)
            .the("the states and waves", &(self.states, self.waves))
    }

    /// What changed since the result shown was computed, in words.
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        self.job.out_of_date(model, USES, || self.asked())
    }

    /// Runs the chart of the model as it is now, in the background.
    pub fn start(&mut self, model: &Model, ctx: &egui::Context) {
        let (Ok(options), Ok(ids)) = (self.options(), self.sections(model)) else {
            return;
        };
        // (What it runs on worked out with the job, off the window's thread.)
        let copy = model.shared_copy();
        let scope = self.scope.clone();
        let library = model.library.clone();
        let done = Arc::new(AtomicUsize::new(0));
        self.done = done.clone();
        self.total = ids.len();
        self.job.run_units = ids.len() * options.solves_per_section();
        let token = self.job.cancel_token();
        let asked = self.asked();
        self.job.start_at(ctx, model.revision(), asked, move || {
            let on = RunOn::of(&copy, &scope, Reads::Own);
            let line = on.line(&copy.line).clone();
            drop(copy);
            let progress = |n: usize| done.store(n, Ordering::Relaxed);
            let c = chart(
                &line,
                &library,
                &ids,
                &options,
                &Run {
                    threads: ohl_construction::default_threads(),
                    cancel: Some(token),
                    progress: &progress,
                },
            );
            Ok(Charted {
                chart: c,
                covers: on.notes(),
            })
        });
    }

    /// The footer's words before Run: what a run computes and about how
    /// long (from the last run, else from the measured time per solve).
    fn plan_words(&self, sections: usize, options: &ChartOptions) -> String {
        let units = sections * options.solves_per_section();
        let what = format!(
            "{} × {} × {}",
            check_ui::count(sections, "section"),
            check_ui::count(options.temperatures.len(), "temperature"),
            check_ui::count(options.states.len(), "state")
        );
        let plan = check_ui::Plan::new(what.clone(), units);
        if self.job.estimate(units).is_some() {
            return plan.words(&self.job);
        }
        let threads = ohl_construction::default_threads() as f64;
        let per_section: f64 = options
            .states
            .iter()
            .map(|s| match s {
                ChartState::Blocks => SECONDS_PER_SOLVE[0],
                _ => SECONDS_PER_SOLVE[1],
            })
            .sum::<f64>()
            * options.temperatures.len() as f64;
        format!(
            "{what} — {} (estimated)",
            check_ui::plan_duration(sections as f64 * per_section / threads)
        )
    }

    /// The window, when open.
    pub fn ui(&mut self, ctx: &egui::Context, model: &Model) {
        if !self.open {
            return;
        }
        self.job.poll();
        let mut open = true;
        let mut run = false;
        let options = self.options();
        let sections = self.sections(model);
        let why = match (&options, &sections) {
            (Err(e), _) | (_, Err(e)) => Some(e.clone()),
            _ => None,
        };
        let stale = self.out_of_date(model);
        let mut guide: Option<&'static str> = None;
        help::window(
            ctx,
            crate::dockable::Panel::StringingChart,
            crate::dockable::Panel::StringingChart.name(),
            [980.0, 720.0],
            &mut open,
            |ui| {
                if let Some(what) = &stale {
                    run |= crate::revision::banner(ui, what, !self.job.running());
                }
                let made = match &self.job.result {
                    Some(Ok(c)) => Some(c.chart.sections.len()),
                    _ => None,
                };
                let tab = check_ui::tabs(
                    ui,
                    WINDOW,
                    made,
                    self.job.generation,
                    why.is_some() && !self.job.running(),
                );
                match tab {
                    check_ui::Tab::Setup => help::body(ui, WINDOW, |ui| {
                        guide = guide.or(check_ui::section_help(
                            ui,
                            1,
                            "What it gives",
                            Some(anchors::WHAT),
                            Some(WHAT_HELP),
                        ));
                        ui.separator();
                        guide = guide.or(check_ui::section_help(
                            ui,
                            2,
                            "Sections",
                            Some(anchors::SECTIONS),
                            Some(SECTIONS_HELP),
                        ));
                        check_ui::ScopePicker::new(WINDOW, &model.line)
                            .route_of(model, check_ui::Others::Ticked)
                            .wires(&mut self.scope, true)
                            .ui(ui);
                        ui.horizontal(|ui| {
                            ohl_ui::tool_window::label(
                                ui,
                                "Structures from",
                                "Only the sections strung over the structures from this one to \
                                 the next one given, along an alignment holding both (both \
                                 empty: no range)",
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut self.range[0])
                                    .hint_text("structure id")
                                    .desired_width(110.0),
                            );
                            ui.label("to");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.range[1])
                                    .hint_text("structure id")
                                    .desired_width(110.0),
                            );
                        });
                        match &sections {
                            Ok(ids) => {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} taken",
                                        check_ui::count(ids.len(), "section")
                                    ))
                                    .small()
                                    .weak(),
                                );
                            }
                            Err(e) => {
                                ui.colored_label(
                                    ui.visuals().warn_fg_color,
                                    egui::RichText::new(e).small(),
                                );
                            }
                        }
                        ui.separator();
                        guide = guide.or(check_ui::section_help(
                            ui,
                            3,
                            "Temperatures and states",
                            Some(anchors::STATES),
                            Some(STATES_HELP),
                        ));
                        self.states_ui(ui);
                    }),
                    check_ui::Tab::Results => check_ui::results_area(ui, WINDOW, |ui| {
                        guide = guide.or(help::heading(ui, "The chart", anchors::RESULTS));
                        self.results_ui(ui);
                    }),
                }
                if let Some((s, bad)) = &self.status {
                    let color = if *bad {
                        ui.visuals().error_fg_color
                    } else {
                        ui.visuals().weak_text_color()
                    };
                    ui.colored_label(color, egui::RichText::new(s).small());
                }
                help::footer(ui, WINDOW, |ui| {
                    let running = self.job.elapsed().map(|t| {
                        check_ui::Progress::of(t, self.done.load(Ordering::Relaxed), self.total)
                    });
                    let info = match (&options, &sections) {
                        (Ok(o), Ok(ids)) => Some(self.plan_words(ids.len(), o)),
                        _ => None,
                    };
                    let f = check_ui::RunFooter {
                        running,
                        why_not: why.clone(),
                        hover: "Make the chart of the sections taken, from the line as it is now \
                                (sections side by side on half the computer's threads)",
                        scope: check_ui::others_beside_run(
                            ui.ctx(),
                            WINDOW,
                            model,
                            &self.scope,
                            true,
                        ),
                        info,
                        stop: None,
                    };
                    match check_ui::run_footer(ui, f, |_| {}) {
                        check_ui::Action::Run => run = true,
                        check_ui::Action::Stop => self.job.stop(),
                        check_ui::Action::None => {}
                    }
                });
            },
        );
        if let Some(anchor) = guide {
            self.status = match crate::help::open_section(GUIDE, anchor) {
                Ok(_) => None,
                Err(e) => Some((format!("The user guide did not open: {e}"), true)),
            };
        }
        if run && why.is_none() {
            self.start(model, ctx);
        }
        self.open = open;
    }

    /// *3 Temperatures and states*: from, to, every; the states; the
    /// waves.
    fn states_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ohl_ui::tool_window::label(
                ui,
                "Temperatures (°C) from",
                "The wire's temperatures of the chart: from, to and every (both ends included; \
                 the last step shorter when it does not divide the range); at most 401",
            );
            let [from, to, step] = &mut self.temperatures;
            ui.add(egui::DragValue::new(from).speed(1.0).suffix(" °C"));
            ui.label("to");
            ui.add(egui::DragValue::new(to).speed(1.0).suffix(" °C"));
            ui.label("every");
            ui.add(
                egui::DragValue::new(step)
                    .speed(0.5)
                    .range(0.1..=200.0)
                    .suffix(" °C"),
            );
        });
        ui.horizontal_wrapped(|ui| {
            ohl_ui::tool_window::label(
                ui,
                "States",
                "Each ticked state is a part of the chart; every column says which",
            );
            for (k, s) in ChartState::ALL.into_iter().enumerate() {
                ui.checkbox(&mut self.states[k], s.name())
                    .on_hover_text(s.words());
            }
        });
        ui.horizontal(|ui| {
            ohl_ui::tool_window::label(
                ui,
                "Return waves",
                "The two numbers of waves timed by the stopwatch (a column each)",
            );
            for w in &mut self.waves {
                ui.add(egui::DragValue::new(w).range(1..=20).suffix(" waves"));
            }
        });
    }

    /// The Results tab: what was made, what is not on the safe side, the
    /// sections or one section's chart, the exports.
    fn results_ui(&mut self, ui: &mut egui::Ui) {
        let Charted { chart: c, covers } = match &self.job.result {
            None => {
                ui.label(egui::RichText::new("No chart yet: Run at the bottom.").weak());
                return;
            }
            Some(Err(e)) => {
                crate::menu::error_label(ui, e);
                return;
            }
            Some(Ok(c)) => c,
        };
        let failures = c.failures();
        let t = &c.options.temperatures;
        let text = format!(
            "{} × {} ({} to {} °C) × {}{}{}",
            check_ui::count(c.sections.len(), "section"),
            check_ui::count(t.len(), "temperature"),
            t.first().copied().unwrap_or_default(),
            t.last().copied().unwrap_or_default(),
            c.options
                .states
                .iter()
                .map(|s| s.name())
                .collect::<Vec<_>>()
                .join(", "),
            if failures.is_empty() {
                String::new()
            } else {
                format!(" — {} not made (Notes)", failures.len())
            },
            if c.stopped { " — stopped" } else { "" }
        );
        let not_safe = ohl_construction::report::chart_not_safe(c);
        let mut said = not_safe.clone();
        said.extend(c.warnings());
        // (No limit is compared.)
        let found = check_ui::Found::of(!failures.is_empty() || c.stopped, false);
        check_ui::verdict(ui, found, &text, false, &said);
        check_ui::notes_in_sight(ui, "stringing-covers", covers);
        // Not on the safe side: always written (check pages' §6).
        let mut notes = not_safe;
        notes.extend(ohl_construction::report::chart_definitions(c));
        notes.extend(
            c.options
                .states
                .iter()
                .map(|s| format!("{}: {}.", s.name(), s.words())),
        );
        notes.extend(failures);
        notes.extend(c.warnings());
        check_ui::notes_fold(ui, WINDOW, &notes);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tab, Tab::Sections, "Sections");
            let name = c
                .sections
                .get(self.shown)
                .map_or(String::new(), |s| s.section.clone());
            ui.selectable_value(&mut self.tab, Tab::Chart, format!("Chart of {name}"));
            if self.tab == Tab::Chart {
                if ui
                    .add_enabled(self.shown > 0, egui::Button::new("◀"))
                    .on_hover_text("The section before")
                    .clicked()
                {
                    self.shown -= 1;
                }
                if ui
                    .add_enabled(self.shown + 1 < c.sections.len(), egui::Button::new("▶"))
                    .on_hover_text("The section after")
                    .clicked()
                {
                    self.shown += 1;
                }
            }
            if ui
                .button("Report (HTML)…")
                .on_hover_text(
                    "The whole chart as one printable page (every section, state and \
                     temperature; what each column is, what is not on the safe side)",
                )
                .clicked()
            {
                self.status = save_html(c, covers);
            }
        });
        self.shown = self.shown.min(c.sections.len().saturating_sub(1));
        let key = (self.job.generation, self.tab, self.shown);
        let (tab, shown) = (self.tab, self.shown);
        let rows = self.rows.get_or_build(key, || match tab {
            Tab::Sections => section_rows(c),
            Tab::Chart => chart_rows(c, shown),
        });
        let [a, b] = c.options.waves;
        let (wa, wb) = (format!("{a} waves (s)"), format!("{b} waves (s)"));
        let full = || ohl_construction::report::chart_csv(c);
        let what = "Every section, state, temperature and span as `ohl stringing --csv` writes \
                    it";
        match tab {
            Tab::Sections => {
                if let Some(k) = check_ui::ResultTable::new(
                    "stringing-sections",
                    vec![
                        Col::text("Section"),
                        Col::text("Circuit"),
                        Col::text("Phase"),
                        Col::text("Wire"),
                        Col::num("Spans"),
                        Col::num("Ruling span (m)").tip("√(Σ S³ / Σ S) of the spans as strung"),
                        Col::num("H, first °C (kN)").tip(
                            "The first state's horizontal tension in the first span at the \
                             lowest temperature",
                        ),
                        Col::num("Sag, last °C (m)")
                            .tip("The first state's largest sag at the highest temperature"),
                        Col::text("Note"),
                    ],
                )
                .rows_kept(rows)
                .no_filter()
                .csv("stringing-sections.csv")
                .full_csv("stringing-chart.csv", what, full)
                .ui(ui)
                {
                    self.shown = k;
                    self.tab = Tab::Chart;
                }
            }
            Tab::Chart => {
                check_ui::ResultTable::new(
                    "stringing-chart",
                    vec![
                        Col::text("State"),
                        Col::num("°C"),
                        Col::num("Span"),
                        Col::text("From–to"),
                        Col::num("Length (m)").tip("Horizontal, between the clamps as strung"),
                        Col::num("Sag (m)").tip(
                            "The largest vertical distance below the chord between the clamps",
                        ),
                        Col::num("H (kN)").tip("The horizontal tension, per wire of a bundle"),
                        Col::num("C (m)").tip("The catenary constant H / w"),
                        Col::num(wa).tip("The return time of this many waves"),
                        Col::num(wb).tip("The return time of this many waves"),
                    ],
                )
                .rows_kept(rows)
                .no_filter()
                .group_by(&[0, 1])
                .csv("stringing-chart-section.csv")
                .full_csv("stringing-chart.csv", what, full)
                .ui(ui);
            }
        }
    }
}

/// Saves the chart's page where the user says.
fn save_html(c: &Chart, covers: &[String]) -> Option<(String, bool)> {
    let path = rfd::FileDialog::new()
        .add_filter("HTML", &["html"])
        .set_file_name("stringing-chart.html")
        .save_file()?;
    // What it covers in its title, where that is not the whole line.
    let title = format!("Stringing chart{}", crate::run_on::after_summary(covers));
    let html = ohl_construction::report::chart_html(c, &title, &ohl_drawing::today());
    Some(match std::fs::write(&path, html) {
        Ok(()) => (format!("wrote {}", path.display()), false),
        Err(e) => (format!("{}: {e}", path.display()), true),
    })
}

/// One row per section.
fn section_rows(c: &Chart) -> Vec<check_ui::Row> {
    c.sections
        .iter()
        .map(|s| {
            let first = s.states.first().and_then(|p| p.values.as_ref().ok());
            let h = first.and_then(|v| v.first()).and_then(|r| r.first());
            let sag = first
                .and_then(|v| v.last())
                .map(|r| r.iter().map(|x| x.sag).fold(0.0, f64::max));
            let note = s.error.clone().unwrap_or_else(|| {
                s.states
                    .iter()
                    .filter_map(|p| {
                        p.values
                            .as_ref()
                            .err()
                            .map(|e| format!("{}: {e}", p.state.name()))
                    })
                    .chain(s.states.iter().flat_map(|p| p.warnings.iter().cloned()))
                    .collect::<Vec<_>>()
                    .join("; ")
            });
            let bad = s.error.is_some() || s.states.iter().any(|p| p.values.is_err());
            check_ui::Row::new(
                vec![
                    Cell::text(&s.section),
                    Cell::text(&s.circuit),
                    Cell::text(&s.phase),
                    Cell::text(&s.wire),
                    Cell::num(Some(s.spans.len() as f64), 0),
                    Cell::num(s.ruling_span, 1),
                    Cell::num(h.map(|x| x.horizontal_tension / 1000.0), 3),
                    Cell::num(sag, 3),
                    Cell::text(note).bad(bad),
                ],
                bad,
            )
        })
        .collect()
}

/// The chart of section `k`: per state, temperature and span.
fn chart_rows(c: &Chart, k: usize) -> Vec<check_ui::Row> {
    let Some(s) = c.sections.get(k) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for p in &s.states {
        let Ok(values) = &p.values else {
            continue;
        };
        for (t, row) in c.options.temperatures.iter().zip(values) {
            for (j, (v, sp)) in row.iter().zip(&s.spans).enumerate() {
                out.push(check_ui::Row::new(
                    vec![
                        Cell::text(p.state.name()),
                        Cell::num(Some(*t), 1),
                        Cell::num(Some((j + 1) as f64), 0),
                        Cell::text(format!("{}–{}", sp.from, sp.to)),
                        Cell::num(Some(sp.span), 2),
                        Cell::num(Some(v.sag), 3),
                        Cell::num(Some(v.horizontal_tension / 1000.0), 3),
                        Cell::num(Some(v.catenary_constant), 1),
                        Cell::num(Some(v.waves[0]), 2),
                        Cell::num(Some(v.waves[1]), 2),
                    ],
                    false,
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window's guide buttons lead to headings of its page.
    #[test]
    fn its_anchors_are_headings_of_its_page() {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/user-guide/stringing-charts.md"
        ))
        .unwrap();
        for a in [
            anchors::WHAT,
            anchors::SECTIONS,
            anchors::STATES,
            anchors::RESULTS,
        ] {
            assert!(ohl_ui::tool_window::has_heading(&text, a), "{a}");
        }
    }

    /// Set up, run, the results: a row per section, the chart of one.
    #[test]
    fn the_window_makes_the_chart() {
        let model = crate::bench::synthetic();
        let mut w = StringingChartWindow {
            open: true,
            temperatures: [0.0, 40.0, 20.0],
            ..Default::default()
        };
        assert_eq!(w.sections(&model).unwrap().len(), 3);
        w.range = ["T1".into(), String::new()];
        assert!(w.sections(&model).is_err(), "one end only");
        w.range = ["T1".into(), "T3".into()];
        assert_eq!(w.sections(&model).unwrap(), ["S1", "S2"]);
        let ctx = egui::Context::default();
        w.start(&model, &ctx);
        while w.job.running() {
            std::thread::sleep(std::time::Duration::from_millis(10));
            w.job.poll();
        }
        let c = &w.job.result.as_ref().unwrap().as_ref().unwrap().chart;
        assert_eq!(c.sections.len(), 2);
        assert!(c.failures().is_empty(), "{:?}", c.failures());
        assert_eq!(section_rows(c).len(), 2);
        // 3 temperatures × 4 spans, one state.
        assert_eq!(chart_rows(c, 0).len(), 12);
        // No state: not run.
        w.states = [false; 4];
        assert!(w.options().is_err());
    }
}
