// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the Ice shedding window shows only for wires followed over time
//! ([`Method::Dynamic`]): the damping, how long a run takes and how far it
//! has got, the tables of heights and of pulls.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;
use ohl_clearance::ice_shedding::over_time::{self as engine, Damping, Most, Planned, When};
use ohl_clearance::ice_shedding::{Ask, IceSheddingRule, Method};

use super::Report;
use crate::check_help as help;
use crate::check_ui::{self, Cell, Col, Row};
use crate::model::Model;
use crate::off_thread::Piece;
use crate::revision::Asked;
use crate::run_on::{Reads, RunOn};
use crate::selection::Selection;

/// How far a run has got, told by it to the window.
#[derive(Default)]
pub(super) struct Told {
    /// The weather cases solved, and to solve.
    pub(super) solved: AtomicUsize,
    pub(super) solves: AtomicUsize,
    /// Then the jumps over time.
    pub(super) jumps: engine::Progress,
}

impl Told {
    /// For the footer of a run started `elapsed` ago.
    pub(super) fn progress(&self, elapsed: Duration) -> Option<check_ui::Progress> {
        let s = elapsed.as_secs_f64();
        if let Some(now) = self.jumps.now() {
            return Some(check_ui::Progress {
                fraction: Some(now.share as f32),
                text: format!("{s:.0} s: {}", now.words()),
            });
        }
        let of = self.solves.load(Ordering::Relaxed);
        let done = self.solved.load(Ordering::Relaxed);
        (done < of).then(|| check_ui::Progress {
            fraction: None,
            text: format!("{s:.1} s: solving weather case {} of {of}", done + 1),
        })
    }
}

/// What the jumps over time of a run will be, kept until the model or what
/// is asked changes.
#[derive(Default)]
pub(super) struct Expected {
    kept: Option<(Key, Option<Planned>)>,
    /// Being worked out, for this key.
    making: Option<Piece<Key, Option<Planned>>>,
    /// The last run's time over what was expected of it, before it.
    last: Arc<Mutex<Option<f64>>>,
}

/// Tells how long a run took, against what was expected of it.
pub(super) struct Pace {
    last: Arc<Mutex<Option<f64>>>,
}

impl Pace {
    /// A run that ended took so long, `expected` before it
    /// ([`engine::expected`]).
    pub(super) fn took(&self, time: Duration, expected: Option<Planned>) {
        let expected = expected.map(|p| p.seconds[1]).filter(|e| *e > 0.0);
        if let (Some(e), Ok(mut last)) = (expected, self.last.lock()) {
            *last = Some(time.as_secs_f64() / e);
        }
    }
}

/// Said until the time is known.
pub(super) const ESTIMATING: &str = "estimating the time of the jumps over time…";

/// The model, what is asked, the routes worked on.
type Key = (
    crate::revision::Revision,
    Asked,
    Option<std::collections::BTreeSet<String>>,
);

/// The window's rules, scope and what its rule file asks.
type Window = check_ui::RulesWindow<IceSheddingRule, Arc<Report>>;

impl Expected {
    /// The jumps over time of the window's rules on its scope, and about how
    /// long they take: once a run of them has ended, by its own time (none:
    /// no such rule). Worked out beside the window, after every edit anew:
    /// until then that it is.
    pub(super) fn of(
        &mut self,
        ctx: &egui::Context,
        model: &Model,
        w: &Window,
        asked: Asked,
    ) -> Option<String> {
        if !w.rules.iter().any(|r| r.method == Method::Dynamic) {
            return None;
        }
        let Ok(planned) = self.known(ctx, model, w, asked) else {
            return Some(ESTIMATING.to_owned());
        };
        let planned = planned?;
        let last = self.last.lock().ok().and_then(|l| *l);
        Some(match last {
            Some(pace) => format!("{} (from the last run)", planned.at_pace(pace).words()),
            None => planned.words(),
        })
    }

    /// For a run about to start.
    pub(super) fn pace(&self) -> Pace {
        Pace {
            last: self.last.clone(),
        }
    }

