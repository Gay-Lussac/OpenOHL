// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Project › Structures › Spot structures: the least-cost structures along a route of the
//! model ([`ohl_spotting`]) on the model's ground, from its structure types
//! and a cost file, computed in the background (cancellable). The proposal
//! is listed and saved as a new line file; the model is not changed.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use eframe::egui;
use ohl_core::budget::CancelToken;
use ohl_spotting::route::{RouteOptions, RouteProblem, RouteRun};

use crate::check_help as help;
use crate::check_ui;
use crate::model::Model;

/// What its results are computed from ([`crate::revision`]): with a rule
/// file (`obstacles`) the LiDAR and survey points too, as its point rules'
/// targets (2026-12-24: points changed left a proposal current).
pub(crate) fn uses(obstacles: bool) -> crate::revision::Uses {
    if obstacles {
        crate::revision::Uses::ALL
    } else {
        crate::revision::Uses::LINE_GROUND
    }
}

/// The still-air design condition's name in the window.
const STILL_AIR: &str = "still air at the design temperature";

/// The page and section its **Spot structures: user guide ↗** opens.
pub const HELP: (&str, &str) = ("user-guide/spotting", "in-the-application");

/// The window's numbers, each its own range (decided 2026-12-06, the help
/// review; the user guide gives them): the design tension above 0, kN.
pub const TENSION_RANGE: std::ops::RangeInclusive<f64> = 0.1..=10_000.0;
/// The ground clearance, m (0 and more).
pub const CLEARANCE_RANGE: std::ops::RangeInclusive<f64> = 0.0..=100.0;
/// The step between candidate stations, m (above 0).
pub const STEP_RANGE: std::ops::RangeInclusive<f64> = 0.1..=1_000.0;
/// The longest span, m (0: worked out from the types).
pub const MAX_SPAN_RANGE: std::ops::RangeInclusive<f64> = 0.0..=10_000.0;

type Answer = Result<(RouteProblem, RouteRun, ohl_line::Line), String>;

/// The time limit of a run (500 million states too:
/// [`ohl_spotting::default_budget`]).
const TIME_LIMIT: Duration = Duration::from_secs(300);

/// The states sampled for the time of a round said before Run, and the
/// longest the sample may take ([`ohl_spotting::Problem::round_seconds`]).
const SAMPLE: (usize, Duration) = (1000, Duration::from_millis(30));

/// What a run says of itself as it goes, and how long it read the
/// obstacles.
#[derive(Debug, Default)]
struct Shared {
    progress: ohl_spotting::Progress,
    reading: std::sync::Mutex<Option<Duration>>,
}

/// A run under way.
struct Running {
    token: CancelToken,
    rx: Receiver<Answer>,
    shared: Arc<Shared>,
    started: Instant,
    /// The round last seen and since when (the time left of a round).
    round: (usize, Instant),
    /// The obstacles read: the rule file and the point cloud.
    obstacles: Option<(PathBuf, Option<String>)>,
    /// The time of a round sampled before Run, s (none: not known).
    sampled: Option<f64>,
}

/// A round's size and its time sampled, s (none: no state).
type Sized = Result<(ohl_spotting::Size, Option<f64>), String>;

/// The estimate before Run, computed in the background whenever what a
/// run is made from changes ([`SpotWindow::estimate`]).
#[derive(Default)]
struct Estimate {
    /// What the answer was computed from.
    key: String,
    answer: Option<Sized>,
    /// One being computed, and from what.
    pending: Option<(String, Receiver<Sized>)>,
}

/// The last run: its time, the obstacles' reading and with what, and its
/// rounds' time over the time sampled before it with its rule file (the
/// next estimate corrected by it).
#[derive(Debug, Clone)]
struct Last {
    took: Duration,
    reading: Option<(PathBuf, Option<String>, Duration)>,
    ratio: Option<(Option<PathBuf>, f64)>,
}

/// What a run (and its estimate) is made from.
struct Inputs {
    line: ohl_line::Line,
    ground: Arc<ohl_terrain::Terrain>,
    types: ohl_structures::StructureLibrary,
    insulators: ohl_structures::InsulatorLibrary,
    cables: ohl_cables::Library,
    cost_path: PathBuf,
    options: RouteOptions,
    /// Said with the proposal: the route's own versions it is made with.
    note: Option<String>,
}

/// The Spot structures window.
pub struct SpotWindow {
    /// Shown.
    pub open: bool,
    pub(crate) route: String,
    cable: String,
    /// Design tension, kN ([`TENSION_RANGE`]).
    pub(crate) tension_kn: f64,
    temperature: f64,
    /// The design condition: a weather case of the model, by name (none:
    /// still air at `temperature`).
    condition: Option<String>,
    /// The model's weather cases whose clearance is kept too, by name.
    pub(crate) cases: Vec<String>,
    /// Whether uplift is checked (on by default: the safe side).
    pub(crate) uplift: bool,
    /// Ground clearance, m ([`CLEARANCE_RANGE`]).
    pub(crate) clearance: f64,
    /// Step between candidate stations, m ([`STEP_RANGE`]).
    pub(crate) step: f64,
    /// Longest span, m (0: from the types; [`MAX_SPAN_RANGE`]).
    pub(crate) max_span: f64,
    /// Structures the user pins: the station as shown along the route, m,
    /// and the type (none: any).
    pub(crate) pins: Vec<(f64, Option<String>)>,
    /// The cost file.
    pub cost_path: Option<PathBuf>,
    /// The clearance rule file whose point rules' targets every span keeps
    /// (obstacles in plan; none: not checked, said).
    pub(crate) rules_path: Option<PathBuf>,
    /// Whether the rule file was chosen (by default once, on opening).
    rules_chosen: bool,
    running: Option<Running>,
    /// Whether the time is estimated before Run (on in the application;
    /// off by default in tests, whose harness waits for every repaint).
    pub(crate) estimates: bool,
    estimate: Estimate,
    last: Option<Last>,
    /// The last answer.
    pub result: Option<Answer>,
    status: String,
    /// What the last answer was computed from ([`crate::revision`]).
    stamp: crate::revision::Stamp,
}

