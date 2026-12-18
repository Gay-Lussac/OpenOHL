// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Project › Structures › Staking table… (decided 2026-11-14): every structure's
//! station, offset, line angle, spans, coordinates, ground and bearing,
//! and the feet of the typed structures ([`ohl_line::staking`]); the
//! points set out at each structure — hubs, reference stakes, feet, guy
//! anchors ([`ohl_construction::stakes`], roadmap O30.3); the legs and
//! guys to the ground with the extension to choose
//! ([`ohl_construction::legs`], O30.4); a printable sheet per structure.
//! From the line as it is and the project's ground; CSV and HTML export.
//! The model is not changed.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

use eframe::egui;
use ohl_construction::legs::{Fit, LegOptions, Legs, foot_name};
use ohl_construction::stakes::{Reference, StakeOptions, Stakes};
use ohl_construction::staking_report as report;
use ohl_line::staking::{Staking, angle_text};

use crate::check_help as help;
use crate::check_ui::{Cell, Col};
use crate::model::Model;

/// What its results are computed from ([`crate::revision`]): the line and
/// the ground.
pub(crate) const USES: crate::revision::Uses = crate::revision::Uses::LINE_GROUND;

/// Its page of the user guide.
pub const GUIDE: &str = "user-guide/staking-table";

/// Which table is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Structures,
    Feet,
    Stakes,
    Legs,
    Extensions,
    Guys,
}

/// What a run gives.
#[derive(Debug, Clone)]
pub struct Staked {
    /// The staking table.
    pub table: Staking,
    /// The points set out.
    pub stakes: Stakes,
    /// The legs and guys (none: no structure library).
    pub legs: Option<Legs>,
    /// The alignments, for the sheets' plans.
    pub paths: report::Paths,
    /// The run's time, s.
    pub seconds: f64,
}

/// A run under way: its answer, the typed structures done and in all.
struct Running {
    rx: Receiver<Result<Staked, String>>,
    done: Arc<AtomicUsize>,
    total: usize,
    started: Instant,
}

/// The Staking table window.
#[derive(Default)]
pub struct StakingWindow {
    /// Shown.
    pub open: bool,
    /// The last answer (or why there is none).
    pub result: Option<Result<Staked, String>>,
    running: Option<Running>,
    tab: Tab,
    /// What the guide button or the sheets did.
    status: String,
    /// What the last answer was computed from ([`crate::revision`]).
    stamp: crate::revision::Stamp,
    /// Counts the answers taken.
    arrived: u64,
    /// The table's rows, by the answers taken and the table.
    rows: crate::check_ui::CachedRows<(u64, Tab)>,
    /// The reference stakes asked.
    pub stake_options: StakeOptions,
    /// The reveals asked.
    pub leg_options: LegOptions,
    /// The settings of the last run.
    made_with: Option<(StakeOptions, LegOptions)>,
    /// The sheets' first and last structure (empty: the first, the last).
    sheet_from: String,
    sheet_to: String,
    /// The structure whose row was clicked in the Extensions tab.
    pub(crate) picked: Option<String>,
    /// "Apply the extension chosen" pressed: the edit, taken by
    /// [`StakingWindow::show`]'s caller.
    apply: Option<(String, ohl_session::Command)>,
}

impl StakingWindow {
    /// Opens the window and computes.
    pub fn open(&mut self, model: &Model, ctx: &egui::Context) {
        self.open = true;
        self.start(model, ctx);
    }

    /// Whether a computation runs.
    pub fn running(&self) -> bool {
        self.running.is_some()
    }

    /// How many answers were taken (a run's answer counts one more): an
    /// answer newer than one seen before, told apart from it (tests).
    #[cfg(test)]
    pub(crate) fn answers(&self) -> u64 {
        self.arrived
    }