    /// As expected before any run (an error: being worked out).
    ///
    /// Expected cost: a compare a frame; the work a pass over the sections of
    /// the scope, on a thread of its own, one at a time.
    fn known(
        &mut self,
        ctx: &egui::Context,
        model: &Model,
        w: &Window,
        asked: Asked,
    ) -> Result<Option<Planned>, ()> {
        let key = (model.revision(), asked, model.working_on().cloned());
        if let Some(piece) = &self.making
            && let Some(planned) = piece.poll()
        {
            self.kept = Some((piece.key.clone(), planned.flatten()));
            self.making = None;
        }
        if let Some((k, planned)) = &self.kept
            && *k == key
        {
            return Ok(*planned);
        }
        if self.making.is_none() {
            let copy = model.shared_copy();
            let (rules, scope) = (w.rules.clone(), w.scope.clone());
            let (cases, checked) = w.extra.cases(model);
            self.making = Some(Piece::start(ctx, key, move |_| {
                let on = RunOn::of(&copy, &scope, Reads::Structures);
                let targets = on.targets(&copy.line);
                Some(engine::expected(&Ask {
                    line: on.line(&copy.line),
                    library: &copy.library,
                    rules: &rules,
                    cases: &cases,
                    checked,
                    solved: &[],
                    failed: &[],
                    filter: &Default::default(),
                    keep: on.checked(),
                    targets: targets.as_ref(),
                }))
            }));
        }
        Err(())
    }
}

/// The damping of rule `r`, in its grid; whether it changed.
pub(super) fn damping_fields(ui: &mut egui::Ui, r: &mut IceSheddingRule) -> bool {
    let mut changed = false;
    ui.label("Damping");
    let mut own = r.damping.is_some();
    if ui
        .checkbox(&mut own, "a value of my own, with its source")
        .on_hover_text("Not ticked: no damping, the jump the highest")
        .changed()
    {
        r.damping = own.then(|| Damping {
            share: 0.0,
            source: String::new(),
        });
        changed = true;
    }
    ui.end_row();
    let Some(d) = &mut r.damping else {
        return changed;
    };
    ui.label("Of the critical one");
    let mut percent = engine::percent(d.share);
    let field = egui::DragValue::new(&mut percent)
        .range(0.0..=99.0)
        .speed(0.01)
        .max_decimals(3)
        .suffix(" %");
    let resp = crate::style::field(ui, field);
    if resp.changed() {
        d.share = percent / 100.0;
    }
    changed |= resp.drag_stopped() || resp.lost_focus();
    ui.end_row();
    ui.label("Its source");
    ui.horizontal(|ui| {
        let text = egui::TextEdit::singleline(&mut d.source)
            .hint_text("the report or measurement it comes from")
            .desired_width(280.0);
        changed |= ui.add(text).lost_focus();
        if let Some(why) = engine::damping_problem(d) {
            crate::menu::message(
                ui,
                egui::RichText::new(why).small(),
                Some(ui.visuals().warn_fg_color),
            );
        }
    });
    ui.end_row();
    changed
}

/// What the Results tab shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Shown {
    /// The distances between wires, judged.
    #[default]
    Distances,
    /// How high and how far aside each span comes, and its pull.
    Heights,
    /// The pull of each string.
    Strings,
}

/// The choice between the tables.
pub(super) fn pick(ui: &mut egui::Ui, shown: &mut Shown) {
    ui.horizontal(|ui| {
        for (s, name, tip) in [
            (
                Shown::Distances,
                "Distances",
                "Each wire against the others: judged by the rules",
            ),
            (
                Shown::Heights,
                "Heights and pulls of the wires",
                "How high and how far aside each span comes, and the wire's largest pull: for \
                 information, no rule judges them",
            ),
            (
                Shown::Strings,
                "Pulls of the strings",
                "The largest pull of each string, with its direction on the structure: for \
                 information, no rule judges them",
            ),
        ] {
            ui.selectable_value(shown, s, name).on_hover_text(tip);
        }
    });
}

/// "span 2 alone, 12.3 s".
pub(super) fn when_words(w: &When) -> String {
    format!("{}, {:.1} s", w.shed.words(), w.time)
}

