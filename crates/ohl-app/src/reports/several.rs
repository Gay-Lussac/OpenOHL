// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A document of several reports (roadmap O34, 2026-12-25): the reports
//! made one after the other are added as they are, put in order and written
//! as one printable page with its contents. One made from what changed
//! since is said NOT CHECKED there, never left standing as if it held.

use std::path::PathBuf;
use std::time::SystemTime;

use eframe::egui;
use ohl_document::{Block, Document};

use super::{Checks, Kind, ReportsWindow};
use crate::check_help;
use crate::library::LibraryKind;
use crate::model::Model;
use crate::revision::{Asked, Stamp};

/// A report of the document, with what it was made from.
struct Part {
    kind: Kind,
    document: Document,
    /// The model it was made from.
    stamp: Stamp,
    /// The run of its check, when it is made from one ([`check_state`]).
    check: String,
    /// The files it read besides the line ([`files_of`]).
    files: Vec<(PathBuf, Option<SystemTime>)>,
    /// Made from the radial check (the clearance report).
    radial: bool,
}

/// The document being put together.
#[derive(Default)]
pub struct Several {
    parts: Vec<Part>,
}

/// The files outside the line a report of `kind` reads, with when each was
/// written.
fn files_of(kind: Kind, model: &Model) -> Vec<(PathBuf, Option<SystemTime>)> {
    match kind {
        Kind::Material => super::listed::library_written(model, LibraryKind::Parts),
        Kind::WireData => super::listed::library_written(model, LibraryKind::Cables),
        Kind::Criteria | Kind::Heights | Kind::Departure => super::rule_files(model)
            .into_iter()
            .map(|f| {
                let at = std::fs::metadata(&f.path).and_then(|m| m.modified()).ok();
                (f.path, at)
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The run a report of `kind` is made from, and whether that got out of
/// date itself (empty: made from no check).
fn check_state(kind: Kind, radial: bool, checks: &Checks<'_>) -> String {
    let runs = &checks.runs;
    match kind {
        Kind::Clearances => {
            let run = if radial { runs.radial } else { runs.vertical };
            let stale = checks.of(radial).is_some_and(|c| c.1.is_some());
            format!("{run} {stale}")
        }
        Kind::Wires => format!(
            "{} {}",
            runs.wires,
            checks.wires.is_some_and(|c| c.1.is_some())
        ),
        Kind::Internal => format!(
            "{} {}",
            runs.internal,
            checks.internal.is_some_and(|c| c.1.is_some())
        ),
        Kind::Galloping => format!(
            "{} {}",
            runs.galloping,
            checks.galloping.is_some_and(|c| c.1.is_some())
        ),
        // (With the method and the ambient cases its ampacities take.)
        Kind::ThermalLimit => format!(
            "{} {} {:?}",
            runs.limits,
            checks.limits.is_some_and(|c| c.1.is_some()),
            checks.limits.map(|(r, _)| (r.method, r.ambient))
        ),
        Kind::DangerTrees => format!(
            "{} {} {:?}",
            runs.vegetation,
            checks.vegetation.is_some_and(|c| c.1.is_some()),
            checks.vegetation.map(|(r, _)| r.distance)
        ),
        Kind::DesignCode => format!(
            "{:?} {}",
            runs.design_code,
            checks.design_code.is_some_and(|t| t.outdated.is_some())
        ),
        Kind::StructureLoads => format!("{} {}", runs.usage[2], checks.usage.stale()[2]),
        Kind::Usage => format!("{:?} {:?}", runs.usage, checks.usage.stale()),
        _ => String::new(),
    }
}

impl Part {
    /// What it was made from that changed since, in words (none: nothing).
    fn out_of_date(&self, model: &Model, checks: &Checks<'_>) -> Option<String> {
        let mut out: Vec<String> = Vec::new();
        out.extend(
            self.stamp
                .out_of_date(model, self.kind.uses(), Asked::nothing),
        );
        if self.check != check_state(self.kind, self.radial, checks) {
            out.push("the check it is made from".into());
        }
        if self.files != files_of(self.kind, model) {
            out.push("the files it reads".into());
        }
        (!out.is_empty()).then(|| out.join(", "))
    }

    /// As it stands in the document: out of date, said first.
    fn printed(&self, stale: Option<&str>) -> Document {
        let mut d = self.document.clone();
        if let Some(what) = stale {
            d.not_all_checked();
            let at = d
                .blocks
                .iter()
                .position(|b| matches!(b, Block::Verdict(..)))
                .map_or(0, |k| k + 1);
            d.blocks.insert(
                at,
                Block::List(vec![format!(
                    "NOT CHECKED — out of date: {what} changed since this report was made. Left \
                     out: what that changes in its values. Safe: make it again and add it anew."
                )]),
            );
        }
        d
    }
}

impl Several {
    /// The document: every report in its order, those out of date said.
    pub fn document(&self, model: &Model, checks: &Checks<'_>) -> Document {
        let parts = self
            .parts
            .iter()
            .map(|p| p.printed(p.out_of_date(model, checks).as_deref()))
            .collect();
        Document::several(
            &ohl_reports::title_of(&model.line, "Line"),
            &ohl_drawing::today(),
            parts,
        )
    }
}

impl ReportsWindow {
    /// Why the report shown cannot be added to the document (none: it can).
    pub fn why_not_added(&self, model: &Model, checks: &Checks<'_>) -> Option<String> {
        self.out_of_date(model, checks)
            .map(|what| format!("Out of date: {what} changed. Make it again first."))
    }

    /// Adds the report shown to the document, as it is, without the columns
    /// left out of it. (One out of date is
    /// not: [`ReportsWindow::why_not_added`]; so what it was made from is
    /// what there is now.)
    pub fn add_shown(&mut self, model: &Model, checks: &Checks<'_>) {
        let Some(Ok(m)) = &self.job.result else {
            return;
        };
        if self.why_not_added(model, checks).is_some() {
            return;
        }
        let mut document = m.document.clone();
        if let Some(left) = self.left_out.as_ref().and_then(|l| l.get(m.kind.stem())) {
            document.leave_out(left);
        }
        let mut stamp = Stamp::default();
        stamp.set(model.revision(), Asked::nothing());
        self.several.parts.push(Part {
            kind: m.kind,
            document,
            stamp,
            check: check_state(m.kind, self.radial, checks),
            files: files_of(m.kind, model),
            radial: self.radial,
        });
    }

    /// The document being put together, over the results.
    pub(super) fn several_ui(&mut self, ui: &mut egui::Ui, model: &Model, checks: &Checks<'_>) {
        if self.several.parts.is_empty() {
            return;
        }
        let (mut write, mut clear) = (false, false);
        let (mut remove, mut up) = (None, None);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong(format!(
                "Document of {}",
                crate::check_ui::count(self.several.parts.len(), "report")
            ));
            for (k, p) in self.several.parts.iter().enumerate() {
                ui.push_id(("several", k), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{}. {}", k + 1, p.kind.name()));
                        let j = p.document.judgement().words();
                        let colour = match check_help::tone(j) {
                            check_help::Tone::Red => ui.visuals().error_fg_color,
                            _ => ui.visuals().weak_text_color(),
                        };
                        ui.colored_label(colour, egui::RichText::new(j).small());
                        if ui
                            .add_enabled(k > 0, egui::Button::new("Up").small())
                            .on_hover_text("Before the report over it")
                            .clicked()
                        {
                            up = Some(k);
                        }
                        if ui
                            .small_button("Remove")
                            .on_hover_text("Out of the document; the report itself stays")
                            .clicked()
                        {
                            remove = Some(k);
                        }
                        if let Some(what) = p.out_of_date(model, checks) {
                            ui.colored_label(
                                ui.visuals().error_fg_color,
                                egui::RichText::new(format!(
                                    "Out of date: {what} changed since. Written, it is said NOT \
                                     CHECKED; make it again and add it anew."
                                ))
                                .small(),
                            );
                        }
                    });
                });
            }
            ui.horizontal(|ui| {
                write = ui
                    .button("Write the document (HTML)…")
                    .on_hover_text(
                        "One printable page: its contents, the project's notes once, then each \
                         report on a new printed page",
                    )
                    .clicked();
                clear = ui
                    .button("Empty it")
                    .on_hover_text("Takes every report out of the document")
                    .clicked();
            });
        });
        if let Some(k) = up {
            self.several.parts.swap(k - 1, k);
        }
        if let Some(k) = remove {
            self.several.parts.remove(k);
        }
        if clear {
            self.several.parts.clear();
        }
        if write {
            let notes = self.notes.printed(model);
            let html = self.document(model, checks).html_with_notes(&notes);
            self.status = crate::job::save_bytes("reports.html", html.as_bytes());
        }
    }
}