impl Default for SpotWindow {
    fn default() -> Self {
        Self {
            open: false,
            route: String::new(),
            cable: String::new(),
            tension_kn: 20.0,
            temperature: 80.0,
            condition: None,
            cases: Vec::new(),
            uplift: true,
            clearance: 7.0,
            step: 10.0,
            max_span: 0.0,
            pins: Vec::new(),
            cost_path: None,
            rules_path: None,
            rules_chosen: false,
            running: None,
            estimates: !cfg!(test),
            estimate: Estimate::default(),
            last: None,
            result: None,
            status: String::new(),
            stamp: Default::default(),
        }
    }
}

impl SpotWindow {
    /// Opens the window with the model's first route (the first listed: of
    /// the routes worked on) and cable.
    pub fn open(&mut self, model: &Model) {
        self.open = true;
        let routes = model.object_rows(crate::object_list::Kind::Alignments);
        if routes.find(&self.route).is_none() {
            self.route = routes
                .iter()
                .next()
                .map(|r| r.key.clone())
                .unwrap_or_default();
        }
        if self.cable.is_empty() {
            self.cable = model
                .line
                .sections
                .first()
                .map(|s| s.cable.clone())
                .unwrap_or_default();
        }
        if self.cost_path.is_none() {
            self.cost_path = model.project_files("costs").into_iter().next();
        }
        // The project's first rule file with point rules (the safe side:
        // the obstacles kept), chosen once.
        if !self.rules_chosen {
            self.rules_chosen = true;
            self.rules_path = point_rule_files(model).into_iter().next();
        }
    }

    /// Whether a run is going.
    pub fn running(&self) -> bool {
        self.running.is_some()
    }

    /// Whether the estimate before Run is still to come (tests).
    #[cfg(test)]
    pub(crate) fn estimating(&self) -> bool {
        self.estimate.pending.is_some() || self.estimate.answer.is_none()
    }

    /// The estimate before Run, in the footer's words (tests).
    #[cfg(test)]
    pub(crate) fn plan_text(&self, model: &Model) -> Option<String> {
        self.plan_words(model)
    }

    /// The states the run under way has done in its round (tests).
    #[cfg(test)]
    pub(crate) fn states_done(&self) -> u64 {
        self.running
            .as_ref()
            .map_or(0, |r| r.shared.progress.done.load(Relaxed))
    }

    fn options(
        &self,
        weather: Option<ohl_weather::WeatherCase>,
        cases: Vec<ohl_weather::WeatherCase>,
        pinned: Vec<ohl_spotting::route::Pin>,
    ) -> RouteOptions {
        RouteOptions {
            route: self.route.clone(),
            cable: self.cable.clone(),
            horizontal_tension: self.tension_kn * 1000.0,
            temperature: self.temperature,
            weather,
            cases,
            uplift: self.uplift,
            clearance: self.clearance,
            step: self.step,
            max_span: (self.max_span > 0.0).then_some(self.max_span),
            min_span: 0.0,
            forbidden: Vec::new(),
            conductors: None,
            pinned,
        }
    }

    /// What a run is made from: the model as it is now and the window's
    /// settings; or why it cannot run.
    fn inputs(&self, model: &Model) -> Result<Inputs, String> {
        model.checks_wait().map_or(Ok(()), Err)?;
        let Some(ground) = model.ground.clone() else {
            return Err(
                "no ground: import survey data or a surface first (Project › Terrain › \
                        Terrain surfaces (TIN)…)"
                    .into(),
            );
        };
        let Some((types, insulators)) = model.types.clone() else {
            return Err(
                "no structure types: the line uses none (Project › Structures › Structure library)"
                    .into(),
            );
        };
        let Some(cost_path) = self.cost_path.clone() else {
            return Err("choose a cost file (.ohlcost) first".into());
        };
        // The design condition and the cases checked: the model's weather
        // cases of those names.
        let case = |name: &str| model.cases.iter().find(|c| c.case.name == name);
        let weather = match &self.condition {
            None => None,
            Some(name) => match case(name) {
                Some(c) => Some(c.case.clone()),
                None => {
                    return Err(format!(
                        "design condition: the model has no weather case {name} (choose another)"
                    ));
                }
            },
        };
        let mut cases = Vec::new();
        for name in &self.cases {
            match case(name) {
                Some(c) => cases.push(c.case.clone()),
                None => {
                    return Err(format!(
                        "weather cases checked: the model has no weather case {name} (untick it)"
                    ));
                }
            }
        }
        // The pins' stations as shown along the route: the distances
        // (one in a gap of the station equations refused).
        let st = model.line.stationing_of(&self.route);
        let mut pinned = Vec::new();
        for (shown, kind) in &self.pins {
            match st.typed(*shown) {
                Ok(station) => pinned.push(ohl_spotting::route::Pin {
                    station,
                    structure_type: kind.clone(),
                }),
                Err(e) => return Err(format!("pinned structure at {shown:.1} m: {e}")),
            }
        }
        // The route's own versions of the types, assemblies and the wire
        // (2026-12-31; before, the line's).
        let entries = (model.session()).map_or_else(Vec::new, |s| s.route_library_entries());
        let every = (&types, &insulators);
        let own = ohl_session::libraries::of_route(
            &model.line,
            &self.route,
            every,
            &entries,
            &self.cable,
        )?;
        let (types, insulators, wires, note) = match own {
            Some(o) => (o.types, o.insulators, o.wires, Some(o.note)),
            None => (types, insulators, None, None),
        };
        Ok(Inputs {
            line: ohl_line::Line::clone(&model.line),
            ground,
            types,
            insulators,
            cables: wires.unwrap_or_else(|| model.library.clone()),
            cost_path,
            options: self.options(weather, cases, pinned),
            note,
        })
    }