    /// Computes the table of the model as it is now, in the background.
    pub fn start(&mut self, model: &Model, ctx: &egui::Context) {
        if let Some(why) = model.ground_waits() {
            self.result = Some(Err(why));
            self.arrived += 1;
            return;
        }
        let line = model.line.clone();
        let types = model.types.as_ref().map(|(t, _)| t.clone());
        let ground = model.ground.clone();
        let (tx, rx) = channel();
        let c = ctx.clone();
        let (stake_options, leg_options) = (self.stake_options, self.leg_options);
        if let Err(e) = stake_options.check().and(leg_options.check()) {
            self.result = Some(Err(e));
            self.arrived += 1;
            return;
        }
        self.made_with = Some((stake_options, leg_options));
        let done = Arc::new(AtomicUsize::new(0));
        let total = line
            .structures
            .iter()
            .filter(|s| s.structure_type.is_some())
            .count();
        let counted = done.clone();
        self.stamp.started(model.revision());
        std::thread::spawn(move || {
            let t0 = Instant::now();
            let failed = ohl_terrain::pieces::failures().0;
            // The ground round every structure, on every core (the table is
            // of the whole line).
            if let Some(g) = &ground {
                let at: Vec<_> = line
                    .structures
                    .iter()
                    .map(|s| {
                        let reach = |by: f64| [s.position[0] + by, s.position[1] + by];
                        (reach(-30.0), reach(30.0))
                    })
                    .collect();
                // (What could not be made is asked for again, and said.)
                let _ = g.prepare(&g.keys_near(&at), &|| t0.elapsed().as_secs() < 600);
            }
            let height = |x: f64, y: f64| ground.as_ref().and_then(|g| g.height(x, y));
            let mut table = ohl_line::staking::staking(&line, types.as_ref(), &height);
            if ground.is_none() {
                table.notes.insert(
                    0,
                    "no terrain surface in the project: the ground columns are empty".into(),
                );
            }
            let legs = types.as_ref().map(|t| {
                ohl_construction::legs::legs(
                    &line,
                    t,
                    &height,
                    leg_options,
                    ohl_construction::default_threads(),
                    &|n| {
                        counted.store(n, Ordering::Relaxed);
                        c.request_repaint();
                    },
                )
            });
            let stakes = ohl_construction::stakes::stakes(
                &line,
                &table,
                legs.as_ref(),
                stake_options,
                &height,
            );
            let (now, why) = ohl_terrain::pieces::failures();
            let _ = tx.send(if now > failed {
                Err(format!("the ground could not be made: {why}"))
            } else {
                Ok(Staked {
                    paths: report::alignment_paths(&line),
                    table,
                    stakes,
                    legs,
                    seconds: t0.elapsed().as_secs_f64(),
                })
            });
            c.request_repaint();
        });
        self.running = Some(Running {
            rx,
            done,
            total,
            started: Instant::now(),
        });
    }