/// Why a pull is not shown.
const NO_PULL: &str = "Not known: in one of the jumps the pull does not prove itself (see the \
                       notes)";

/// A largest value and when: `scale` its unit, `digits` decimals.
fn most(m: Option<&Most>, scale: f64, digits: usize) -> [Cell; 2] {
    match m {
        Some(m) => [
            Cell::num(Some(m.value / scale), digits),
            Cell::sorted(when_words(&m.when), m.when.time),
        ],
        None => [
            Cell::num(None, digits).tip(NO_PULL),
            Cell::sorted("-", f64::INFINITY),
        ],
    }
}

/// The columns of the heights.
pub(super) fn height_cols() -> Vec<Col> {
    vec![
        Col::text("Span"),
        Col::text("Rule"),
        Col::text("Case"),
        Col::num("Highest [m]").tip("How far it comes above its place with the ice, at most"),
        Col::text("When").tip("The spans that shed, seconds after the ice fell"),
        Col::num("Aside [m]")
            .tip("How far it comes aside from its place with the ice, in plan, at most"),
        Col::text("When (aside)"),
        Col::num("Pull with ice [kN]").tip("One wire, at its higher end"),
        Col::num("Largest pull [kN]").tip("One wire, over time"),
        Col::text("When (pull)"),
    ]
}

/// The columns of the strings.
pub(super) fn string_cols() -> Vec<Col> {
    vec![
        Col::text("Structure"),
        Col::text("String"),
        Col::text("Section"),
        Col::text("Rule"),
        Col::text("Case"),
        Col::num("With ice [kN]").tip("The string's pull before the ice falls, the whole phase's"),
        Col::num("Largest [kN]").tip("Its largest pull over time, the whole phase's"),
        Col::text("When").tip("The spans that shed, seconds after the ice fell"),
        Col::num("East [kN]").tip("Its force on what it hangs on at that moment"),
        Col::num("North [kN]"),
        Col::num("Up [kN]").tip("Below 0: it pulls down"),
    ]
}

/// One row per span followed.
pub(super) fn height_rows(report: &Report, line: &ohl_line::Line) -> Vec<Row> {
    let mut out = Vec::new();
    for j in &report.report.over_time {
        for s in &j.spans {
            let [high, when_high] = most(Some(&s.rise), 1.0, 2);
            let [aside, when_aside] = most(Some(&s.sideways), 1.0, 2);
            let [pull, when_pull] = most(s.pull.as_ref(), 1e3, 1);
            let cells = vec![
                Cell::span(&j.section, s.span),
                Cell::text(&report.rules[j.rule].name),
                Cell::text(&j.case),
                high,
                when_high,
                aside,
                when_aside,
                Cell::num(Some(s.pull_iced / 1e3), 1),
                pull,
                when_pull,
            ];
            out.push(Row::new(cells, false).export(line.span_structures(&j.section, s.span)));
        }
    }
    out
}

/// One row per string of a section followed.
pub(super) fn string_rows(report: &Report) -> Vec<Row> {
    let mut out = Vec::new();
    for j in &report.report.over_time {
        for s in &j.strings {
            let [pull, when] = most(s.pull.as_ref(), 1e3, 1);
            let force = |k: usize| Cell::num(s.force.map(|f| f[k] / 1e3), 1);
            let string = Cell::text(&s.label).tip(if s.dead_end { "A dead end" } else { "" });
            let cells = vec![
                Cell::text(&s.structure),
                string,
                Cell::text(&j.section),
                Cell::text(&report.rules[j.rule].name),
                Cell::text(&j.case),
                Cell::num(Some(s.iced / 1e3), 1),
                pull,
                when,
                force(0),
                force(1),
                force(2),
            ];
            out.push(Row::new(cells, false));
        }
    }
    out
}

/// The span of row `k` of [`height_rows`], and its case.
pub(super) fn span_of(report: &Report, k: usize) -> Option<(Selection, String)> {
    let spans = (report.report.over_time.iter()).flat_map(|j| j.spans.iter().map(move |s| (j, s)));
    spans.into_iter().nth(k).map(|(j, s)| {
        let span = Selection::Span {
            section: j.section.clone(),
            span: s.span,
        };
        (span, j.case.clone())
    })
}