    /// What a run is made from, as a key: the model's line and ground and
    /// the window's settings (the estimate is computed again when it
    /// changes).
    fn key(&self, model: &Model) -> String {
        let r = model.revision();
        format!(
            "{:?}",
            (
                (r.line, r.ground, r.loads_per),
                &self.route,
                &self.cable,
                self.tension_kn,
                self.temperature,
                &self.condition,
                &self.cases,
                self.uplift,
                self.clearance,
                self.step,
                (self.max_span, &self.pins, &self.cost_path),
            )
        )
    }

    /// The estimate before Run: an answer that arrived taken, and one
    /// computed in the background when what a run is made from changed
    /// (none while a run goes: the machine is kept for it).
    fn estimate(&mut self, model: &Model, ctx: &egui::Context) {
        if !self.estimates {
            return;
        }
        if let Some((key, rx)) = &self.estimate.pending {
            match rx.try_recv() {
                Ok(a) => {
                    self.estimate.key = key.clone();
                    self.estimate.answer = Some(a);
                    self.estimate.pending = None;
                }
                Err(TryRecvError::Empty) => {
                    // Looked at again soon (the thread does not wake the
                    // window: a few frames later is soon enough).
                    ctx.request_repaint_after(Duration::from_millis(100));
                    return;
                }
                Err(TryRecvError::Disconnected) => self.estimate.pending = None,
            }
        }
        if self.running() {
            return;
        }
        let key = self.key(model);
        if key == self.estimate.key {
            return;
        }
        let inputs = match self.inputs(model) {
            Ok(i) => i,
            Err(e) => {
                self.estimate.key = key;
                self.estimate.answer = Some(Err(e));
                return;
            }
        };
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let r = crate::job::on_ground(|| {
                let cost = ohl_bom::CostData::load(&inputs.cost_path)?;
                let rp = ohl_spotting::route::route_problem(
                    &inputs.line,
                    &inputs.ground,
                    &inputs.types,
                    &inputs.insulators,
                    &inputs.cables,
                    &cost,
                    &inputs.options,
                )?;
                let size = rp.problem.size().map_err(|e| e.to_string())?;
                let t = rp
                    .problem
                    .round_seconds(SAMPLE.0, SAMPLE.1)
                    .map_err(|e| e.to_string())?;
                Ok((size, t))
            });
            let _ = tx.send(r);
        });
        self.estimate.pending = Some((key, rx));
        ctx.request_repaint_after(Duration::from_millis(100));
    }

    /// The footer's words before Run: the size of a round and about how
    /// long the run takes (sampled, corrected by the last run with the
    /// same obstacles), the point cloud's reading, the last run's time.
    fn plan_words(&self, model: &Model) -> Option<String> {
        let last = self
            .last
            .as_ref()
            .map(|l| format!("last run {:.1} s", l.took.as_secs_f64()));
        let after = last.as_ref().map(|l| format!(" · {l}")).unwrap_or_default();
        let (size, sampled) = match &self.estimate.answer {
            _ if self.estimate.pending.is_some() => {
                return Some(format!("estimating the time…{after}"));
            }
            Some(Ok(x)) => *x,
            // The run says why.
            Some(Err(_)) | None => return last,
        };
        let rounds = if self.cases.is_empty() {
            1
        } else {
            ohl_spotting::route::MAX_ROUNDS
        };
        let what = format!(
            "{} stations, {} states{}",
            size.stations,
            size.states,
            if rounds > 1 {
                format!(" a round, up to {rounds} rounds")
            } else {
                String::new()
            }
        );
        let Some(round) = sampled else {
            return Some(format!("{what}{after}"));
        };
        let ratio = self.last.as_ref().and_then(|l| l.ratio.as_ref());
        let (round, from) = match ratio.filter(|(rules, _)| *rules == self.rules_path) {
            Some((_, r)) => (round * r, "from a sample and the last run"),
            None => (round, "from a sample"),
        };
        let time = if rounds > 1 {
            format!(
                "{} a round, at most {}",
                check_ui::plan_duration(round),
                check_ui::plan_duration(round * rounds as f64)
            )
        } else {
            check_ui::plan_duration(round)
        };
        let reading = match (&self.rules_path, &model.cloud) {
            (Some(rules), Some(cloud)) => {
                match self.last.as_ref().and_then(|l| l.reading.as_ref()) {
                    Some((r, c, t)) if r == rules && c.as_ref() == Some(cloud) => format!(
                        ", reading the point cloud {} (last run)",
                        check_ui::plan_duration(t.as_secs_f64())
                    ),
                    _ => ", the point cloud's reading measured on the first run".to_owned(),
                }
            }
            _ => String::new(),
        };
        Some(format!("{what} — {time} ({from}){reading}{after}"))
    }

    /// The footer while a run goes: reading the obstacles (the points read
    /// so far), then each round's states done, the round and the time left
    /// of it.
    fn progress(&mut self) -> Option<check_ui::Progress> {
        let with_cases = !self.cases.is_empty();
        let r = self.running.as_mut()?;
        let p = &r.shared.progress;
        let round = p.round.load(Relaxed);
        if round == 0 {
            let read = p.read.load(Relaxed);
            let elapsed = r.started.elapsed().as_secs_f64();
            return Some(check_ui::Progress {
                fraction: None,
                text: if read > 0 {
                    format!("reading the obstacles: {read} points, {elapsed:.1} s")
                } else {
                    format!("preparing the route, {elapsed:.1} s")
                },
            });
        }
        if round != r.round.0 {
            r.round = (round, Instant::now());
        }
        let (done, total) = (p.done.load(Relaxed), p.total.load(Relaxed));
        // The round's time so far and left at its pace (tenths: a round
        // often takes a second or less).
        let s = r.round.1.elapsed().as_secs_f64();
        let left = (done > 0 && total > done)
            .then(|| s / done as f64 * (total - done) as f64)
            .map_or(String::new(), |l| {
                if l < 10.0 {
                    format!(", about {l:.1} s left")
                } else {
                    format!(", about {} left", check_ui::left_text(l))
                }
            });
        let which = if with_cases {
            format!(
                "round {round} of at most {}: ",
                ohl_spotting::route::MAX_ROUNDS
            )
        } else {
            String::new()
        };
        Some(check_ui::Progress {
            fraction: (total > 0).then(|| done as f32 / total as f32),
            text: format!("{which}{done} of {total} states, {s:.1} s{left}"),
        })
    }

    /// Runs the optimiser on the model as it is now, in the background.
    pub fn start(&mut self, model: &Model, ctx: &egui::Context) {
        let Inputs {
            line,
            ground,
            types,
            insulators,
            cables,
            cost_path,
            options,
            note,
        } = match self.inputs(model) {
            Ok(i) => i,
            Err(e) => {
                self.result = Some(Err(e));
                return;
            }
        };
        let rules_path = self.rules_path.clone();
        let survey = model.survey.clone();
        let cloud = model.cloud.clone();
        let unchosen = crate::cloud_choice::note(model);
        let scheme = model.scheme.clone();
        let token = CancelToken::new();
        let cancel = token.clone();
        let shared = Arc::new(Shared::default());
        let progress = shared.clone();
        let (tx, rx) = channel();
        let c = ctx.clone();
        self.stamp.started(model.revision(), self.asked());
        let sampled = match &self.estimate.answer {
            Some(Ok((_, t))) if self.estimate.key == self.key(model) => *t,
            _ => None,
        };
        let obstacles = rules_path.clone().map(|p| (p, cloud.clone()));
        std::thread::spawn(move || {
            let r = crate::job::on_ground(|| {
                let cost = ohl_bom::CostData::load(&cost_path)?;
                let mut rp = ohl_spotting::route::route_problem(
                    &line,
                    &ground,
                    &types,
                    &insulators,
                    &cables,
                    &cost,
                    &options,
                )?;
                rp.notes.extend(note);
                if let Some(path) = &rules_path {
                    let t = Instant::now();
                    add_obstacles(
                        &mut rp,
                        path,
                        &line,
                        survey.as_deref(),
                        cloud.as_deref().ok_or(unchosen.as_deref()),
                        &scheme,
                        &cancel,
                        &progress.progress.read,
                    )?;
                    if let Ok(mut r) = progress.reading.lock() {
                        *r = Some(t.elapsed());
                    }
                }
                let run = ohl_spotting::route::spot_route_with(
                    &mut rp,
                    &cables,
                    &options,
                    TIME_LIMIT,
                    Some(&cancel),
                    Some(&progress.progress),
                )?;
                let spotted = ohl_spotting::route::spotted_line(
                    &line,
                    &mut rp,
                    &run.result,
                    &types,
                    &cables,
                    &options,
                )?;
                Ok((rp, run, spotted))
            });
            let _ = tx.send(r);
            c.request_repaint();
        });
        self.running = Some(Running {
            token,
            rx,
            shared,
            started: Instant::now(),
            round: (0, Instant::now()),
            obstacles,
            sampled,
        });
        self.result = None;
    }

    fn poll(&mut self) {
        let Some(running) = &self.running else {
            return;
        };
        let r = match running.rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("the run stopped".into()),
        };
        if let Ok((_, run, _)) = &r {
            let reading = running.shared.reading.lock().ok().and_then(|t| *t);
            let rounds = run.rounds.max(1) as f64;
            self.last = Some(Last {
                took: running.started.elapsed(),
                reading: running
                    .obstacles
                    .clone()
                    .zip(reading)
                    .map(|((p, c), t)| (p, c, t)),
                ratio: running.sampled.filter(|s| *s > 0.0).map(|s| {
                    (
                        running.obstacles.as_ref().map(|o| o.0.clone()),
                        run.result.elapsed.as_secs_f64() / rounds / s,
                    )
                }),
            });
        }
        self.result = Some(r);
        self.stamp.arrived();
        self.running = None;
    }

    /// What a run is asked, besides the model
    /// ([`crate::revision::Asked`]).
    fn asked(&self) -> crate::revision::Asked {
        let file = |p: &Option<PathBuf>| {
            p.as_ref()
                .map(|p| (p.clone(), crate::revision::file_time(p)))
        };
        crate::revision::Asked::nothing()
            .the("the route", &self.route)
            .the("the cable and its tension", &(&self.cable, self.tension_kn))
            .the(
                "the design condition",
                &(
                    &self.condition,
                    self.condition.is_none().then_some(self.temperature),
                ),
            )
            .the("the weather cases kept", &self.cases)
            .the("the uplift checked", &self.uplift)
            .the("the ground clearance", &self.clearance)
            .the("the step of the stations", &self.step)
            .the("the longest span", &self.max_span)
            .the("the structures pinned", &self.pins)
            .the("the cost file", &file(&self.cost_path))
            .the("the rule file", &file(&self.rules_path))
    }

    /// What the last proposal was computed from that changed since, in
    /// words (`None`: nothing, or none): the line, the ground, with a rule
    /// file the points ([`uses`]), the window's settings.
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        matches!(self.result, Some(Ok(_)))
            .then(|| {
                self.stamp
                    .out_of_date(model, uses(self.rules_path.is_some()), || self.asked())
            })
            .flatten()
    }

    /// The window, when open.
    pub fn show(&mut self, ctx: &egui::Context, model: &Model) {
        if !self.open {
            return;
        }
        self.poll();
        self.estimate(model, ctx);
        let info = self.plan_words(model);
        let running = self.progress();
        let mut open = true;
        // One design with the check windows (decided 2026-10-27: "keep it
        // standard too"): floating with 📌, the shared spacing.
        help::window(
            ctx,
            crate::dockable::Panel::Spot,
            crate::dockable::Panel::Spot.name(),
            [1180.0, 760.0],
            &mut open,
            |ui| {
                // Run in the footer at the bottom left, always visible
                // (decided 2026-10-21); the rest scrolls above it.
                help::body(ui, "spot-window", |ui| self.ui(ui, model));
                help::footer(ui, "spot-window", |ui| {
                    // The shared Run footer (2026-10-27).
                    let f = crate::check_ui::RunFooter {
                        running,
                        hover: "Spot the least-cost structures along the route",
                        info,
                        ..Default::default()
                    };
                    match crate::check_ui::run_footer(ui, f, |_| {}) {
                        crate::check_ui::Action::Run => self.start(model, ui.ctx()),
                        crate::check_ui::Action::Stop => {
                            if let Some(r) = &self.running {
                                r.token.cancel();
                            }
                        }
                        crate::check_ui::Action::None => {}
                    }
                });
            },
        );
        self.open = open;
        if !open && let Some(r) = &self.running {
            r.token.cancel();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, model: &Model) {
        ui.label(
            egui::RichText::new(
                "The least-cost structures along a route: types and extensions priced in the \
                 cost file, the wire's ground clearance kept at the design tension, the types' \
                 allowable spans. The model is not changed: the proposal is saved as a new line.",
            )
            .small()
            .weak(),
        );
        crate::help::guide_button(ui, "Spot structures", HELP);
        egui::Grid::new("spot-inputs")
            .num_columns(2)
            .spacing(help::GRID_SPACING)
            .show(ui, |ui| {
                ui.label("Route");
                let rows = model.object_rows(crate::object_list::Kind::Alignments);
                let how = crate::object_list::Choose {
                    current: Some(&self.route),
                    ..Default::default()
                };
                let text = self.route.clone();
                if let (Some(r), _) =
                    crate::object_list::combo(ui, "spot-route", &rows, text, None, how)
                {
                    self.route = r;
                }
                ui.end_row();
                ui.label("Wire type");
                crate::editors::wire_type_combo(ui, "spot-cable", &model.library, &mut self.cable);
                ui.end_row();
                let number = |ui: &mut egui::Ui,
                              label: &str,
                              v: &mut f64,
                              range: std::ops::RangeInclusive<f64>,
                              unit: &str,
                              hint: &str| {
                    ui.label(label).on_hover_text(hint);
                    crate::style::field(
                        ui,
                        egui::DragValue::new(v).speed(0.5).range(range).suffix(unit),
                    )
                    .on_hover_text(hint);
                    ui.end_row();
                };
                number(
                    ui,
                    "Design tension",
                    &mut self.tension_kn,
                    TENSION_RANGE,
                    " kN",
                    "Horizontal tension in the maximum sag condition; 0.1 to 10 000 kN",
                );
                ui.label("Design condition").on_hover_text(
                    "The condition the ground clearance is kept in: still air at the design \
                     temperature, or one of the model's weather cases (its temperature, ice and \
                     wind) — the largest-sag case",
                );
                egui::ComboBox::from_id_salt("spot-condition")
                    .selected_text(self.condition.as_deref().unwrap_or(STILL_AIR))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.condition, None, STILL_AIR);
                        for c in &model.cases {
                            let name = &c.case.name;
                            ui.selectable_value(&mut self.condition, Some(name.clone()), name)
                                .on_hover_text(c.case.summary());
                        }
                    });
                ui.end_row();
                let hint = "The temperature of the still-air design condition; the spotted \
                            sections are strung to the tension at it (still air). With a weather \
                            case: its own; -50 to 250 °C";
                ui.label("Design temperature").on_hover_text(hint);
                ui.add_enabled_ui(self.condition.is_none(), |ui| {
                    crate::style::field(
                        ui,
                        egui::DragValue::new(&mut self.temperature)
                            .speed(0.5)
                            .range(ohl_spotting::route::TEMPERATURE_RANGE)
                            .suffix(" °C"),
                    )
                    .on_hover_text(hint);
                });
                ui.end_row();
                let hint = "Weather cases whose ground clearance is kept too, each at the \
                            tension the spotted spans give it (strung to the design tension in \
                            the design condition); the largest sag governs. Each case adds a \
                            spotting round or none (the tensions refined by the spans found)";
                ui.label("Also checked in").on_hover_text(hint);
                let title = match self.cases.len() {
                    0 => "no other case".to_owned(),
                    1 => "1 weather case".to_owned(),
                    n => format!("{n} weather cases"),
                };
                crate::menu::options_menu(ui, &title, |ui| {
                    ui.set_min_width(260.0);
                    if model.cases.is_empty() {
                        ui.label("The model has no weather cases");
                    }
                    for c in &model.cases {
                        let name = &c.case.name;
                        let mut on = self.cases.contains(name);
                        if ui
                            .checkbox(&mut on, name)
                            .on_hover_text(c.case.summary())
                            .changed()
                        {
                            if on {
                                self.cases.push(name.clone());
                            } else {
                                self.cases.retain(|n| n != name);
                            }
                        }
                    }
                });
                ui.end_row();
                let hint = "No structure with a suspension string pulled up: its weight span \
                            0 or more in the design condition and every case checked (each \
                            computed; dead-ends not checked)";
                ui.label("Uplift").on_hover_text(hint);
                ui.checkbox(&mut self.uplift, "checked").on_hover_text(hint);
                ui.end_row();
                number(
                    ui,
                    "Ground clearance",
                    &mut self.clearance,
                    CLEARANCE_RANGE,
                    " m",
                    "Smallest vertical distance; 0 to 100 m",
                );
                number(
                    ui,
                    "Step",
                    &mut self.step,
                    STEP_RANGE,
                    " m",
                    "Distance between candidate stations; 0.1 to 1 000 m",
                );
                number(
                    ui,
                    "Longest span",
                    &mut self.max_span,
                    MAX_SPAN_RANGE,
                    " m",
                    "0: twice the largest allowable wind span of the types; 0 to 10 000 m",
                );
                self.pins_ui(ui, model);
                let hint = "The clearance rule file whose point rules' targets every span keeps: \
                            the coded survey points and the point cloud's points of their \
                            classes, within the line's width, by each rule's distances and \
                            weather cases (none: the ground only, said NOT ON THE SAFE SIDE)";
                ui.label("Obstacles").on_hover_text(hint);
                let name = |p: &PathBuf| {
                    p.file_name()
                        .map_or(String::new(), |n| n.to_string_lossy().into_owned())
                };
                egui::ComboBox::from_id_salt("spot-rules")
                    .selected_text(self.rules_path.as_ref().map_or("— none —".into(), name))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.rules_path, None, "— none —");
                        for p in point_rule_files(model) {
                            let n = name(&p);
                            ui.selectable_value(&mut self.rules_path, Some(p), n);
                        }
                    })
                    .response
                    .on_hover_text(hint);
                ui.end_row();
                ui.label("Cost file");
                ui.horizontal(|ui| {
                    let name = self.cost_path.as_ref().map_or("— none —".into(), |p| {
                        p.file_name()
                            .map_or(String::new(), |n| n.to_string_lossy().into_owned())
                    });
                    ui.strong(name);
                    if ui.button("Choose…").clicked()
                        && let Some(p) = rfd::FileDialog::new()
                            .add_filter("Unit costs", &[ohl_bom::cost::COST_FILE_EXTENSION])
                            .pick_file()
                    {
                        self.cost_path = Some(p);
                    }
                });
                ui.end_row();
            });
        ui.horizontal(|ui| {
            let ready = matches!(&self.result, Some(Ok(_)));
            if ui
                .add_enabled(ready, egui::Button::new("Save as line file…"))
                .on_hover_text("The proposal as a new line (.ohl.json), to open or import")
                .clicked()
                && let Some(Ok((_, _, line))) = &self.result
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Line", &["json"])
                    .set_file_name("spotted.ohl.json")
                    .save_file()
            {
                self.status = match std::fs::write(&path, line.to_json()) {
                    Ok(()) => format!("wrote {}", path.display()),
                    Err(e) => format!("{}: {e}", path.display()),
                };
            }
            if ui
                .add_enabled(ready, egui::Button::new("Save the report (CSV)…"))
                .on_hover_text(
                    "What governed: every structure and span with each limit, its value, its \
                     condition and the share used, the one used most; then what governed the \
                     run and every note (as ohl spot --report writes it)",
                )
                .clicked()
                && let Some(Ok((rp, run, _))) = &self.result
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("CSV", &["csv"])
                    .set_file_name("spotting-report.csv")
                    .save_file()
            {
                let text = ohl_spotting::governed::report_csv(rp, &run.result);
                self.status = match std::fs::write(&path, text) {
                    Ok(()) => format!("wrote {}", path.display()),
                    Err(e) => format!("{}: {e}", path.display()),
                };
            }
        });
        if !self.status.is_empty() {
            ui.label(egui::RichText::new(&self.status).small().weak());
        }
        ui.separator();
        if let Some(what) = self.out_of_date(model)
            && crate::revision::banner(ui, &what, !self.running())
        {
            self.start(model, ui.ctx());
        }
        match &self.result {
            None => {}
            Some(Err(e)) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            Some(Ok((rp, run, _))) => {
                let s = &run.result;
                if !run.kept {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        "NOT KEPT: this proposal breaks a limit with the tensions its own spans \
                         give (the notes say which)",
                    );
                }
                help::list(
                    ui,
                    "spot-list-1",
                    450.0,
                    egui::ScrollArea::vertical(),
                    |ui| {
                        egui::Grid::new("spot-result")
                            .striped(true)
                            .spacing(help::GRID_SPACING)
                            .show(ui, |ui| {
                                for h in [
                                    "#",
                                    "station m",
                                    "type",
                                    "ext",
                                    "angle °",
                                    "span m",
                                    "clearance m",
                                    "obstacle m",
                                ] {
                                    ui.strong(h);
                                }
                                ui.strong("structure governed by").on_hover_text(
                                    "Of the structure's limits (allowable wind and weight spans, \
                                     least weight span, uplift, string swing), the one it uses \
                                     most and in which condition; every limit on hover",
                                );
                                ui.strong("span governed by").on_hover_text(
                                    "Of the span's limits (the ground clearance, each obstacle's \
                                     rule), the one it uses most and in which condition; every \
                                     limit on hover",
                                );
                                ui.end_row();
                                let governed = ohl_spotting::governed::governed(&rp.problem, s);
                                for (k, p) in s.structures.iter().enumerate() {
                                    let c = &rp.problem.candidates[p.candidate];
                                    let span = s.spans.get(k);
                                    ui.label(format!("{}", k + 1));
                                    // As shown along the route (its start
                                    // station and equations).
                                    ui.label(format!(
                                        "{:.1}",
                                        rp.route.stationing.shown(p.station)
                                    ));
                                    ui.label(&c.structure_type);
                                    ui.label(c.extension.as_deref().unwrap_or(""));
                                    ui.label(format!("{:.1}", p.angle_deg));
                                    ui.label(
                                        span.map_or(String::new(), |x| format!("{:.1}", x.length)),
                                    );
                                    ui.label(
                                        span.map_or(String::new(), |x| {
                                            format!("{:.2}", x.clearance)
                                        }),
                                    );
                                    // The least margin over the obstacles'
                                    // requirements (empty: none in reach).
                                    ui.label(span.and_then(|x| x.obstacle).map_or(
                                        String::new(),
                                        |h| {
                                            let m = h.margin;
                                            let d = ohl_clearance::written::decimals(m, 0.0, 2);
                                            format!("{m:+.d$}")
                                        },
                                    ))
                                    .on_hover_text(
                                        "How far the wire passes above what the nearest \
                                         obstacle's rule requires, m",
                                    );
                                    let uses = &governed.structures[k];
                                    ui.label(ohl_spotting::governed::short(rp, uses))
                                        .on_hover_text(ohl_spotting::governed::detail(rp, uses));
                                    match governed.spans.get(k) {
                                        Some(uses) => {
                                            ui.label(ohl_spotting::governed::short(rp, uses))
                                                .on_hover_text(ohl_spotting::governed::detail(
                                                    rp, uses,
                                                ));
                                        }
                                        None => {
                                            ui.label("");
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                    },
                );
                ui.strong(format!(
                    "{} structures: {:.2} (structures {:.2}, spans {:.2}, wire {:.2})",
                    s.structures.len(),
                    s.total,
                    s.structure_cost,
                    s.span_cost,
                    s.wire_cost
                ));
                for line in ohl_spotting::route::conditions_summary(rp, s) {
                    ui.label(line);
                }
                ui.label(
                    egui::RichText::new(format!(
                        "{} candidate stations, {} states, {} round{}, {:.2?}",
                        s.stations,
                        s.states,
                        run.rounds,
                        if run.rounds == 1 { "" } else { "s" },
                        s.elapsed
                    ))
                    .small()
                    .weak(),
                );
                let plain = crate::check_help::Tone::Plain;
                let ground = (model.ground_not_chosen)
                    .then(|| crate::check_ground::not_chosen(model))
                    .flatten();
                let notes = ground.iter().chain(&rp.notes);
                crate::check_help::told(ui, "spot-notes", 160.0, notes, plain);
            }
        }
    }
}

impl SpotWindow {
    /// The *Pinned structures* row: each pin's station (as shown along
    /// the route) and type, removable; a button to add one (at the middle
    /// of the route).
    fn pins_ui(&mut self, ui: &mut egui::Ui, model: &Model) {
        let hint = "Structures kept where you pin them, besides the alignment points: the \
                    station as shown along the route, the type or any type that may stand \
                    there; the rest placed between. A pin can cost more than the free optimum";
        ui.label("Pinned structures").on_hover_text(hint);
        let types: Vec<String> = model
            .types
            .as_ref()
            .map(|(t, _)| {
                // (A route's own version goes by the type's id.)
                let own = |id: &&str| ohl_line::route_libraries::entry_of(id) == *id;
                t.ids().filter(own).map(str::to_owned).collect()
            })
            .unwrap_or_default();
        ui.vertical(|ui| {
            let mut remove = None;
            for (k, (station, kind)) in self.pins.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    crate::style::field(ui, egui::DragValue::new(station).speed(1.0).suffix(" m"))
                        .on_hover_text("Its station, as shown along the route");
                    egui::ComboBox::from_id_salt(("spot-pin-type", k))
                        .selected_text(kind.as_deref().unwrap_or("any type"))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(kind, None, "any type");
                            for t in &types {
                                ui.selectable_value(kind, Some(t.clone()), t);
                            }
                        });
                    if ui.small_button("🗑").on_hover_text("Unpin").clicked() {
                        remove = Some(k);
                    }
                });
            }
            if let Some(k) = remove {
                self.pins.remove(k);
            }
            if ui.button("Pin a structure").on_hover_text(hint).clicked() {
                // At the middle of the route, as shown along it.
                let middle = model
                    .alignment_views()
                    .iter()
                    .find(|r| r.id == self.route)
                    .map_or(0.0, |r| {
                        let c = r.centreline(&model.line);
                        let length: f64 = c
                            .windows(2)
                            .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
                            .sum();
                        r.stationing.shown(length / 2.0)
                    });
                self.pins.push((middle.round(), None));
            }
        });
        ui.end_row();
    }
}

