// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Project › Sections › Clipping offsets of a pull… (roadmap O30.2): the
//! clipping offsets at every suspension structure of one pull — a
//! section, or consecutive sections of one wire on one conductor path
//! pulled through the blocks of the dead-ends between them — sagged at
//! one temperature and clipped in at another
//! ([`ohl_construction::pull`]); the sign said, the sizes added up, the
//! largest. The offsets are each section's Sagging panel's. CSV and a
//! printable HTML page. The line is not changed.

use eframe::egui;
use ohl_construction::pull::{Pull, PullOptions, pull};

use crate::check_help as help;
use crate::check_ui::{self, Cell, Col};
use crate::job::Job;
use crate::model::Model;

/// What its results are computed from ([`crate::revision`]).
pub(crate) const USES: crate::revision::Uses = crate::revision::Uses::LINE;

/// Its page of the user guide (with the stringing chart's).
pub const GUIDE: &str = crate::stringing_chart::GUIDE;

/// The sections of [`GUIDE`] its **user guide ↗** buttons open.
pub mod anchors {
    /// *The pull*.
    pub const PULL: &str = "clipping-offsets-of-a-pull";
    /// Its results.
    pub const RESULTS: &str = "the-offsets";
}

/// The window's id.
const WINDOW: &str = "clipping-offsets";

/// The most sections a pull is followed through in the list.
const MOST: usize = 200;

/// *1 The pull*'s (?).
const PULL_HELP: (&str, &str) = (
    "The first section of the pull and the last: the sections between follow the same wire \
     on the same conductor path, through the blocks of the dead-ends between them.",
    "A pull runs the wire out through the blocks of every structure from the tensioner to \
     the puller; it is sagged and dead-ended, then each suspension clamp is put on. The \
     offset at a clamp is how far along the wire, from the mark made in the blocks, the \
     clamp goes, so that every suspension string hangs as the section is solved clipped in. \
     Each section of the pull is sagged and dead-ended on its own here (a pull ending at a \
     dead-end of the line): its offsets are its Sagging panel's.",
);

/// *2 Temperatures*' (?).
const TEMPERATURES_HELP: (&str, &str) = (
    "The wire's temperature when it is sagged, and when it is clipped in.",
    "Sagged at the first, clipped in at the second: the offsets take the change of length \
     between the two (the same temperature: the offsets the sheaves alone give). The \
     sagging temperature starts as the first section's stringing temperature.",
);

/// The Clipping offsets window.
#[derive(Default)]
pub struct ClippingOffsetsWindow {
    /// Shown.
    pub open: bool,
    /// The first section of the pull.
    pub first: String,
    /// The last (empty: the first only).
    pub last: String,
    /// Temperatures at sagging and at clipping, °C.
    pub temperatures: [f64; 2],
    pub(crate) job: Job<Pull>,
    rows: check_ui::CachedRows<u64>,
    /// The sections ahead of the first: (first, its pull, why it stops).
    ahead: Option<(String, Vec<String>, Option<String>)>,
    status: Option<(String, bool)>,
}

impl ClippingOffsetsWindow {
    /// Opens the window on `section` (the one selected, if any).
    pub fn show(&mut self, model: &Model, section: Option<&str>) {
        self.open = true;
        let id = section
            .map(str::to_owned)
            .or_else(|| model.line.sections.first().map(|s| s.id.clone()));
        if let Some(id) = id
            && id != self.first
        {
            self.temperatures = model
                .line
                .sections
                .iter()
                .find(|s| s.id == id)
                .map(|s| [s.stringing.temperature(); 2])
                .unwrap_or([15.0; 2]);
            self.first = id;
            self.last.clear();
            self.ahead = None;
        }
    }