    /// Takes the answer, when it came.
    pub(crate) fn poll(&mut self) {
        let Some(run) = &self.running else {
            return;
        };
        let r = match run.rx.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err("the computation stopped".into())
            }
        };
        self.result = Some(r);
        self.arrived += 1;
        self.stamp.arrived();
        self.running = None;
    }

    /// What the last answer was computed from that changed since, in
    /// words (`None`: nothing, or no answer).
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        matches!(self.result, Some(Ok(_)))
            .then(|| self.stamp.out_of_date(model, USES))
            .flatten()
    }

    /// The window, when open; the edit "Apply the extension chosen" asks
    /// for (what it does in words, the command), for the application to
    /// apply.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        model: &Model,
    ) -> Option<(String, ohl_session::Command)> {
        self.show_window(ctx, model);
        self.apply.take()
    }

    /// Says what the application made of an edit asked for: `Ok` with its
    /// report (the structure checks then run again), `Err` why not.
    pub fn applied(&mut self, outcome: Result<String, String>) {
        self.status = match outcome {
            Ok(what) => format!(
                "{what}. Run the structure checks again (Checks › Compute structure loads): \
                 the legs and the extension change the structure's model; Run here (bottom \
                 left) for the table with them."
            ),
            Err(e) => format!("Not applied: {e}"),
        };
    }

    fn show_window(&mut self, ctx: &egui::Context, model: &Model) {
        if !self.open {
            return;
        }
        self.poll();
        let mut open = true;
        help::window(
            ctx,
            crate::dockable::Panel::Staking,
            crate::dockable::Panel::Staking.name(),
            [1180.0, 700.0],
            &mut open,
            |ui| {
                crate::check_ui::results_area(ui, "staking-window", |ui| self.ui(ui, model));
                help::footer(ui, "staking-window", |ui| {
                    let running = self.running.as_ref().map(|r| {
                        crate::check_ui::Progress::of(
                            r.started.elapsed(),
                            r.done.load(Ordering::Relaxed),
                            r.total,
                        )
                    });
                    let info = match &self.result {
                        Some(Ok(s)) => Some(format!("Made in {:.2} s.", s.seconds)),
                        _ => None,
                    };
                    let f = crate::check_ui::RunFooter {
                        running,
                        hover: "From the line and the ground as they are now, with the settings \
                                above",
                        info,
                        ..Default::default()
                    };
                    match crate::check_ui::run_footer(ui, f, |_| {}) {
                        crate::check_ui::Action::Run => self.start(model, ui.ctx()),
                        crate::check_ui::Action::Stop => self.running = None,
                        crate::check_ui::Action::None => {}
                    }
                });
            },
        );
        self.open = open;
    }

    fn ui(&mut self, ui: &mut egui::Ui, model: &Model) {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                "Where each structure is set out: its station along the alignment, its \
                 coordinates and the ground there, its bearing; the points staked at it; its \
                 legs and guys to the ground and the extension to choose.",
            );
            help::question(
                ui,
                "Station and offset: along and from the alignment, horizontally (offset \
                 positive to the right looking ahead). Line angle: R turning right, L left. \
                 Spans: horizontal, to the structures before and after it on the \
                 alignment. Elevation: the structure's centre at the ground as placed; \
                 Ground: the project's terrain surface there; Above ground: their \
                 difference. Bearing: the direction ahead, degrees clockwise from grid north \
                 (the cross-arms square to it). Feet: the supported joints of the type (with \
                 the structure's extension), legs A to D by quarter (A right-ahead, B \
                 left-ahead, C left-back, D right-back). Stakes: hubs, reference stakes \
                 (along the bisector at an angle), feet, guy anchors, alignment points. \
                 Legs: each foot's reveal above the ground and its length to the ground \
                 along the leg. Coordinates in the line's CRS.",
            );
            if ui
                .small_button("Staking table: user guide ↗")
                .on_hover_text("Help › User guide: Staking table")
                .clicked()
            {
                self.status = match crate::help::open_section(GUIDE, "staking-table") {
                    Ok(_) => String::new(),
                    Err(e) => format!("The user guide did not open: {e}"),
                };
            }
        });
        self.settings_ui(ui);
        if !self.status.is_empty() {
            ui.colored_label(ui.visuals().warn_fg_color, &self.status);
        }
        ui.horizontal(|ui| {
            for (tab, name) in [
                (Tab::Structures, "Structures"),
                (Tab::Feet, "Feet"),
                (Tab::Stakes, "Stakes"),
                (Tab::Legs, "Legs"),
                (Tab::Extensions, "Extensions"),
                (Tab::Guys, "Guys"),
            ] {
                ui.selectable_value(&mut self.tab, tab, name);
            }
        });
        ui.separator();
        if let Some(what) = self.out_of_date(model)
            && crate::revision::banner(ui, &what, !self.running())
        {
            self.start(model, ui.ctx());
        }
        if matches!(self.result, Some(Ok(_)))
            && !self.running()
            && self.made_with != Some((self.stake_options, self.leg_options))
        {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "The settings changed since these results: Run (bottom left) to make them \
                 again.",
            );
        }
        let s = match &self.result {
            None => {
                ui.label("Computing…");
                return;
            }
            Some(Err(e)) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
                return;
            }
            Some(Ok(s)) => s,
        };
        let key = (self.arrived, self.tab);
        let tab = self.tab;
        let rows = self.rows.get_or_build(key, || match tab {
            Tab::Structures => structure_rows(&s.table),
            Tab::Feet => foot_rows(&s.table),
            Tab::Stakes => stake_rows(&s.stakes),
            Tab::Legs => s.legs.as_ref().map(leg_rows).unwrap_or_default(),
            Tab::Extensions => s.legs.as_ref().map(choice_rows).unwrap_or_default(),
            Tab::Guys => s.legs.as_ref().map(guy_rows).unwrap_or_default(),
        });
        let t = &s.table;
        let mut notes: Vec<String> = Vec::new();
        match tab {
            Tab::Structures => {
                crate::check_ui::ResultTable::new(
                    "staking-structures",
                    vec![
                        Col::text("Alignment"),
                        Col::text("Structure"),
                        Col::text("Type"),
                        Col::text("Ext."),
                        Col::num("Station (m)"),
                        Col::num("Offset (m)").tip("Positive to the right looking ahead"),
                        Col::text("Line angle"),
                        Col::num("Back span (m)"),
                        Col::num("Ahead span (m)"),
                        Col::num("Easting (m)"),
                        Col::num("Northing (m)"),
                        Col::num("Elevation (m)").tip("The structure's centre at the ground"),
                        Col::num("Ground (m)").tip("The project's terrain surface there"),
                        Col::num("Above ground (m)"),
                        Col::num("Height adj. (m)")
                            .tip("The type's feet above the centre: foundations"),
                        Col::num("Bearing (°)")
                            .tip("The direction ahead, clockwise from grid north"),
                    ],
                )
                .rows_kept(rows)
                .no_filter()
                .group_by(&[0])
                .csv("staking-structures.csv")
                .full_csv(
                    "staking-structures-full.csv",
                    "Every structure with every field, as `ohl staking --csv` writes it",
                    || t.csv(),
                )
                .below(70.0)
                .ui(ui);
                notes.extend(t.notes.iter().cloned());
            }
            Tab::Feet => {
                if t.feet.is_empty() {
                    ui.label(
                        "No feet: no typed structure whose type has supported joints (level 3).",
                    );
                } else {
                    crate::check_ui::ResultTable::new(
                        "staking-feet",
                        vec![
                            Col::text("Structure"),
                            Col::text("Joint"),
                            Col::text("Leg"),
                            Col::num("Right (m)").tip("In the structure's axes"),
                            Col::num("Ahead (m)").tip("In the structure's axes"),
                            Col::num("Easting (m)"),
                            Col::num("Northing (m)"),
                            Col::num("Elevation (m)"),
                            Col::num("Ground (m)"),
                            Col::num("Above ground (m)").tip("Negative: below the ground"),
                        ],
                    )
                    .rows_kept(rows)
                    .no_filter()
                    .group_by(&[0])
                    .csv("staking-feet.csv")
                    .full_csv(
                        "staking-feet-full.csv",
                        "Every foot with every field, as `ohl staking --feet-csv` writes it",
                        || t.feet_csv(),
                    )
                    .below(70.0)
                    .ui(ui);
                }
                notes.extend(t.notes.iter().cloned());
            }
            Tab::Stakes => {
                crate::check_ui::ResultTable::new(
                    "staking-stakes",
                    vec![
                        Col::text("Alignment"),
                        Col::text("Structure"),
                        Col::text("Point"),
                        Col::text("Name"),
                        Col::num("Station (m)"),
                        Col::num("Offset (m)").tip("Positive to the right looking ahead"),
                        Col::num("Easting (m)"),
                        Col::num("Northing (m)"),
                        Col::num("Ground (m)"),
                        Col::num("Distance (m)")
                            .tip("Horizontal, from the structure hub: a guy anchor's lead"),
                        Col::num("Bearing (°)")
                            .tip("From the structure hub, clockwise from grid north"),
                        Col::num("From ahead (°)")
                            .tip("Clockwise from the line ahead at the structure"),
                        Col::text("Line angle").tip("At an alignment point"),
                    ],
                )
                .rows_kept(rows)
                .no_filter()
                .group_by(&[0])
                .csv("staking-stakes.csv")
                .full_csv(
                    "staking-stakes-full.csv",
                    "Every point with every field, as `ohl staking --stakes-csv` writes it",
                    || report::stakes_csv(&s.stakes),
                )
                .below(70.0)
                .ui(ui);
                notes.extend(report::stake_definitions(&s.stakes));
                notes.extend(s.stakes.notes.iter().cloned());
            }
            Tab::Legs | Tab::Extensions | Tab::Guys => {
                let Some(l) = &s.legs else {
                    ui.label("No legs or guys: the project has no structure library.");
                    return;
                };
                // The items of this tab: the ground under a foot (legs,
                // extensions), the structure as analysed (extensions), a
                // longer guy (guys).
                let items = report::not_safe();
                let shown: &[usize] = match tab {
                    Tab::Legs => &[0],
                    Tab::Extensions => &[0, 1],
                    _ => &[2],
                };
                for n in shown.iter().filter_map(|&k| items.get(k)) {
                    ui.label(
                        egui::RichText::new(n)
                            .small()
                            .color(ui.visuals().warn_fg_color),
                    );
                }
                match tab {
                    Tab::Legs if l.legs.is_empty() => {
                        ui.label(
                            "No legs: no typed structure whose type has supported joints \
                             (level 3).",
                        );
                    }
                    Tab::Legs => {
                        crate::check_ui::ResultTable::new(
                            "staking-legs",
                            vec![
                                Col::text("Structure"),
                                Col::text("Leg"),
                                Col::num("Foot (m)").tip("The foot's elevation, as placed"),
                                Col::num("Ground (m)").tip("Straight below the foot"),
                                Col::num("Reveal (m)").tip("Foot − ground: negative in the ground"),
                                Col::text("Fit").tip("Against the reveals asked above"),
                                Col::num("To ground (m)").tip(
                                    "Along the leg's line from the foot: + the leg is short of \
                                     the ground by that much, − the foot is in the ground",
                                ),
                                Col::num("Member (m)").tip("The leg member's length"),
                                Col::num("Total (m)").tip("Member + to ground"),
                                Col::num("Batter (°)").tip("The leg's angle from the vertical"),
                            ],
                        )
                        .rows_kept(rows)
                        .no_filter()
                        .group_by(&[0])
                        .csv("staking-legs.csv")
                        .full_csv(
                            "staking-legs-full.csv",
                            "Every leg with every field, as `ohl staking --legs-csv` writes it",
                            || report::legs_csv(l),
                        )
                        .below(70.0)
                        .ui(ui);
                    }
                    Tab::Extensions => {
                        if let Some(edit) = apply_bar(ui, model, l, self.picked.as_deref()) {
                            self.apply = Some(edit);
                        }
                        let clicked = crate::check_ui::ResultTable::new(
                            "staking-extensions",
                            vec![
                                Col::text("Structure"),
                                Col::text("Type"),
                                Col::text("As placed"),
                                Col::text("To choose"),
                                Col::text("Verdict"),
                                Col::text("Why"),
                            ],
                        )
                        .rows_kept(rows)
                        .no_filter()
                        .csv("staking-extensions.csv")
                        .full_csv(
                            "staking-extensions-full.csv",
                            "Every structure's choice, as `ohl staking --choices-csv` writes it",
                            || report::choices_csv(l),
                        )
                        .below(70.0)
                        .ui(ui);
                        if let Some(c) = clicked.and_then(|k| l.choices.get(k)) {
                            self.picked = Some(c.structure.clone());
                        }
                    }
                    _ if l.guys.is_empty() => {
                        ui.label("No guys: no type with a cable member to a supported joint.");
                    }
                    _ => {
                        crate::check_ui::ResultTable::new(
                            "staking-guys",
                            vec![
                                Col::text("Structure"),
                                Col::text("Guy"),
                                Col::num("Modelled (m)")
                                    .tip("From the attachment to the type's anchor"),
                                Col::num("Length (m)")
                                    .tip("From the attachment to the anchor on the ground"),
                                Col::num("Lead (m)")
                                    .tip("The anchor's horizontal distance from the centre"),
                                Col::num("Bearing (°)"),
                                Col::num("Angle (°)").tip("The guy's angle from the horizontal"),
                                Col::num("Slope (°)")
                                    .tip("The ground at the anchor along the guy: + rising away"),
                                Col::text("Note"),
                            ],
                        )
                        .rows_kept(rows)
                        .no_filter()
                        .group_by(&[0])
                        .csv("staking-guys.csv")
                        .full_csv(
                            "staking-guys-full.csv",
                            "Every guy with every field, as `ohl staking --guys-csv` writes it",
                            || report::guys_csv(l),
                        )
                        .below(70.0)
                        .ui(ui);
                    }
                }
                notes.extend(report::leg_definitions(l));
                notes.extend(l.notes.iter().cloned());
            }
        }
        crate::check_ui::notes_fold(ui, "staking-window", &notes);
    }

    /// The settings: the reference stakes, the reveals, the sheets.
    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let o = &mut self.stake_options;
        ui.horizontal_wrapped(|ui| {
            ui.label("Reference stakes:");
            for (name, v, tip) in [
                (
                    "left",
                    &mut o.left,
                    "Left of the hub, along the bisector at an angle (0: none)",
                ),
                (
                    "right",
                    &mut o.right,
                    "Right of the hub, along the bisector at an angle (0: none)",
                ),
                (
                    "ahead",
                    &mut o.ahead,
                    "Ahead of the hub, along the line (0: none)",
                ),
                (
                    "back",
                    &mut o.back,
                    "Back of the hub, along the line (0: none)",
                ),
            ] {
                ui.label(name).on_hover_text(tip);
                ui.add(
                    egui::DragValue::new(v)
                        .speed(0.5)
                        .range(0.0..=1000.0)
                        .suffix(" m"),
                )
                .on_hover_text(tip);
            }
            ui.label("from");
            egui::ComboBox::from_id_salt("staking-reference")
                .selected_text(o.reference.name())
                .show_ui(ui, |ui| {
                    for r in [Reference::StructureHub, Reference::CentrelineHub] {
                        ui.selectable_value(&mut o.reference, r, r.name());
                    }
                });
            help::question(
                ui,
                "Effect: where the reference stakes are listed (the Stakes tab, the sheets); \
                 nothing else changes. Time: none to speak of. The structure hub is the \
                 structure's centre; the centreline hub the alignment's point at its station \
                 (the same unless the structure stands beside the alignment).",
            );
        });
        let l = &mut self.leg_options;
        ui.horizontal_wrapped(|ui| {
            ui.label("Reveals of the feet: least");
            ui.add(
                egui::DragValue::new(&mut l.reveal_min)
                    .speed(0.05)
                    .range(-10.0..=10.0)
                    .suffix(" m"),
            );
            ui.label("largest");
            ui.add(
                egui::DragValue::new(&mut l.reveal_max)
                    .speed(0.05)
                    .range(-10.0..=10.0)
                    .suffix(" m"),
            );
            help::question(
                ui,
                "The foot's height above the ground straight below it that the foundations \
                 take. Effect: which feet are short of the ground (higher than the largest) or \
                 too deep (lower than the least), and the extension chosen. Time: none to \
                 speak of. Never is an extension chosen that leaves a leg short of the \
                 ground.",
            );
            ui.separator();
            ui.label("Sheets from");
            ui.add(
                egui::TextEdit::singleline(&mut self.sheet_from)
                    .hint_text("first")
                    .desired_width(70.0),
            );
            ui.label("to");
            ui.add(
                egui::TextEdit::singleline(&mut self.sheet_to)
                    .hint_text("last")
                    .desired_width(70.0),
            );
            let ready = matches!(self.result, Some(Ok(_)));
            if ui
                .add_enabled(ready, egui::Button::new("Sheets (HTML)…"))
                .on_hover_text(
                    "A printable page per structure: its staking row, a plan of what is set \
                     out, the points, its legs with the extension to choose and its guys",
                )
                .on_disabled_hover_text("Before: a run (bottom left)")
                .clicked()
                && let Some(Ok(s)) = &self.result
            {
                self.status = save_sheets(s, &self.sheet_from, &self.sheet_to);
            }
        });
    }
}