/// The project's clearance rule files holding point rules (those the
/// obstacles in plan read).
pub(crate) fn point_rule_files(model: &Model) -> Vec<PathBuf> {
    crate::clearance::rule_files(model, None)
        .into_iter()
        .filter(|p| {
            ohl_clearance::RuleSet::load(p).is_ok_and(|s| {
                s.rules
                    .iter()
                    .any(|r| matches!(r.target, ohl_clearance::Target::Points { .. }))
            })
        })
        .collect()
}

/// The obstacles of rule file `path` added to `rp`: the survey's coded
/// points and the point cloud's of the point rules' classes, read within
/// the width they can reach (Stop cancels the reading; `read` counts the
/// points read as it goes). No `cloud`: what is said where point rules look
/// for its points (none: there is none).
#[allow(clippy::too_many_arguments)]
fn add_obstacles(
    rp: &mut RouteProblem,
    path: &std::path::Path,
    line: &ohl_line::Line,
    survey: Option<&crate::model::Survey>,
    cloud: Result<&str, Option<&str>>,
    scheme: &ohl_lidar::ClassScheme,
    cancel: &CancelToken,
    read: &std::sync::atomic::AtomicU64,
) -> Result<(), String> {
    let rules = ohl_clearance::RuleSet::load(path)?;
    let kv = line.systems.iter().map(|s| s.voltage_kv).reduce(f64::max);
    let wanted = ohl_spotting::targets::obstacle_classes(&rules.rules, scheme, kv);
    let width = ohl_spotting::targets::read_width(rp, &rules.rules, kv);
    let targets = survey.map_or(&[][..], |s| s.split.targets.as_slice());
    let coded = || targets.iter().filter(|t| wanted.contains(&t.class));
    let centre: Vec<[f64; 2]> = rp.centreline.iter().map(|p| [p[0], p[1]]).collect();
    let source = ohl_spotting::targets::ObstacleSource {
        rules: &rules.rules,
        scheme,
        voltage_kv: kv,
        read_width: width,
    };
    ohl_spotting::targets::add_obstacles(rp, &source, |take| {
        let mut notes: Vec<String> = Vec::new();
        notes.extend(ohl_lidar::survey::unchecked_note(targets, &wanted));
        notes.extend(survey.and_then(|s| s.left_out_note()));
        coded().for_each(|t| take(t.xyz, t.class));
        let coded = coded().count() as u64;
        let mut points = 0u64;
        if !wanted.is_empty()
            && let Err(Some(why)) = cloud
        {
            notes.push(why.to_owned());
        }
        if let Some(spec) = cloud.ok().filter(|_| !wanted.is_empty()) {
            let source = ohl_pointcloud::of_spec::open_whole(spec)?;
            let corridor = ohl_lidar::Corridor::new(&[centre], width);
            let budget = ohl_core::budget::Budget::new()
                .time_limit(std::time::Duration::from_secs(600))
                .cancel_token(cancel.clone());
            source.visit(
                Some(&corridor),
                Some(&wanted),
                &budget,
                &mut |x, y, z, c| {
                    take([x, y, z], c);
                    points += 1;
                    if points.is_multiple_of(65_536) {
                        read.store(coded + points, Relaxed);
                    }
                },
            )?;
            notes.extend(source.missing());
            // Withheld points (O41): said, never gone silently.
            notes.extend(crate::lidar_edit::withheld_note(
                &crate::lidar_edit::withheld_of(spec)?,
                |c| wanted.contains(&c),
            ));
        }
        read.store(coded + points, Relaxed);
        notes.push(format!(
        "obstacles from {}: {coded} coded survey point(s) and {points} point cloud \
             point(s) of the point rules' classes within {width:.1} m of the centreline (voltage {})",
        path.file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
        kv.map_or(
            "not given: a table's largest distance".to_owned(),
            |v| format!("{v} kV")
        )
    ));
        Ok(notes)
    })
}