    /// The sections of the pull as set, in order (or why not).
    pub fn sections(&mut self, line: &ohl_line::Line) -> Result<Vec<String>, String> {
        if !line.sections.iter().any(|s| s.id == self.first) {
            return Err(format!("no section {:?} (1 The pull)", self.first));
        }
        if self.ahead.as_ref().is_none_or(|(f, _, _)| *f != self.first) {
            let (ids, why) = ohl_construction::pick::pull_sections(line, &self.first, MOST);
            self.ahead = Some((self.first.clone(), ids, why));
        }
        let ids = &self
            .ahead
            .as_ref()
            .map(|a| &a.1)
            .cloned()
            .unwrap_or_default();
        if self.last.is_empty() {
            return Ok(vec![self.first.clone()]);
        }
        match ids.iter().position(|s| *s == self.last) {
            Some(k) => Ok(ids[..=k].to_vec()),
            None => Err(format!(
                "section {} does not follow {} in a pull (1 The pull)",
                self.last, self.first
            )),
        }
    }

    /// What a run is asked, besides the model
    /// ([`crate::revision::Asked`]).
    fn asked(&self) -> crate::revision::Asked {
        crate::revision::Asked::nothing()
            .the("the sections of the pull", &(&self.first, &self.last))
            .the("the temperatures", &self.temperatures)
    }