/// The button applying the extension chosen of the structure `picked`
/// (its row clicked), with what it would apply; the edit when pressed.
fn apply_bar(
    ui: &mut egui::Ui,
    model: &Model,
    l: &Legs,
    picked: Option<&str>,
) -> Option<(String, ohl_session::Command)> {
    let c = picked.and_then(|id| l.choice(id));
    let mut out = None;
    ui.horizontal_wrapped(|ui| {
        let ready = match c {
            None => Err("click a structure's row first".to_owned()),
            Some(c) => apply_command(model.stored_line(), c),
        };
        let button = ui
            .add_enabled(
                ready.is_ok(),
                egui::Button::new("Apply the extension chosen"),
            )
            .on_hover_text(
                "One edit of the structure (Edit › Undo takes it back): its extension and its \
                 legs set as chosen here. Then run the structure checks again: the legs and \
                 the extension change the structure's model.",
            );
        let button = match &ready {
            Err(why) => button.on_disabled_hover_text(why.as_str()),
            Ok(_) => button,
        };
        if button.clicked() {
            out = ready.as_ref().ok().cloned();
        }
        let text = match c {
            None => "Click a structure's row to apply its extension chosen.".to_owned(),
            Some(c) => match &c.chosen {
                Some(x) if c.changes() => {
                    format!("{}: from {} to {}", c.structure, c.current_name(), x.name())
                }
                Some(_) => format!("{}: {} as placed is kept", c.structure, c.current_name()),
                None => format!("{}: nothing chosen ({})", c.structure, c.words),
            },
        };
        ui.label(text);
        help::question(
            ui,
            "Effect: the structure's extension and each leg's leg extension in the line, as \
             one edit you can undo; the attachments stay where they are (only extensions of \
             the structure's height are chosen), the legs and the structure's model change, so \
             the structure checks are run again after it. Nothing is applied where no \
             extension reaches the ground with every leg. Time: one edit.",
        );
    });
    out
}