/// The structure of row `k` of [`string_rows`].
pub(super) fn structure_of(report: &Report, k: usize) -> Option<Selection> {
    let strings = report.report.over_time.iter().flat_map(|j| &j.strings);
    let s = strings.into_iter().nth(k)?;
    Some(Selection::Structure(s.structure.clone()))
}

/// What the settings of this method do.
pub(super) fn explain(ui: &mut egui::Ui) {
    help::explain(
        ui,
        "The wire is followed from the moment its ice falls, each span shedding alone and every \
         span at once; the worst of them counts. No factor is used.",
        "It shows how the wire swings aside as well as up, how hard it and the strings pull, and \
         when. It takes far longer than the simplified method: the time grows with the square of \
         the number of spans of a section, so name the cases and the wires you need (the line \
         beside Run says how long). A section it does not take, or a jump that does not prove \
         itself, is NOT CHECKED, with the reason. Damping: not ticked, none, the jump the highest \
         (conservative); a value of your own lowers the jump, and the result is as good as that \
         value: say where it comes from. Pair voltage: the voltage the distance is read at for a \
         distance by voltage. NOT ON THE SAFE SIDE: the ice of a span falls all at once, the \
         other wires and the structures do not move, the wind is steady; the results say what to \
         do about each.",
    );
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use ohl_clearance::rules::Requirement;

    use super::super::*;
    use super::*;
    use crate::app::App;

    fn rule(distance: f64) -> IceSheddingRule {
        IceSheddingRule {
            cases: vec!["glaze ice".into()],
            method: Method::Dynamic,
            distance: Requirement::Fixed(distance),
            ..IceSheddingRule::blank("over time")
        }
    }

    /// The example line, the window open with `rules` on the sections `on`.
    fn opened(name: &str, rules: Vec<IceSheddingRule>, on: &[&str]) -> Harness<'static, App> {
        let model = crate::tests::synthetic_project(name);
        let mut h = Harness::builder()
            .with_size(egui::vec2(1400.0, 1200.0))
            .build_eframe(|_| App::with_model(model, None));
        h.run();
        let r = h.state_mut().ready().unwrap();
        r.ice_shedding.show(&r.model);
        r.ice_shedding.rules = rules;
        r.ice_shedding.scope.sections = Some(on.iter().map(|s| (*s).to_owned()).collect());
        estimated(&mut h);
        h
    }

    /// Frames until the time expected is there (worked out beside the window,
    /// which is drawn again when it is) and nothing moves any more.
    fn estimated(h: &mut Harness<'static, App>) {
        h.step();
        until(h, |w| {
            w.expected.making.is_none() && w.expected.kept.is_some()
        });
        h.run();
    }

    fn until(h: &mut Harness<'static, App>, done: impl Fn(&IceSheddingWindow) -> bool) {
        let started = Instant::now();
        while !done(&h.state_mut().ready().unwrap().ice_shedding) {
            h.step();
            assert!(started.elapsed().as_secs() < 240, "not done in 240 s");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Before Run the footer says how many jumps and how long; the rows say
    /// which spans shed and when; the heights and the pulls have their
    /// tables; the 3D view has the wire where it comes nearest; the run is
    /// saved and read back.
    #[test]
    fn a_run_followed_over_time() {
        let mut h = opened("ice-over-time", vec![rule(0.5)], &["S3"]);
        h.get_by_label_contains("3 jumps over time (each span alone, and every span) in 1 section");
        crate::tests::run_in(&h, "Ice shedding").click();
        until(&mut h, |w| w.job.result.is_some());
        h.run();
        // The next run's time by this one's.
        h.get_by_label_contains("(from the last run)");
        for column in ["Shed", "Time [s]", "Distances", "Pulls of the strings"] {
            assert!(h.query_all_by_label(column).next().is_some(), "{column}");
        }
        {
            let r = h.state_mut().ready().unwrap();
            let report = r.ice_shedding.job.result.clone().unwrap().unwrap();
            assert!(!report.report.rows.is_empty(), "{:?}", report.report.notes);
            let rows = table_rows(&report, &r.model.line, true);
            assert_eq!(rows.len(), report.report.rows.len());
            // Two spans, three structures' strings, each with its selection.
            assert_eq!(height_rows(&report, &r.model.line).len(), 2);
            let strings = string_rows(&report).len();
            assert_eq!(strings, report.report.over_time[0].strings.len());
            assert!(span_of(&report, 1).is_some() && span_of(&report, 2).is_none());
            assert!(structure_of(&report, strings - 1).is_some());
            assert!(structure_of(&report, strings).is_none());
            // The wire at the moment it comes nearest, besides its greatest
            // heights and the distances too short.
            let near: Vec<_> = (report.report.jumped.iter())
                .flat_map(|j| &j.nearest)
                .collect();
            assert!(!near.is_empty());
            let pieces = |p: usize| p - 1;
            let drawn: usize = (report.report.jumped.iter())
                .map(|j| pieces(j.points.len()))
                .chain(near.iter().map(|n| pieces(n.points.len()) + 1))
                .sum();
            let overlay = Overlay {
                report: Some(report.clone()),
                stale: false,
            };
            let scene = scene(r.model.origin, &overlay);
            assert_eq!(scene.counts().0, drawn);
            let saved = r.ice_shedding.check_report(&r.model, "over time").unwrap();
            let mut again = IceSheddingWindow::default();
            again.load_saved(&saved, &r.model).unwrap();
            let back = again.job.result.clone().unwrap().unwrap();
            assert_eq!((&back.report, &back.rules), (&report.report, &report.rules));
        }
        h.get_by_label("Heights and pulls of the wires").click();
        h.run();
        h.run();
        assert!(h.query_all_by_label("Highest [m]").next().is_some());
        h.get_by_label("Pulls of the strings").click();
        h.run();
        h.run();
        assert!(h.query_all_by_label("Largest [kN]").next().is_some());
    }

    /// While it runs the footer says how far it has got, and Stop ends the
    /// calculation.
    #[test]
    fn it_says_how_far_and_stops() {
        let mut h = opened("ice-over-time-stop", vec![rule(0.5)], &["S1", "S2", "S3"]);
        crate::tests::run_in(&h, "Ice shedding").click();
        let said = |w: &IceSheddingWindow| w.job.progress().map(|p| p.text).unwrap_or_default();
        until(&mut h, |w| said(w).contains("of 13 jumps over time"));
        let w = &mut h.state_mut().ready().unwrap().ice_shedding;
        let p = w.job.progress().unwrap();
        assert!(p.fraction.is_some_and(|f| (0.0..=1.0).contains(&f)));
        w.job.stop();
        assert!(!w.job.running() && w.job.result.is_none() && w.job.progress().is_none());
        h.run();
    }

    /// First the solves, then the jumps with the share done.
    #[test]
    fn what_a_run_says_of_itself() {
        let t = Told::default();
        assert!(t.progress(Duration::ZERO).is_none());
        t.solves.store(2, Ordering::Relaxed);
        t.solved.store(1, Ordering::Relaxed);
        let p = t.progress(Duration::from_secs(3)).unwrap();
        assert_eq!(
            (p.fraction, p.text.as_str()),
            (None, "3.0 s: solving weather case 2 of 2")
        );
    }

    /// A damping of one's own asks for its source; unticked it is gone.
    #[test]
    fn a_damping_needs_its_source() {
        let mut h = Harness::new_ui_state(
            |ui, r: &mut IceSheddingRule| {
                egui::Grid::new("fields").show(ui, |ui| damping_fields(ui, r));
            },
            rule(1.0),
        );
        h.run();
        assert!(h.state().damping.is_none() && h.state().problem().is_none());
        let tick = "a value of my own, with its source";
        h.get_by_label(tick).click();
        h.run();
        assert!(h.state().problem().unwrap().contains("source"));
        h.get_by_label_contains("its damping has no source");
        h.state_mut().damping.as_mut().unwrap().source = "a measurement".into();
        h.run();
        assert!(h.state().problem().is_none());
        h.get_by_label(tick).click();
        h.run();
        assert!(h.state().damping.is_none());
    }

    /// The pictures of the guide (with `OHL_RENDER_PNG` and a GPU; else
    /// nothing): the window with a rule of this method, its tables, and span
    /// 2 of S2 in the 3D view, from the side and from above.
    #[test]
    fn rendered_for_review() {
        let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG")
            .filter(|_| ohl_render::headless_device().is_ok())
        else {
            return;
        };
        assert_eq!(crate::files::user(), "tester", "made with USER=tester");
        let dir = std::path::PathBuf::from(dir);
        let model = crate::tests::synthetic_project("ice-over-time-pictures");
        let mut h = Harness::builder()
            .with_size(egui::vec2(1400.0, 1000.0))
            .wgpu()
            .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
        h.run();
        {
            let r = h.state_mut().ready().unwrap();
            r.ice_shedding.show(&r.model);
            r.ice_shedding.rules = vec![rule(8.0)];
            r.ice_shedding.scope.sections = Some(vec!["S2".into()]);
        }
        estimated(&mut h);
        h.run_steps(8);
        let shot = |h: &mut Harness<'static, App>, name: &str| {
            h.run_steps(4);
            let rect = crate::tests::tool_shots::window_rect(h, "Ice shedding");
            let image = h.render().unwrap();
            let image = match rect {
                Some(r) if !name.contains("3d") => image::imageops::crop_imm(
                    &image,
                    r.left().max(0.0) as u32,
                    r.top().max(0.0) as u32,
                    r.width() as u32,
                    r.height() as u32,
                )
                .to_image(),
                _ => image,
            };
            image.save(dir.join(format!("{name}.png"))).unwrap();
        };
        shot(&mut h, "ice-over-time-setup");
        h.get_by_label("How it is computed").click();
        shot(&mut h, "ice-over-time-how");
        h.get_by_label("How it is computed").click();
        h.run_steps(4);
        crate::tests::run_in(&h, "Ice shedding").click();
        until(&mut h, |w| {
            (w.job.progress()).is_some_and(|p| p.fraction.is_some_and(|f| f > 0.3))
        });
        shot(&mut h, "ice-over-time-running");
        until(&mut h, |w| w.job.result.is_some());
        shot(&mut h, "ice-over-time-results");
        if let Some(c) = h.query_by_label("Only violations") {
            c.click();
            shot(&mut h, "ice-over-time-results-all");
        }
        for (tab, name) in [
            ("Heights and pulls of the wires", "heights"),
            ("Pulls of the strings", "strings"),
        ] {
            h.get_by_label(tab).click();
            shot(&mut h, &format!("ice-over-time-{name}"));
        }
        // The 3D view, the window out of the way.
        let report = {
            let r = h.state_mut().ready().unwrap();
            let report = r.ice_shedding.job.result.clone().unwrap().unwrap();
            r.ice_shedding.open = false;
            report
        };
        h.run();
        h.state_mut().show_tab(crate::app::Tab::View3d);
        let layer = crate::scene::Layer::IceShedding;
        for (name, pitch) in [("side", 0.1), ("above", 1.2)] {
            {
                let r = h.state_mut().ready().unwrap();
                r.view3d.ice_shedding = Overlay {
                    report: Some(report.clone()),
                    stale: false,
                };
                r.visible.insert(layer);
                r.view3d.dirty.insert(layer);
                r.case = (r.model.cases.iter())
                    .position(|c| c.case.name == "glaze ice")
                    .unwrap();
                let j = report.report.jumped.iter().find(|j| j.span == 1).unwrap();
                let beside = j.nearest.iter().find(|n| n.other == "S1").unwrap();
                let target = beside.places[0];
                if let crate::field_results::RowAction::Ask(request) =
                    crate::field_results::look(&r.model, "T2", "T3", target, 200.0)
                {
                    crate::app::field_request(r, request, layer);
                }
            }
            h.run_steps(8);
            if let Some(c) = &mut h.state_mut().ready().unwrap().view3d.camera {
                c.pitch = pitch;
            }
            shot(&mut h, &format!("ice-over-time-3d-{name}"));
        }
    }
}