    /// What changed since the result shown was computed, in words.
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        self.job.out_of_date(model, USES, || self.asked())
    }

    /// Runs the pull of the model as it is now, in the background.
    pub fn start(&mut self, model: &Model, ctx: &egui::Context) {
        let Ok(ids) = self.sections(&model.line) else {
            return;
        };
        let line = model.line.clone();
        let library = model.library.clone();
        let options = PullOptions {
            sag_temperature: self.temperatures[0],
            clip_temperature: self.temperatures[1],
        };
        self.job.run_units = ids.len();
        let token = self.job.cancel_token();
        let asked = self.asked();
        self.job.start_at(ctx, model.revision(), asked, move || {
            pull(&line, &library, &ids, &options, Some(token))
        });
    }

    /// The window, when open.
    pub fn ui(&mut self, ctx: &egui::Context, model: &Model) {
        if !self.open {
            return;
        }
        self.job.poll();
        let mut open = true;
        let mut run = false;
        let sections = self.sections(&model.line);
        let why = sections.as_ref().err().cloned();
        let stale = self.out_of_date(model);
        let mut guide: Option<&'static str> = None;
        help::window(
            ctx,
            crate::dockable::Panel::ClippingOffsets,
            crate::dockable::Panel::ClippingOffsets.name(),
            [860.0, 680.0],
            &mut open,
            |ui| {
                if let Some(what) = &stale {
                    run |= crate::revision::banner(ui, what, !self.job.running());
                }
                let made = match &self.job.result {
                    Some(Ok(p)) => Some(p.rows.len()),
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
                            "The pull",
                            Some(anchors::PULL),
                            Some(PULL_HELP),
                        ));
                        self.pull_ui(ui, model, &sections);
                        ui.separator();
                        guide = guide.or(check_ui::section_help(
                            ui,
                            2,
                            "Temperatures",
                            Some(anchors::PULL),
                            Some(TEMPERATURES_HELP),
                        ));
                        ui.horizontal(|ui| {
                            ohl_ui::tool_window::label(
                                ui,
                                "Sagged at",
                                "The wire's temperature when the pull is sagged",
                            );
                            ui.add(
                                egui::DragValue::new(&mut self.temperatures[0])
                                    .speed(0.5)
                                    .suffix(" °C"),
                            );
                            ohl_ui::tool_window::label(
                                ui,
                                "clipped in at",
                                "The wire's temperature when the clamps are put on",
                            );
                            ui.add(
                                egui::DragValue::new(&mut self.temperatures[1])
                                    .speed(0.5)
                                    .suffix(" °C"),
                            );
                        });
                    }),
                    check_ui::Tab::Results => check_ui::results_area(ui, WINDOW, |ui| {
                        guide = guide.or(help::heading(ui, "The offsets", anchors::RESULTS));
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
                    let n = sections.as_ref().map_or(0, Vec::len);
                    let plan = check_ui::Plan::new(
                        format!(
                            "{}, each sagged as the Sagging panel (well under a second each)",
                            check_ui::count(n, "section")
                        ),
                        n,
                    );
                    run |= check_ui::job_footer(
                        ui,
                        &mut self.job,
                        why.clone(),
                        "Compute the clipping offsets of the pull from the line as it is now",
                        None,
                        Some(plan),
                        |_| {},
                    );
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

    /// *1 The pull*: the first section and the last one, from the
    /// sections ahead of it.
    fn pull_ui(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        sections: &Result<Vec<String>, String>,
    ) {
        use crate::object_list::{self, Choose, Kind};
        let line = &model.line;
        let label = |id: &str| {
            line.sections
                .iter()
                .find(|s| s.id == id)
                .map_or(id.to_owned(), object_list::section_ends)
        };
        ui.horizontal(|ui| {
            ohl_ui::tool_window::label(
                ui,
                "First section",
                "The section the pull begins with (at its first structure)",
            );
            let rows = model.object_rows(Kind::SectionEnds);
            let how = Choose {
                current: Some(&self.first),
                ..Default::default()
            };
            let text = label(&self.first);
            if let (Some(s), _) = object_list::combo(ui, (WINDOW, "first"), &rows, text, None, how)
            {
                self.first = s;
                self.last.clear();
            }
        });
        let ahead = self
            .ahead
            .as_ref()
            .map(|a| (a.1.clone(), a.2.clone()))
            .unwrap_or_default();
        ui.horizontal(|ui| {
            ohl_ui::tool_window::label(
                ui,
                "Last section",
                "The section the pull ends with: one of those following the first through \
                 the blocks of the dead-ends between them (same wire, same conductor path)",
            );
            let shown = if self.last.is_empty() {
                "the first only".to_owned()
            } else {
                label(&self.last)
            };
            egui::ComboBox::from_id_salt((WINDOW, "last"))
                .selected_text(shown)
                .height(help::LIST_HEIGHT)
                .show_ui(ui, |ui| {
                    for (k, id) in ahead.0.iter().enumerate() {
                        let on = if k == 0 {
                            self.last.is_empty() || self.last == *id
                        } else {
                            self.last == *id
                        };
                        if ui.selectable_label(on, label(id)).clicked() {
                            if k == 0 {
                                self.last.clear();
                            } else {
                                self.last.clone_from(id);
                            }
                        }
                    }
                });
        });
        match sections {
            Ok(ids) => {
                ui.label(
                    egui::RichText::new(format!(
                        "{}: {}",
                        check_ui::count(ids.len(), "section"),
                        ids.join(", ")
                    ))
                    .small()
                    .weak(),
                );
            }
            Err(e) => {
                ui.colored_label(ui.visuals().warn_fg_color, egui::RichText::new(e).small());
            }
        }
        if let Some(why) = &ahead.1 {
            ui.label(
                egui::RichText::new(format!("The pull goes no further: {why}"))
                    .small()
                    .weak(),
            );
        }
    }

    /// The Results tab.
    fn results_ui(&mut self, ui: &mut egui::Ui) {
        let p = match &self.job.result {
            None => {
                ui.label(egui::RichText::new("No offsets yet: Run at the bottom.").weak());
                return;
            }
            Some(Err(e)) => {
                crate::menu::error_label(ui, e);
                return;
            }
            Some(Ok(p)) => p,
        };
        let text = match &p.largest {
            Some((at, v)) => format!(
                "{} structures — offsets {:.3} m in all, the largest {v:+.3} m at {at}",
                p.rows.len(),
                p.total
            ),
            None => format!("{} structures — no offset", p.rows.len()),
        };
        let mut said = ohl_construction::report::pull_not_safe();
        said.extend(p.warnings.iter().cloned());
        check_ui::verdict_all(
            ui,
            !p.warnings.is_empty(),
            &text,
            false,
            ohl_clearance::not_checked::left_out(&said),
            &said,
        );
        for n in said {
            ui.label(
                egui::RichText::new(n)
                    .small()
                    .color(ui.visuals().warn_fg_color),
            );
        }
        check_ui::notes_fold(ui, WINDOW, &ohl_construction::report::pull_definitions(p));
        if ui
            .button("Report (HTML)…")
            .on_hover_text(
                "The offsets as one printable page (the sign, what is not on the safe side)",
            )
            .clicked()
        {
            self.status = save_html(p);
        }
        let rows = self
            .rows
            .get_or_build(self.job.generation, || offset_rows(p));
        check_ui::ResultTable::new(
            "clipping-offsets",
            vec![
                Col::text("Structure"),
                Col::text("Section"),
                Col::text("Kind"),
                Col::num("Offset (m)").tip(
                    "Along the wire from the mark made in the blocks: + ahead (towards the \
                     pull's end), − back; 0 at the dead-ends",
                ),
                Col::num("Span ahead (m)"),
                Col::num("H ahead (kN)").tip("At sagging, per wire of a bundle"),
                Col::num("Sag ahead (m)").tip("At sagging"),
            ],
        )
        .rows_kept(rows)
        .no_filter()
        .csv("clipping-offsets-table.csv")
        .full_csv(
            "clipping-offsets.csv",
            "Every structure of the pull as `ohl stringing --pull --csv` writes it",
            || ohl_construction::report::pull_csv(p),
        )
        .ui(ui);
    }
}

/// Saves the pull's page where the user says.
fn save_html(p: &Pull) -> Option<(String, bool)> {
    let path = rfd::FileDialog::new()
        .add_filter("HTML", &["html"])
        .set_file_name("clipping-offsets.html")
        .save_file()?;
    let html = ohl_construction::report::pull_html(p, "Clipping offsets", &ohl_drawing::today());
    Some(match std::fs::write(&path, html) {
        Ok(()) => (format!("wrote {}", path.display()), false),
        Err(e) => (format!("{}: {e}", path.display()), true),
    })
}

/// One row per structure of the pull.
fn offset_rows(p: &Pull) -> Vec<check_ui::Row> {
    p.rows
        .iter()
        .map(|r| {
            check_ui::Row::new(
                vec![
                    Cell::text(&r.structure),
                    Cell::text(&r.section),
                    Cell::text(r.point.name()),
                    Cell::num(Some(r.offset), 3),
                    Cell::num(r.span_ahead, 2),
                    Cell::num(r.tension_ahead.map(|h| h / 1000.0), 3),
                    Cell::num(r.sag_ahead, 3),
                ],
                false,
            )
        })
        .collect()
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
        for a in [anchors::PULL, anchors::RESULTS] {
            assert!(ohl_ui::tool_window::has_heading(&text, a), "{a}");
        }
    }

    /// Open on a section, run, the rows: the Sagging panel's offsets.
    #[test]
    fn the_window_gives_the_offsets() {
        let model = crate::bench::synthetic();
        let mut w = ClippingOffsetsWindow::default();
        w.show(&model, Some("S1"));
        assert_eq!(w.sections(&model.line).unwrap(), ["S1"]);
        w.last = "nowhere".into();
        assert!(w.sections(&model.line).is_err());
        w.last.clear();
        w.temperatures[1] = w.temperatures[0] + 20.0;
        let ctx = egui::Context::default();
        w.start(&model, &ctx);
        while w.job.running() {
            std::thread::sleep(std::time::Duration::from_millis(10));
            w.job.poll();
        }
        let p = w.job.result.as_ref().unwrap().as_ref().unwrap();
        let s1 = model.line.sections.iter().find(|s| s.id == "S1").unwrap();
        assert_eq!(p.rows.len(), s1.points.len());
        assert_eq!(offset_rows(p).len(), p.rows.len());
        assert!(p.total > 0.0);
    }
}