/// The edit setting structure `c.structure`'s extension and legs to those
/// chosen in `c`, in the project's line `stored` (what it does in words,
/// the command); refused, said why, when nothing is chosen, nothing would
/// change, the model cannot be edited, or the structure changed since the
/// table was made.
pub(crate) fn apply_command(
    stored: Option<&ohl_line::Line>,
    c: &ohl_construction::legs::Choice,
) -> Result<(String, ohl_session::Command), String> {
    let chosen = c
        .chosen
        .as_ref()
        .ok_or_else(|| format!("nothing chosen for {}: {}", c.structure, c.words))?;
    if !c.changes() {
        return Err(format!("{} keeps its extension as placed", c.structure));
    }
    let line = stored.ok_or("read-only: open a project to edit")?;
    let s = line
        .structure(&c.structure)
        .ok_or_else(|| format!("no structure {} in the line", c.structure))?;
    if s.extension != c.current || s.legs != c.current_legs {
        return Err(format!(
            "{} changed since the table was made: Run (bottom left) first",
            c.structure
        ));
    }
    let mut new = s.clone();
    new.extension.clone_from(&chosen.extension);
    new.legs.clone_from(&chosen.legs);
    let what = format!(
        "applied the extension chosen to structure {}: {}",
        c.structure,
        chosen.name()
    );
    let command = ohl_session::Command::Put {
        kind: ohl_session::Kind::Structure,
        id: c.structure.clone(),
        value: serde_json::to_value(&new).map_err(|e| e.to_string())?,
        ord: None,
    };
    Ok((what, command))
}

/// Saves the sheets where the user says; what happened, in words.
fn save_sheets(s: &Staked, from: &str, to: &str) -> String {
    let ids = match report::sheet_range(&s.table, from.trim(), to.trim()) {
        Ok(ids) => ids,
        Err(e) => return e,
    };
    let Some(path) = rfd::FileDialog::new()
        .add_filter("HTML", &["html"])
        .set_file_name("staking-sheets.html")
        .save_file()
    else {
        return String::new();
    };
    sheets_to(s, &ids, &path)
}

/// Writes the sheets of `ids` to `path`; what happened, in words.
pub(crate) fn sheets_to(s: &Staked, ids: &[String], path: &std::path::Path) -> String {
    let d = report::sheets(
        &s.paths,
        &s.table,
        &s.stakes,
        s.legs.as_ref(),
        ids,
        "Staking",
        &ohl_drawing::today(),
    );
    match std::fs::write(path, d.html()) {
        Ok(()) => format!("wrote {} ({} sheet(s))", path.display(), ids.len()),
        Err(e) => format!("{}: {e}", path.display()),
    }
}

/// The structures' rows.
fn structure_rows(t: &Staking) -> Vec<crate::check_ui::Row> {
    t.rows
        .iter()
        .map(|r| {
            let alignment = if r.alignment.is_empty() {
                "(no alignment)".to_owned()
            } else {
                r.alignment.clone()
            };
            crate::check_ui::Row::new(
                vec![
                    Cell::text(alignment),
                    Cell::text(&r.structure),
                    Cell::text(r.structure_type.as_deref().unwrap_or("")),
                    Cell::text(r.extension.as_deref().unwrap_or("")),
                    Cell::num(r.station, 2),
                    Cell::num(r.offset, 2),
                    Cell::sorted(angle_text(r.line_angle_deg), r.line_angle_deg),
                    Cell::num(r.back_span, 2),
                    Cell::num(r.ahead_span, 2),
                    Cell::num(Some(r.position[0]), 3),
                    Cell::num(Some(r.position[1]), 3),
                    Cell::num(Some(r.position[2]), 3),
                    Cell::num(r.ground, 3),
                    Cell::num(r.above_ground(), 3),
                    Cell::num(Some(r.height_adjust), 3),
                    Cell::num(Some(r.bearing_deg), 2),
                ],
                false,
            )
        })
        .collect()
}

/// The feet's rows.
fn foot_rows(t: &Staking) -> Vec<crate::check_ui::Row> {
    t.feet
        .iter()
        .map(|p| {
            crate::check_ui::Row::new(
                vec![
                    Cell::text(&p.structure),
                    Cell::text(&p.joint),
                    Cell::text(&p.leg),
                    Cell::num(Some(p.local[0]), 3),
                    Cell::num(Some(p.local[1]), 3),
                    Cell::num(Some(p.position[0]), 3),
                    Cell::num(Some(p.position[1]), 3),
                    Cell::num(Some(p.position[2]), 3),
                    Cell::num(p.ground, 3),
                    Cell::num(p.above_ground(), 3),
                ],
                false,
            )
        })
        .collect()
}

/// The stakes' rows.
fn stake_rows(s: &Stakes) -> Vec<crate::check_ui::Row> {
    s.stakes
        .iter()
        .map(|x| {
            let alignment = if x.alignment.is_empty() {
                "(no alignment)".to_owned()
            } else {
                x.alignment.clone()
            };
            let angle = if x.kind == ohl_construction::stakes::StakeKind::AlignmentPoint {
                Cell::sorted(angle_text(x.line_angle_deg), x.line_angle_deg)
            } else {
                Cell::text("")
            };
            crate::check_ui::Row::new(
                vec![
                    Cell::text(alignment),
                    Cell::text(&x.structure),
                    Cell::text(x.kind.name()),
                    Cell::text(&x.label),
                    Cell::num(x.station, 2),
                    Cell::num(x.offset, 2),
                    Cell::num(Some(x.position[0]), 3),
                    Cell::num(Some(x.position[1]), 3),
                    Cell::num(x.ground, 3),
                    Cell::num(Some(x.distance), 2),
                    Cell::num(x.bearing_deg, 2),
                    Cell::num(x.from_ahead_deg, 2),
                    angle,
                ],
                false,
            )
        })
        .collect()
}

/// The legs' rows, red where a foot does not fit.
fn leg_rows(l: &Legs) -> Vec<crate::check_ui::Row> {
    l.legs
        .iter()
        .map(|r| {
            let fit = if r.note.is_empty() {
                r.fit.name().to_owned()
            } else {
                format!("{} — {}", r.fit.name(), r.note)
            };
            crate::check_ui::Row::new(
                vec![
                    Cell::text(&r.structure),
                    Cell::text(foot_name(&r.joint, &r.leg)),
                    Cell::num(Some(r.foot[2]), 3),
                    Cell::num(r.ground, 3),
                    Cell::num(r.reveal, 3).bad(r.fit != Fit::Fits),
                    Cell::text(fit).bad(r.fit != Fit::Fits),
                    Cell::num(r.to_ground, 3),
                    Cell::num(r.member_length, 3),
                    Cell::num(r.total(), 3),
                    Cell::num(Some(r.batter_deg), 2),
                ],
                r.fit != Fit::Fits,
            )
        })
        .collect()
}

/// The extension choices' rows, red where none fits.
fn choice_rows(l: &Legs) -> Vec<crate::check_ui::Row> {
    l.choices
        .iter()
        .map(|c| {
            crate::check_ui::Row::new(
                vec![
                    Cell::text(&c.structure),
                    Cell::text(&c.structure_type),
                    Cell::text(c.current_name()),
                    Cell::text(c.chosen.as_ref().map(|x| x.name()).unwrap_or_default()),
                    Cell::text(report::verdict_name(c.verdict)).bad(!c.verdict.fits()),
                    Cell::text(&c.words).bad(!c.verdict.fits()),
                ],
                !c.verdict.fits(),
            )
        })
        .collect()
}

/// The guys' rows, red where the anchor was not found.
fn guy_rows(l: &Legs) -> Vec<crate::check_ui::Row> {
    l.guys
        .iter()
        .map(|g| {
            crate::check_ui::Row::new(
                vec![
                    Cell::text(&g.structure),
                    Cell::text(&g.member),
                    Cell::num(Some(g.modelled_length), 3),
                    Cell::num(g.length, 3),
                    Cell::num(g.lead, 3),
                    Cell::num(g.bearing_deg, 2),
                    Cell::num(Some(g.angle_deg), 2),
                    Cell::num(g.slope_deg, 2),
                    Cell::text(&g.note).bad(g.anchor.is_none()),
                ],
                g.anchor.is_none(),
            )
        })
        .collect()
}
